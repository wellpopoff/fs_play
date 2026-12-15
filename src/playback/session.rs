use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use ffmpeg::Packet;
use ffmpeg::Rational;
use ffmpeg::codec::decoder::Video as VideoDecoder;
use ffmpeg::format::context::Input;
use ffmpeg::media::Type;
use ffmpeg::software::scaling::{Flags, context::Context as ScalingContext};
use ffmpeg::util::color::{Range, Space};
use ffmpeg::util::format::Pixel;
use ffmpeg::util::frame::video::Video as VideoFrame;
use ffmpeg::util::mathematics::rescale::Rescale;
use ffmpeg_next as ffmpeg;

use super::clock::Clock;
use super::hwaccel::{self, HwDevice};
use super::{DecodedFrame, FrameData, Shared};

#[derive(Clone, Debug)]
pub struct MediaInfo {
    #[allow(dead_code)]
    pub path: PathBuf,
    pub title: String,
    pub duration_ms: i64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub codec: String,
    #[allow(dead_code)]
    pub audio: Option<String>,
}

struct PendingFrame {
    data: FrameData,
    pts_ms: i64,
}

struct VideoConverter {
    nv12: Option<(Pixel, u32, u32, ScalingContext)>,
    rgba: Option<(Pixel, u32, u32, ScalingContext)>,
}

fn copy_plane(data: &[u8], stride: usize, width: usize, height: usize) -> Option<Vec<u8>> {
    if stride < width || height == 0 || data.len() < stride * height {
        return None;
    }
    let mut out = vec![0u8; width * height];
    for row in 0..height {
        let src = row * stride;
        out[row * width..(row + 1) * width].copy_from_slice(&data[src..src + width]);
    }
    Some(out)
}

#[allow(clippy::wrong_self_convention)]
impl VideoConverter {
    fn new() -> Self {
        Self {
            nv12: None,
            rgba: None,
        }
    }

    /// Convert any frame to NV12 (the fast path used by the GPU renderer).
    fn to_nv12(&mut self, frame: &VideoFrame) -> Option<(Vec<u8>, Vec<u8>, usize, usize)> {
        let src_format = frame.format();
        let width = frame.width();
        let height = frame.height();
        if width == 0 || height == 0 || width % 2 != 0 || height % 2 != 0 {
            return None;
        }
        let (width, height) = (width as usize, height as usize);

        if src_format == Pixel::NV12 {
            let y = copy_plane(frame.data(0), frame.stride(0), width, height)?;
            let uv = copy_plane(frame.data(1), frame.stride(1), width, height / 2)?;
            return Some((y, uv, width, height));
        }

        let rebuild = match &self.nv12 {
            Some((format, w, h, _)) => {
                *format != src_format || *w != width as u32 || *h != height as u32
            }
            None => true,
        };
        if rebuild {
            match ScalingContext::get(
                src_format,
                width as u32,
                height as u32,
                Pixel::NV12,
                width as u32,
                height as u32,
                Flags::BILINEAR,
            ) {
                Ok(context) => {
                    self.nv12 = Some((src_format, width as u32, height as u32, context));
                }
                Err(err) => {
                    log::debug!("cannot create NV12 scaler for {src_format:?}: {err}");
                    return None;
                }
            }
        }

        let (_, _, _, scaler) = self.nv12.as_mut()?;
        let mut output = VideoFrame::empty();
        if let Err(err) = scaler.run(frame, &mut output) {
            log::warn!("NV12 scaling failed: {err}");
            return None;
        }
        let y = copy_plane(output.data(0), output.stride(0), width, height)?;
        let uv = copy_plane(output.data(1), output.stride(1), width, height / 2)?;
        Some((y, uv, width, height))
    }

