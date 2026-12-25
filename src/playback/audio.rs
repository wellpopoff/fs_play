//! Audio playback: FFmpeg decoding + libswresample + cpal (WASAPI on Windows).
//!
//! Audio runs on its own thread with its own demuxer/decoder pair. The device
//! callback pulls interleaved f32 samples from a ring buffer and reports the
//! played position, which is used as the master clock for video sync.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ffmpeg::ChannelLayout;
use ffmpeg::Rational;
use ffmpeg::format::Sample;
use ffmpeg::format::sample::Type as SampleType;
use ffmpeg::media::Type;
use ffmpeg::software::resampling::context::Context as Resampler;
use ffmpeg::util::frame::audio::Audio as AudioFrame;
use ffmpeg::util::mathematics::rescale::Rescale;
use ffmpeg_next as ffmpeg;

#[derive(Debug)]
pub enum AudioCommand {
    Open(PathBuf),
    Play,
    Pause,
    Seek(f64),
    SetVolume(f32),
    Quit,
}

pub struct AudioShared {
    position_ms: AtomicI64,
    playing: AtomicBool,
    volume_bits: AtomicU32,
    available: AtomicBool,
    finished: AtomicBool,
    pause_requested: AtomicBool,
}

impl AudioShared {
    fn new() -> Self {
        Self {
            position_ms: AtomicI64::new(-1),
            playing: AtomicBool::new(false),
            volume_bits: AtomicU32::new(0.8f32.to_bits()),
            available: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            pause_requested: AtomicBool::new(false),
        }
    }

    /// Ask the audio thread to pause (used when video playback fails).
    pub fn request_pause(&self) {
        self.pause_requested.store(true, Ordering::Relaxed);
    }

    fn take_pause_request(&self) -> bool {
        self.pause_requested.swap(false, Ordering::Relaxed)
    }

    /// Master clock position in milliseconds, or `None` when audio is idle.
    pub fn master_position_ms(&self) -> Option<i64> {
        if !self.available.load(Ordering::Relaxed)
            || !self.playing.load(Ordering::Relaxed)
            || self.finished.load(Ordering::Relaxed)
        {
            return None;
        }
        let position = self.position_ms.load(Ordering::Relaxed);
        (position >= 0).then_some(position)
    }

    #[allow(dead_code)]
    pub fn is_available(&self) -> bool {
        self.available.load(Ordering::Relaxed)
    }

    /// True when the audio stream reached its end and the buffer is empty.
    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Relaxed)
    }
}

struct Sink {
    buffer: std::sync::Mutex<VecDeque<f32>>,
    rate: AtomicU32,
    source_channels: std::sync::atomic::AtomicU16,
    base_ms: AtomicI64,
    consumed_frames: AtomicU64,
    playing: AtomicBool,
    volume_bits: AtomicU32,
    position_ms: AtomicI64,
    eof: AtomicBool,
    finished: AtomicBool,
}

impl Sink {
    fn new() -> Self {
        Self {
            buffer: std::sync::Mutex::new(VecDeque::with_capacity(131_072)),
            rate: AtomicU32::new(48_000),
            source_channels: std::sync::atomic::AtomicU16::new(2),
            base_ms: AtomicI64::new(0),
            consumed_frames: AtomicU64::new(0),
            playing: AtomicBool::new(false),
            volume_bits: AtomicU32::new(0.8f32.to_bits()),
            position_ms: AtomicI64::new(0),
            eof: AtomicBool::new(false),
            finished: AtomicBool::new(false),
        }
    }

    fn rate(&self) -> u32 {
        self.rate.load(Ordering::Relaxed).max(1)
    }

    fn source_channels(&self) -> u16 {
        self.source_channels.load(Ordering::Relaxed).max(1)
    }

    fn buffered(&self) -> usize {
        self.buffer.lock().map(|b| b.len()).unwrap_or(0)
    }

    fn high_watermark(&self) -> usize {
        (self.rate() as usize * self.source_channels() as usize) / 2
    }

    fn push(&self, samples: &[f32]) {
        if let Ok(mut buffer) = self.buffer.lock() {
            buffer.extend(samples.iter().copied());
        }
        self.finished.store(false, Ordering::Relaxed);
    }

    fn clear(&self) {
        if let Ok(mut buffer) = self.buffer.lock() {
            buffer.clear();
        }
        self.eof.store(false, Ordering::Relaxed);
        self.finished.store(false, Ordering::Relaxed);
    }

