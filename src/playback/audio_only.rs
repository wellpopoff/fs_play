//! Minimal session for audio-only files (mp3/flac/...).
//!
//! Video decoding is not involved; the audio clock drives the position and the
//! end of the audio stream marks playback as finished.

use std::path::Path;

use ffmpeg::media::Type;
use ffmpeg_next as ffmpeg;

use super::Shared;
use super::audio::AudioShared;
use super::session::MediaInfo;
use std::sync::atomic::Ordering;

pub struct AudioOnlySession {
    pub info: MediaInfo,
    duration_ms: i64,
    last_position_ms: i64,
}

impl AudioOnlySession {
    pub fn open(path: &Path) -> Result<Self, ffmpeg::Error> {
        let input = ffmpeg::format::input(path)?;

        let duration_ms = if input.duration() > 0 {
            input.duration() / 1000
        } else {
            0
        };

        let codec_name = {
            let stream = input
                .streams()
                .best(Type::Audio)
                .ok_or(ffmpeg::Error::StreamNotFound)?;
            let id = stream.parameters().id();
            ffmpeg::codec::decoder::find(id)
                .ok_or(ffmpeg::Error::DecoderNotFound)?
                .name()
                .to_string()
        };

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
            width: 0,
            height: 0,
            fps: 0.0,
            codec: codec_name,
            audio: None,
        };

        Ok(Self {
            info,
            duration_ms,
            last_position_ms: 0,
        })
    }

    pub fn advance(&mut self, shared: &Shared, audio: &AudioShared) -> Result<(), ffmpeg::Error> {
        if shared.paused.load(Ordering::Relaxed) {
            return Ok(());
        }

        if let Some(position) = audio.master_position_ms() {
            self.last_position_ms = position;
        }
        shared
            .position_ms
            .store(self.last_position_ms, Ordering::Relaxed);

        let finished = audio.is_finished()
            || (self.duration_ms > 0 && self.last_position_ms >= self.duration_ms - 60);
        if finished {
            shared.ended.store(true, Ordering::Relaxed);
            shared.position_ms.store(
                self.duration_ms.max(self.last_position_ms),
                Ordering::Relaxed,
            );
        }
        Ok(())
    }
}
