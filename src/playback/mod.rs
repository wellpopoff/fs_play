use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

mod audio;
mod audio_only;
mod clock;
mod hwaccel;
mod session;

pub use session::MediaInfo;

use audio::{AudioEngine, AudioShared};
use audio_only::AudioOnlySession;
use session::Session;

/// Frame payload ready for rendering.
#[derive(Clone)]
pub enum FrameData {
    Rgba {
        data: Vec<u8>,
        width: usize,
        height: usize,
    },
    Nv12 {
        y: Vec<u8>,
        uv: Vec<u8>,
        width: usize,
        height: usize,
        bt709: bool,
        full_range: bool,
    },
}

/// Video frame ready for the UI thread.
#[derive(Clone)]
pub struct DecodedFrame {
    #[allow(dead_code)]
    pub pts_ms: i64,
    pub data: FrameData,
}

/// Snapshot of the playback state for the UI.
#[derive(Clone, Default)]
pub struct Snapshot {
    pub position_ms: i64,
    pub duration_ms: i64,
    pub paused: bool,
    pub ended: bool,
    pub hardware: bool,
    pub info: Option<MediaInfo>,
    pub error: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug)]
enum Command {
    Open(PathBuf),
    TogglePause,
    Play,
    Pause,
    Seek(f64),
    Stop,
    Quit,
}

struct Shared {
    position_ms: AtomicI64,
    paused: AtomicBool,
    ended: AtomicBool,
    hardware: AtomicBool,
    hardware_enabled: AtomicBool,
    ui_active: AtomicBool,
    info: Mutex<Option<MediaInfo>>,
    error: Mutex<Option<String>>,
    quit: AtomicBool,
}

pub struct Player {
    tx: Sender<Command>,
    shared: Arc<Shared>,
    frames: Arc<Mutex<Option<DecodedFrame>>>,
    audio: AudioEngine,
    audio_shared: Arc<AudioShared>,
    handle: Option<JoinHandle<()>>,
}

impl Player {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared {
            position_ms: AtomicI64::new(0),
            paused: AtomicBool::new(true),
            ended: AtomicBool::new(false),
            hardware: AtomicBool::new(false),
            hardware_enabled: AtomicBool::new(true),
            ui_active: AtomicBool::new(true),
            info: Mutex::new(None),
            error: Mutex::new(None),
            quit: AtomicBool::new(false),
        });
        let frames = Arc::new(Mutex::new(None));

        let thread_shared = Arc::clone(&shared);
        let thread_frames = Arc::clone(&frames);
        let audio = AudioEngine::new();
        let audio_shared = audio.shared();
        let thread_audio = Arc::clone(&audio_shared);
        let handle = thread::Builder::new()
            .name("player-engine".into())
            .spawn(move || engine(rx, thread_shared, thread_frames, thread_audio))
            .expect("cannot spawn player engine thread");

        Self {
            tx,
            shared,
            frames,
            audio,
            audio_shared,
            handle: Some(handle),
        }
    }

    pub fn open(&self, path: PathBuf) {
        // A new file always starts from the beginning, regardless of the
        // previous playback position or pause state.
        self.shared.position_ms.store(0, Ordering::Relaxed);
        self.shared.ended.store(false, Ordering::Relaxed);
        self.shared.paused.store(false, Ordering::Relaxed);
        self.audio.open(path.clone());
        let _ = self.tx.send(Command::Open(path));
        self.seek(0.0);
        self.audio.play();
    }

    pub fn toggle_pause(&self) {
        let paused = !self.shared.paused.load(Ordering::Relaxed);
        if !paused && self.shared.ended.load(Ordering::Relaxed) {
            self.audio.seek(0.0);
        }
        self.shared.paused.store(paused, Ordering::Relaxed);
        if paused {
            self.audio.pause();
            let _ = self.tx.send(Command::Pause);
        } else {
            self.audio.play();
            let _ = self.tx.send(Command::Play);
        }
    }

    pub fn play(&self) {
        self.audio.play();
        let _ = self.tx.send(Command::Play);
    }

    #[allow(dead_code)]
    pub fn pause(&self) {
        self.audio.pause();
        let _ = self.tx.send(Command::Pause);
    }

    /// Seek to the given position in seconds.
    pub fn seek(&self, seconds: f64) {
        self.audio.seek(seconds);
        let _ = self.tx.send(Command::Seek(seconds.max(0.0)));
    }

    pub fn set_volume(&self, volume: f32) {
        self.audio.set_volume(volume);
    }

    pub fn set_hardware_decoding(&self, enabled: bool) {
        self.shared
            .hardware_enabled
            .store(enabled, Ordering::Relaxed);
    }

    /// Tell the engine whether the window is visible. Video decoding is paused
    /// while the player sits in the tray; audio keeps playing.
    pub fn set_ui_active(&self, active: bool) {
        self.shared.ui_active.store(active, Ordering::Relaxed);
    }

    pub fn master_position_ms(&self) -> Option<i64> {
        self.audio_shared.master_position_ms()
    }

    /// Take the newest decoded frame (if any). Older frames are dropped.
    pub fn take_frame(&self) -> Option<DecodedFrame> {
        self.frames.lock().ok().and_then(|mut slot| slot.take())
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            position_ms: self.shared.position_ms.load(Ordering::Relaxed),
            duration_ms: self
                .shared
                .info
                .lock()
                .ok()
                .and_then(|info| info.as_ref().map(|i| i.duration_ms))
                .unwrap_or(0),
            paused: self.shared.paused.load(Ordering::Relaxed),
            ended: self.shared.ended.load(Ordering::Relaxed),
            hardware: self.shared.hardware.load(Ordering::Relaxed),
            info: self.shared.info.lock().ok().and_then(|info| info.clone()),
            error: self.shared.error.lock().ok().and_then(|err| err.clone()),
        }
    }

    pub fn shutdown(&mut self) {
        if let Some(handle) = self.handle.take() {
            self.shared.quit.store(true, Ordering::Relaxed);
            let _ = self.tx.send(Command::Quit);
            let _ = handle.join();
        }
        self.audio.shutdown();
    }
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.shutdown();
    }
}