    fn position(&self) -> i64 {
        let base = self.base_ms.load(Ordering::Relaxed);
        let consumed = self.consumed_frames.load(Ordering::Relaxed) as i64;
        base + consumed * 1000 / self.rate() as i64
    }

    fn set_base(&self, position_ms: i64) {
        self.base_ms.store(position_ms.max(0), Ordering::Relaxed);
        self.consumed_frames.store(0, Ordering::Relaxed);
        self.position_ms
            .store(position_ms.max(0), Ordering::Relaxed);
    }
}

struct Track {
    input: ffmpeg::format::context::Input,
    stream_index: usize,
    decoder: ffmpeg::decoder::Audio,
    resampler: Resampler,
    time_base: Rational,
    start_ms: i64,
    input_eof: bool,
    eof_sent: bool,
    base_initialized: bool,
    pending_seek_ms: Option<i64>,
}

impl Track {
    fn open(path: &Path, sink: &Sink) -> Option<Track> {
        log::debug!("audio: opening {}", path.display());
        let input = match ffmpeg::format::input(path) {
            Ok(input) => input,
            Err(err) => {
                log::warn!("audio: cannot open {}: {err}", path.display());
                return None;
            }
        };
        let Some((stream_index, parameters, time_base, start_ms)) = ({
            let stream = input.streams().best(Type::Audio)?;
            let time_base = stream.time_base();
            let raw_start = stream.start_time();
            let start_ms = if raw_start == i64::MIN {
                0
            } else {
                raw_start.rescale(time_base, Rational::new(1, 1000))
            };
            Some((stream.index(), stream.parameters(), time_base, start_ms))
        }) else {
            log::info!("audio: no audio stream");
            return None;
        };

        let codec_id = parameters.id();
        let Some(codec) = ffmpeg::codec::decoder::find(codec_id) else {
            log::warn!("audio: no decoder for {codec_id:?}");
            return None;
        };
        let decoder = match ffmpeg::codec::context::Context::from_parameters(parameters)
            .and_then(|context| context.decoder().open_as(codec))
            .and_then(|opened| opened.audio())
        {
            Ok(decoder) => decoder,
            Err(err) => {
                log::warn!("audio: cannot open decoder: {err}");
                return None;
            }
        };

        let source_layout = {
            let layout = decoder.channel_layout();
            if layout.channels() == 0 {
                ChannelLayout::STEREO
            } else {
                layout
            }
        };
        let target_layout = if sink.source_channels() == 1 {
            ChannelLayout::MONO
        } else {
            ChannelLayout::STEREO
        };
        let resampler = match Resampler::get(
            decoder.format(),
            source_layout,
            decoder.rate(),
            Sample::F32(SampleType::Packed),
            target_layout,
            sink.rate(),
        ) {
            Ok(resampler) => resampler,
            Err(err) => {
                log::warn!(
                    "audio: cannot create resampler ({:?} {} Hz {} ch): {err}",
                    decoder.format(),
                    decoder.rate(),
                    source_layout.channels()
                );
                return None;
            }
        };

        log::info!(
            "audio: {:?} @ {} Hz, {} ch -> {} Hz ({} ch)",
            decoder.format(),
            decoder.rate(),
            source_layout.channels(),
            sink.rate(),
            sink.source_channels()
        );

        Some(Track {
            input,
            stream_index,
            decoder,
            resampler,
            time_base,
            start_ms,
            input_eof: false,
            eof_sent: false,
            base_initialized: false,
            pending_seek_ms: None,
        })
    }

    fn seek(&mut self, seconds: f64, sink: &Sink) -> Result<(), ffmpeg::Error> {
        let target_ms = (seconds.max(0.0) * 1000.0) as i64;
        self.input.clear_eof();
        // FFmpeg seeks on the absolute timeline; add the stream start offset
        // (same convention as ffplay) so files with a nonzero start_time work.
        self.input.seek((self.start_ms + target_ms) * 1000, ..)?;
        self.decoder.flush();
        // Drop samples buffered inside the resampler from before the seek.
        let mut discard = AudioFrame::empty();
        let _ = self.resampler.flush(&mut discard);
        self.input_eof = false;
        self.eof_sent = false;
        self.base_initialized = false;
        self.pending_seek_ms = Some(target_ms);
        sink.clear();
        sink.set_base(target_ms);
        Ok(())
    }