    /// Fallback RGBA conversion for formats swscale can't turn into NV12.
    fn to_rgba(&mut self, frame: &VideoFrame) -> Option<(Vec<u8>, usize, usize)> {
        let src_format = frame.format();
        let src_width = frame.width();
        let src_height = frame.height();

        let rebuild = match &self.rgba {
            Some((format, width, height, _)) => {
                *format != src_format || *width != src_width || *height != src_height
            }
            None => true,
        };
        if rebuild {
            match ScalingContext::get(
                src_format,
                src_width,
                src_height,
                Pixel::RGBA,
                src_width,
                src_height,
                Flags::BILINEAR,
            ) {
                Ok(context) => self.rgba = Some((src_format, src_width, src_height, context)),
                Err(err) => {
                    log::error!("cannot create RGBA scaler for {src_format:?}: {err}");
                    return None;
                }
            }
        }

        let (_, _, _, scaler) = self.rgba.as_mut()?;
        let mut output = VideoFrame::empty();
        if let Err(err) = scaler.run(frame, &mut output) {
            log::error!("RGBA scaling failed: {err}");
            return None;
        }

        let width = output.width() as usize;
        let height = output.height() as usize;
        let stride = output.stride(0);
        let source = output.data(0);
        if stride < width * 4 || source.len() < stride * height {
            log::warn!("RGBA scaler returned a short buffer");
            return None;
        }
        let mut rgba = vec![0u8; width * height * 4];
        for row in 0..height {
            let src_start = row * stride;
            let dst_start = row * width * 4;
            rgba[dst_start..dst_start + width * 4]
                .copy_from_slice(&source[src_start..src_start + width * 4]);
        }
        Some((rgba, width, height))
    }
}

fn is_eagain(err: &ffmpeg::Error) -> bool {
    matches!(err, ffmpeg::Error::Other { errno } if *errno == ffmpeg::util::error::EAGAIN)
}

fn open_video_decoder(
    input: &Input,
    codec_id: ffmpeg::codec::Id,
    hardware: Option<&HwDevice>,
) -> Result<VideoDecoder, ffmpeg::Error> {
    let stream = input
        .streams()
        .best(Type::Video)
        .ok_or(ffmpeg::Error::StreamNotFound)?;
    let parameters = stream.parameters();
    let codec = ffmpeg::codec::decoder::find(codec_id).ok_or(ffmpeg::Error::DecoderNotFound)?;
    let mut context = ffmpeg::codec::context::Context::from_parameters(parameters)?;
    if let Some(device) = hardware {
        // SAFETY: the context is valid and not opened yet.
        unsafe {
            device.attach(context.as_mut_ptr());
        }
    }
    context.decoder().open_as(codec)?.video()
}

pub struct Session {
    input: Input,
    video_index: usize,
    decoder: VideoDecoder,
    converter: VideoConverter,
    time_base: Rational,
    start_ms: i64,
    fps: f64,
    last_pts_ms: i64,
    duration_ms: i64,
    next: Option<PendingFrame>,
    input_eof: bool,
    eof_sent: bool,
    discard_before: Option<i64>,
    refresh: bool,
    clock: Clock,
    #[allow(dead_code)]
    hw_device: Option<HwDevice>,
    used_hardware: bool,
    bt709: bool,
    full_range: bool,
    pub info: MediaInfo,
}