enum Active {
    Video(Box<Session>),
    Audio(AudioOnlySession),
}

fn engine(
    rx: Receiver<Command>,
    shared: Arc<Shared>,
    frames: Arc<Mutex<Option<DecodedFrame>>>,
    audio: Arc<AudioShared>,
) {
    let mut session: Option<Active> = None;

    loop {
        if shared.quit.load(Ordering::Relaxed) {
            return;
        }

        loop {
            match rx.try_recv() {
                Ok(Command::Quit) => return,
                Ok(Command::Open(path)) => {
                    if let Ok(mut slot) = frames.lock() {
                        *slot = None;
                    }
                    if let Ok(mut info) = shared.info.lock() {
                        *info = None;
                    }
                    if let Ok(mut err) = shared.error.lock() {
                        *err = None;
                    }
                    shared.ended.store(false, Ordering::Relaxed);
                    shared.hardware.store(false, Ordering::Relaxed);
                    shared.position_ms.store(0, Ordering::Relaxed);

                    let use_hardware = shared.hardware_enabled.load(Ordering::Relaxed);
                    session = open_session(&path, use_hardware, &shared);
                }
                Ok(Command::TogglePause) => {
                    let paused = !shared.paused.load(Ordering::Relaxed);
                    shared.paused.store(paused, Ordering::Relaxed);
                    if !paused && shared.ended.load(Ordering::Relaxed) {
                        if let Some(Active::Video(session)) = session.as_mut() {
                            let _ = session.seek(0.0);
                        }
                        shared.ended.store(false, Ordering::Relaxed);
                    }
                }
                Ok(Command::Play) => {
                    if shared.ended.load(Ordering::Relaxed) {
                        if let Some(Active::Video(session)) = session.as_mut() {
                            let _ = session.seek(0.0);
                        }
                        shared.ended.store(false, Ordering::Relaxed);
                    }
                    shared.paused.store(false, Ordering::Relaxed);
                }
                Ok(Command::Pause) => {
                    shared.paused.store(true, Ordering::Relaxed);
                }
                Ok(Command::Seek(seconds)) => {
                    if let Some(Active::Video(session)) = session.as_mut()
                        && let Err(err) = session.seek(seconds)
                    {
                        log::warn!("seek failed: {err}");
                    }
                    shared.ended.store(false, Ordering::Relaxed);
                    shared
                        .position_ms
                        .store((seconds * 1000.0) as i64, Ordering::Relaxed);
                }
                Ok(Command::Stop) => {
                    if let Ok(mut slot) = frames.lock() {
                        *slot = None;
                    }
                    if let Ok(mut info) = shared.info.lock() {
                        *info = None;
                    }
                    session = None;
                    shared.paused.store(true, Ordering::Relaxed);
                    shared.position_ms.store(0, Ordering::Relaxed);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        let mut failed = false;
        match session.as_mut() {
            Some(Active::Video(video)) => {
                if shared.ui_active.load(Ordering::Relaxed) {
                    let master = audio.master_position_ms().map(|ms| ms as f64);
                    if let Err(err) = video.advance(&shared, &frames, master) {
                        log::error!("playback error: {err}");
                        if let Ok(mut slot) = shared.error.lock() {
                            *slot = Some(format!("Ошибка воспроизведения: {err}"));
                        }
                        audio.request_pause();
                        failed = true;
                    }
                }
            }
            Some(Active::Audio(audio_only)) => {
                if let Err(err) = audio_only.advance(&shared, &audio) {
                    log::error!("playback error: {err}");
                    if let Ok(mut slot) = shared.error.lock() {
                        *slot = Some(format!("Ошибка воспроизведения: {err}"));
                    }
                    failed = true;
                }
            }
            None => {}
        }
        if failed {
            session = None;
            shared.paused.store(true, Ordering::Relaxed);
        }

        let playing = session.is_some() && !shared.paused.load(Ordering::Relaxed);
        thread::sleep(Duration::from_millis(if playing { 2 } else { 15 }));
    }
}

/// Open a file as a video session, falling back to audio-only playback.
fn open_session(path: &std::path::Path, use_hardware: bool, shared: &Shared) -> Option<Active> {
    match Session::open(path, use_hardware) {
        Ok(video) => {
            if let Ok(mut info) = shared.info.lock() {
                *info = Some(video.info.clone());
            }
            shared.paused.store(false, Ordering::Relaxed);
            Some(Active::Video(Box::new(video)))
        }
        Err(video_err) => match AudioOnlySession::open(path) {
            Ok(audio_only) => {
                log::info!("no video stream, playing audio only: {video_err}");
                if let Ok(mut info) = shared.info.lock() {
                    *info = Some(audio_only.info.clone());
                }
                shared.paused.store(false, Ordering::Relaxed);
                Some(Active::Audio(audio_only))
            }
            Err(audio_err) => {
                log::error!(
                    "cannot open {}: video: {video_err}, audio: {audio_err}",
                    path.display()
                );
                if let Ok(mut slot) = shared.error.lock() {
                    *slot = Some(format!("Не удалось открыть файл: {video_err}"));
                }
                shared.paused.store(true, Ordering::Relaxed);
                None
            }
        },
    }
}