    fn decode_step(&mut self, sink: &Sink) -> Result<(), ffmpeg::Error> {
        loop {
            match self.receive_audio(sink) {
                Some(true) => return Ok(()),
                Some(false) => continue,
                None => {}
            }
            if self.input_eof {
                // Push the resampler's remaining tail before signalling EOF.
                let mut tail = AudioFrame::empty();
                match self.resampler.flush(&mut tail) {
                    Ok(_) => push_frame_samples(sink, &tail),
                    Err(err) => log::warn!("audio resampler flush: {err}"),
                }
                sink.eof.store(true, Ordering::Relaxed);
                return Ok(());
            }
            match self.read_audio_packet() {
                Some(packet) => {
                    if let Err(err) = self.decoder.send_packet(&packet)
                        && !is_eagain(&err)
                    {
                        log::warn!("audio send_packet: {err}");
                    }
                }
                None => {
                    self.input_eof = true;
                    if !self.eof_sent {
                        let _ = self.decoder.send_eof();
                        self.eof_sent = true;
                    }
                }
            }
        }
    }

    fn read_audio_packet(&mut self) -> Option<ffmpeg::Packet> {
        loop {
            let mut packets = self.input.packets();
            let (stream, packet) = packets.next()?;
            let index = stream.index();
            if index == self.stream_index {
                return Some(packet);
            }
        }
    }

    /// Receive one frame and push it into the sink.
    ///
    /// `Some(true)` = pushed samples, `Some(false)` = skipped frame,
    /// `None` = decoder has nothing right now.
    fn receive_audio(&mut self, sink: &Sink) -> Option<bool> {
        let mut frame = AudioFrame::empty();
        match self.decoder.receive_frame(&mut frame) {
            Ok(()) => {}
            Err(err) => {
                if !is_eagain(&err) && !matches!(err, ffmpeg::Error::Eof) {
                    log::warn!("audio receive_frame: {err}");
                }
                return None;
            }
        }

        let sample_rate = if frame.rate() > 0 {
            frame.rate()
        } else {
            self.decoder.rate().max(1)
        };
        let pts_ms = frame
            .pts()
            .map(|pts| pts.rescale(self.time_base, Rational::new(1, 1000)) - self.start_ms);
        let duration_ms = (frame.samples() as i64 * 1000 / sample_rate.max(1) as i64).max(1);

        if let Some(target) = self.pending_seek_ms {
            match pts_ms {
                Some(pts) if pts + duration_ms <= target => return Some(false),
                Some(_) => {
                    sink.set_base(target);
                    self.base_initialized = true;
                    self.pending_seek_ms = None;
                }
                None => {
                    sink.set_base(target);
                    self.base_initialized = true;
                    self.pending_seek_ms = None;
                }
            }
        } else if !self.base_initialized {
            let start = pts_ms.unwrap_or(0).max(0);
            sink.set_base(start);
            self.base_initialized = true;
        }

        let mut output = AudioFrame::empty();
        if let Err(err) = self.resampler.run(&frame, &mut output) {
            log::warn!("audio resampling: {err}");
            return Some(false);
        }
        push_frame_samples(sink, &output);
        Some(true)
    }
}

fn push_frame_samples(sink: &Sink, frame: &AudioFrame) {
    const F32_SIZE: usize = std::mem::size_of::<f32>();
    let frames = frame.samples();
    let channels = frame.channels() as usize;
    if frames == 0 || channels == 0 {
        return;
    }
    if frame.is_planar() {
        let planes: Vec<&[f32]> = (0..channels)
            .map(|channel| {
                let data = frame.data(channel);
                // `data()` exposes the whole line (including alignment padding),
                // so limit it to the actual number of samples in the frame.
                let count = frames.min(data.len() / F32_SIZE);
                // SAFETY: f32 accepts any bit pattern and FFmpeg buffers are
                // 4-byte aligned for f32 sample formats.
                unsafe { std::slice::from_raw_parts(data.as_ptr() as *const f32, count) }
            })
            .collect();
        let mut interleaved = Vec::with_capacity(frames * channels);
        for index in 0..frames {
            for plane in &planes {
                interleaved.push(plane.get(index).copied().unwrap_or(0.0));
            }
        }
        sink.push(&interleaved);
    } else {
        let data = frame.data(0);
        let count = (frames * channels).min(data.len() / F32_SIZE);
        // SAFETY: see above.
        let samples = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const f32, count) };
        sink.push(samples);
    }
}

fn is_eagain(err: &ffmpeg::Error) -> bool {
    matches!(err, ffmpeg::Error::Other { errno } if *errno == ffmpeg::util::error::EAGAIN)
}