impl Session {
    pub fn open(path: &Path, use_hardware: bool) -> Result<Self, ffmpeg::Error> {
        let input = ffmpeg::format::input(path)?;

        let duration_ms = if input.duration() > 0 {
            input.duration() / 1000
        } else {
            0
        };

        let (video_index, codec_id, time_base, start_ms, fps, codec_name, stream_duration_ms) = {
            let stream = input
                .streams()
                .best(Type::Video)
                .ok_or(ffmpeg::Error::StreamNotFound)?;
            let time_base = stream.time_base();
            let raw_start = stream.start_time();
            let start_ms = if raw_start == i64::MIN {
                0
            } else {
                raw_start.rescale(time_base, Rational::new(1, 1000))
            };
            let stream_duration_ms = if stream.duration() > 0 {
                stream.duration().rescale(time_base, Rational::new(1, 1000))
            } else {
                0
            };
            let rate = stream.avg_frame_rate();
            let fps = if rate.numerator() > 0 && rate.denominator() > 0 {
                rate.numerator() as f64 / rate.denominator() as f64
            } else {
                25.0
            };
            let parameters = stream.parameters();
            let codec_id = parameters.id();
            let codec_name = ffmpeg::codec::decoder::find(codec_id)
                .map(|codec| codec.name().to_string())
                .unwrap_or_else(|| format!("{codec_id:?}"));
            (
                stream.index(),
                codec_id,
                time_base,
                start_ms,
                fps,
                codec_name,
                stream_duration_ms,
            )
        };

        let duration_ms = if duration_ms > 0 {
            duration_ms
        } else {
            stream_duration_ms
        };

        let mut hw_device = if use_hardware {
            HwDevice::create_d3d11va()
        } else {
            None
        };
        let mut decoder = open_video_decoder(&input, codec_id, hw_device.as_ref());
        if let Err(err) = &decoder
            && hw_device.is_some()
        {
            log::warn!("hardware decoder is not usable ({err}), falling back to CPU");
            hw_device = None;
            decoder = open_video_decoder(&input, codec_id, None);
        }
        let decoder = decoder?;
        let width = decoder.width();
        let height = decoder.height();

        let space = decoder.color_space();
        let range = decoder.color_range();
        let bt709 = match space {
            Space::BT709 | Space::BT2020NCL | Space::BT2020CL => true,
            Space::BT470BG | Space::SMPTE170M => false,
            _ => height > 576,
        };
        let full_range = matches!(range, Range::JPEG);

        let audio = input.streams().best(Type::Audio).map(|stream| {
            let id = stream.parameters().id();
            ffmpeg::codec::decoder::find(id)
                .map(|codec| codec.name().to_string())
                .unwrap_or_else(|| format!("{id:?}"))
        });

        let title = input
            .metadata()
            .get("title")
            .map(str::to_owned)
            .filter(|title| !title.trim().is_empty())
            .or_else(|| {
                path.file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| "Без названия".to_string());

        let info = MediaInfo {
            path: path.to_path_buf(),
            title,
            duration_ms,
            width,
            height,
            fps,
            codec: codec_name,
            audio,
        };

        Ok(Self {
            input,
            video_index,
            decoder,
            converter: VideoConverter::new(),
            time_base,
            start_ms,
            fps,
            last_pts_ms: 0,
            duration_ms,
            next: None,
            input_eof: false,
            eof_sent: false,
            discard_before: None,
            refresh: false,
            clock: Clock::new(),
            hw_device,
            used_hardware: false,
            bt709,
            full_range,
            info,
        })
    }

    pub fn seek(&mut self, seconds: f64) -> Result<(), ffmpeg::Error> {
        let target_ms = (seconds.max(0.0) * 1000.0) as i64;
        let target_ms = if self.duration_ms > 0 {
            target_ms.min(self.duration_ms)
        } else {
            target_ms
        };

        self.input.clear_eof();
        // FFmpeg seeks on the absolute timeline; add the stream start offset
        // (same convention as ffplay) so files with a nonzero start_time work.
        self.input.seek((self.start_ms + target_ms) * 1000, ..)?;
        self.decoder.flush();
        self.next = None;
        self.input_eof = false;
        self.eof_sent = false;
        self.discard_before = Some(target_ms);
        self.last_pts_ms = target_ms;
        self.refresh = true;
        self.clock.set_position(target_ms as f64);
        Ok(())
    }

    pub fn advance(
        &mut self,
        shared: &Shared,
        frames: &Mutex<Option<DecodedFrame>>,
        master_ms: Option<f64>,
    ) -> Result<(), ffmpeg::Error> {
        let paused = shared.paused.load(Ordering::Relaxed);
        self.clock.set_running(!paused);
        if let Some(master) = master_ms {
            self.clock.set_position(master);
        }

        if paused && !self.refresh {
            return Ok(());
        }

        if self.next.is_none() {
            self.next = self.decode_next();
        }
        let Some(frame) = self.next.take() else {
            shared.ended.store(true, Ordering::Relaxed);
            if self.duration_ms > 0 {
                shared
                    .position_ms
                    .store(self.duration_ms, Ordering::Relaxed);
            }
            self.clock.set_running(false);
            self.refresh = false;
            return Ok(());
        };

        if paused {
            self.clock.set_position(frame.pts_ms as f64);
            shared.position_ms.store(frame.pts_ms, Ordering::Relaxed);
            shared.hardware.store(self.used_hardware, Ordering::Relaxed);
            publish_frame(frame, frames);
            self.refresh = false;
            return Ok(());
        }

        let position = self.clock.position_ms();
        if (frame.pts_ms as f64) > position + 2.0 {
            self.next = Some(frame);
            return Ok(());
        }

        shared.position_ms.store(frame.pts_ms, Ordering::Relaxed);
        shared.hardware.store(self.used_hardware, Ordering::Relaxed);
        self.refresh = false;
        publish_frame(frame, frames);
        Ok(())
    }

    fn decode_next(&mut self) -> Option<PendingFrame> {
        loop {
            if let Some(frame) = self.receive_frame() {
                if let Some(pending) = self.make_pending(frame) {
                    return Some(pending);
                }
                continue;
            }
            if self.input_eof {
                return None;
            }
            match self.read_video_packet() {
                Some(packet) => {
                    if let Err(err) = self.decoder.send_packet(&packet)
                        && !is_eagain(&err)
                    {
                        log::warn!("decoder send_packet failed: {err}");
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

    fn receive_frame(&mut self) -> Option<VideoFrame> {
        let mut frame = VideoFrame::empty();
        match self.decoder.receive_frame(&mut frame) {
            Ok(()) => Some(frame),
            Err(err) => {
                if !is_eagain(&err) && !matches!(err, ffmpeg::Error::Eof) {
                    log::warn!("decoder receive_frame failed: {err}");
                }
                None
            }
        }
    }

    fn make_pending(&mut self, frame: VideoFrame) -> Option<PendingFrame> {
        let pts_ms = match frame.pts() {
            Some(pts) => pts.rescale(self.time_base, Rational::new(1, 1000)) - self.start_ms,
            None => self.last_pts_ms + (1000.0 / self.fps.max(1.0)) as i64,
        };
        let pts_ms = pts_ms.max(0);

        if let Some(limit) = self.discard_before {
            self.last_pts_ms = pts_ms;
            if pts_ms + 30 < limit {
                return None;
            }
            self.discard_before = None;
        }
        self.last_pts_ms = pts_ms;

        let software;
        let source = if hwaccel::is_hardware_format(frame.format()) {
            software = hwaccel::to_software(&frame)?;
            self.used_hardware = true;
            &software
        } else {
            &frame
        };

        let data = if let Some((y, uv, width, height)) = self.converter.to_nv12(source) {
            log::trace!("frame {pts_ms} ms -> NV12 {width}x{height}");
            FrameData::Nv12 {
                y,
                uv,
                width,
                height,
                bt709: self.bt709,
                full_range: self.full_range,
            }
        } else {
            let (rgba, width, height) = self.converter.to_rgba(source)?;
            log::debug!("frame {pts_ms} ms -> RGBA {width}x{height} (fallback)");
            FrameData::Rgba {
                data: rgba,
                width,
                height,
            }
        };

        Some(PendingFrame { data, pts_ms })
    }

    fn read_video_packet(&mut self) -> Option<Packet> {
        loop {
            let (stream, packet) = self.input.packets().next()?;
            let index = stream.index();
            if index == self.video_index {
                return Some(packet);
            }
        }
    }
}

fn publish_frame(frame: PendingFrame, frames: &Mutex<Option<DecodedFrame>>) {
    if let Ok(mut slot) = frames.lock() {
        *slot = Some(DecodedFrame {
            pts_ms: frame.pts_ms,
            data: frame.data,
        });
    }
}