pub struct AudioEngine {
    tx: Sender<AudioCommand>,
    shared: Arc<AudioShared>,
    #[allow(dead_code)]
    sink: Arc<Sink>,
    handle: Option<JoinHandle<()>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(AudioShared::new());
        let sink = Arc::new(Sink::new());

        let thread_shared = Arc::clone(&shared);
        let thread_sink = Arc::clone(&sink);
        let handle = thread::Builder::new()
            .name("player-audio".into())
            .spawn(move || audio_thread(rx, thread_shared, thread_sink))
            .expect("cannot spawn audio thread");

        Self {
            tx,
            shared,
            sink,
            handle: Some(handle),
        }
    }

    pub fn shared(&self) -> Arc<AudioShared> {
        Arc::clone(&self.shared)
    }

    pub fn open(&self, path: PathBuf) {
        let _ = self.tx.send(AudioCommand::Open(path));
    }

    pub fn play(&self) {
        let _ = self.tx.send(AudioCommand::Play);
    }

    pub fn pause(&self) {
        let _ = self.tx.send(AudioCommand::Pause);
    }

    pub fn seek(&self, seconds: f64) {
        let _ = self.tx.send(AudioCommand::Seek(seconds));
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self.tx.send(AudioCommand::SetVolume(volume));
    }

    pub fn shutdown(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = self.tx.send(AudioCommand::Quit);
            let _ = handle.join();
        }
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn audio_thread(rx: Receiver<AudioCommand>, shared: Arc<AudioShared>, sink: Arc<Sink>) {
    let mut stream = match build_output_stream(&sink) {
        Ok((stream, rate, channels)) => {
            sink.rate.store(rate.max(1), Ordering::Relaxed);
            if let Err(err) = stream.play() {
                log::error!("audio: cannot start output stream: {err}");
                return;
            }
            log::info!(
                "audio: output {rate} Hz, {channels} ch (source {} ch)",
                sink.source_channels()
            );
            Some(stream)
        }
        Err(err) => {
            log::error!("audio: no output device: {err}");
            None
        }
    };
    if stream.is_none() {
        // Keep draining commands so callers don't block, but stay silent.
        while let Ok(command) = rx.recv() {
            if matches!(command, AudioCommand::Quit) {
                break;
            }
        }
        return;
    }

    let mut track: Option<Track> = None;
    let mut last_log = std::time::Instant::now();

    loop {
        loop {
            match rx.try_recv() {
                Ok(AudioCommand::Open(path)) => {
                    sink.clear();
                    sink.playing.store(false, Ordering::Relaxed);
                    shared.playing.store(false, Ordering::Relaxed);
                    shared.finished.store(false, Ordering::Relaxed);
                    shared.pause_requested.store(false, Ordering::Relaxed);
                    track = Track::open(&path, &sink);
                    let available = track.is_some();
                    shared.available.store(available, Ordering::Relaxed);
                    sink.base_ms.store(0, Ordering::Relaxed);
                    sink.consumed_frames.store(0, Ordering::Relaxed);
                    shared.position_ms.store(0, Ordering::Relaxed);
                }
                Ok(AudioCommand::Play) => {
                    shared.pause_requested.store(false, Ordering::Relaxed);
                    sink.playing.store(true, Ordering::Relaxed);
                    shared.playing.store(true, Ordering::Relaxed);
                }
                Ok(AudioCommand::Pause) => {
                    sink.playing.store(false, Ordering::Relaxed);
                    shared.playing.store(false, Ordering::Relaxed);
                }
                Ok(AudioCommand::Seek(seconds)) => {
                    if let Some(track) = track.as_mut() {
                        shared.finished.store(false, Ordering::Relaxed);
                        if let Err(err) = track.seek(seconds, &sink) {
                            log::warn!("audio seek: {err}");
                        }
                        shared
                            .position_ms
                            .store((seconds * 1000.0) as i64, Ordering::Relaxed);
                    }
                }
                Ok(AudioCommand::SetVolume(volume)) => {
                    let volume = volume.clamp(0.0, 1.5);
                    sink.volume_bits.store(volume.to_bits(), Ordering::Relaxed);
                    shared
                        .volume_bits
                        .store(volume.to_bits(), Ordering::Relaxed);
                }
                Ok(AudioCommand::Quit) => {
                    drop(stream.take());
                    return;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        if shared.take_pause_request() {
            sink.playing.store(false, Ordering::Relaxed);
            shared.playing.store(false, Ordering::Relaxed);
        }

        if let Some(track) = track.as_mut() {
            let playing = sink.playing.load(Ordering::Relaxed);
            if playing
                && !sink.eof.load(Ordering::Relaxed)
                && sink.buffered() < sink.high_watermark()
            {
                if let Err(err) = track.decode_step(&sink) {
                    log::warn!("audio decode error: {err}");
                    sink.eof.store(true, Ordering::Relaxed);
                }
            } else {
                thread::sleep(Duration::from_millis(5));
            }
        } else {
            thread::sleep(Duration::from_millis(10));
        }

        if sink.eof.load(Ordering::Relaxed) && sink.buffered() == 0 {
            sink.finished.store(true, Ordering::Relaxed);
            shared.finished.store(true, Ordering::Relaxed);
        }

        shared.position_ms.store(sink.position(), Ordering::Relaxed);

        if last_log.elapsed() >= Duration::from_secs(1) {
            last_log = std::time::Instant::now();
            log::debug!(
                "audio: position {} ms, buffered {} samples, playing {}, eof {}",
                sink.position(),
                sink.buffered(),
                sink.playing.load(Ordering::Relaxed),
                sink.eof.load(Ordering::Relaxed)
            );
        }
    }
}

fn build_output_stream(sink: &Arc<Sink>) -> Result<(cpal::Stream, u32, u16), String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "no default output device".to_string())?;
    let supported = device
        .default_output_config()
        .map_err(|err| format!("default output config: {err}"))?;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.config();
    let device_channels = config.channels;
    let rate = config.sample_rate;
    let source_channels: u16 = if device_channels == 1 { 1 } else { 2 };
    sink.source_channels
        .store(source_channels, Ordering::Relaxed);

    log::info!("audio: device {rate} Hz, {device_channels} ch, {sample_format:?}");
    if device_channels < 1 {
        return Err("device has no channels".to_string());
    }

    let callback_sink = Arc::clone(sink);
    let error_callback = |err| log::error!("audio output error: {err}");

    let stream = match sample_format {
        cpal::SampleFormat::F32 => device
            .build_output_stream(
                config,
                move |data: &mut [f32], _info| {
                    fill_output_raw(
                        &callback_sink,
                        data,
                        device_channels,
                        source_channels,
                        |sample| sample,
                    );
                },
                error_callback,
                None,
            )
            .map_err(|err| format!("build stream: {err}"))?,
        cpal::SampleFormat::I16 => device
            .build_output_stream(
                config,
                move |data: &mut [i16], _info| {
                    fill_output_raw(
                        &callback_sink,
                        data,
                        device_channels,
                        source_channels,
                        |sample| (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16,
                    );
                },
                error_callback,
                None,
            )
            .map_err(|err| format!("build stream: {err}"))?,
        cpal::SampleFormat::U16 => device
            .build_output_stream(
                config,
                move |data: &mut [u16], _info| {
                    fill_output_raw(
                        &callback_sink,
                        data,
                        device_channels,
                        source_channels,
                        |sample| ((sample.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16,
                    );
                },
                error_callback,
                None,
            )
            .map_err(|err| format!("build stream: {err}"))?,
        other => return Err(format!("unsupported sample format {other:?}")),
    };

    Ok((stream, rate, device_channels))
}

fn fill_output_raw<T>(
    sink: &Sink,
    data: &mut [T],
    device_channels: u16,
    source_channels: u16,
    convert: impl Fn(f32) -> T,
) where
    T: Copy + Default,
{
    let playing = sink.playing.load(Ordering::Relaxed);
    let volume = f32::from_bits(sink.volume_bits.load(Ordering::Relaxed));
    let device_channels = device_channels.max(1) as usize;
    let source_channels = (source_channels.max(1) as usize).min(device_channels);
    let frames = data.len() / device_channels;
    let mut consumed = 0u64;

    if playing {
        if let Ok(mut buffer) = sink.buffer.lock() {
            for frame in 0..frames {
                let mut played = false;
                for channel in 0..device_channels {
                    let index = frame * device_channels + channel;
                    data[index] = if channel < source_channels {
                        match buffer.pop_front() {
                            Some(sample) => {
                                played = true;
                                convert(sample * volume)
                            }
                            None => convert(0.0),
                        }
                    } else {
                        convert(0.0)
                    };
                }
                if played {
                    consumed += 1;
                }
            }
        }
    } else {
        for sample in data.iter_mut() {
            *sample = convert(0.0);
        }
    }

    sink.consumed_frames.fetch_add(consumed, Ordering::Relaxed);
    sink.position_ms.store(sink.position(), Ordering::Relaxed);
}
