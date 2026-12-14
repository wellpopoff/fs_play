# Architecture

## Threads and data flow

```text
+---------------------- UI thread (eframe/egui + wgpu) ----------------------+
| input, playlist, settings, fullscreen/monitor, tray, help, IPC polling     |
| paints video via egui_wgpu callback (WGSL YUV→RGB shader)                  |
+------------------------------------+---------------------------------------+
                                     | DecodedFrame (NV12 planes / RGBA)
                         Arc<Mutex<Option<DecodedFrame>>>
                                     |
+------------------------------ player-engine thread ------------------------+
| demux (FFmpeg avformat) → video decoder (CPU or D3D11VA)                   |
| → hw transfer → NV12 conversion → pacing against the master clock          |
+------------------------------------+---------------------------------------+
                                     | audio position (master clock)
+------------------------------ player-audio thread -------------------------+
| own demuxer → audio decoder → libswresample → ring buffer                  |
| cpal/WASAPI output callback consumes samples and reports the position      |
+----------------------------------------------------------------------------+
```

The audio thread owns the master clock. The video engine presents a frame when
its PTS is not in the future relative to the audio position. Without an audio
track the engine falls back to a monotonic wall clock.

## Modules

| Module | Responsibility |
|---|---|
| `main.rs` | logging, FFmpeg init, CLI flags, single-instance guard |
| `app.rs` | eframe app: video area, controls, playlist, settings, help, input |
| `config.rs` | `%APPDATA%\fs_play\settings.json`, migration, autostart |
| `video_renderer.rs` | wgpu pipeline, NV12 textures, uniforms, paint callback |
| `playback/mod.rs` | `Player` API, engine thread, commands, shared state |
| `playback/session.rs` | video session: demux, decode, seek, NV12 conversion |
| `playback/audio.rs` | audio session: resampling, WASAPI sink, master clock |
| `playback/audio_only.rs` | playback of audio files without a video stream |
| `playback/hwaccel.rs` | D3D11VA device creation and hw→system frame transfer |
| `playback/clock.rs` | wall clock helper |
| `platform/tray.rs` | tray icon and menu |
| `platform/single_instance.rs` | named mutex + named pipe + process fallback |
| `platform/registry.rs` | HKCU registry helpers |
| `platform/associations.rs` | ProgID, “Open with”, legacy cleanup |
| `platform/window.rs` | monitors, window geometry, dark title bar |
| `platform/power.rs` | keep display awake while playing |

## Video pipeline

1. Demux with FFmpeg; only video packets are routed to the video decoder.
2. Create a D3D11VA device (if enabled) and attach `hw_device_ctx` to the codec
   context. Codecs that cannot use it silently decode on the CPU.
3. Receive frames. Hardware frames are copied to system memory with
   `av_hwframe_transfer_data` (NV12/P010).
4. Convert to NV12 with swscale unless the frame is already NV12. The planes are
   copied into compact buffers (row alignment handled later in the renderer).
5. The UI uploads Y and UV planes into `R8Unorm` and `Rg8Unorm` textures
   (`write_texture` rows padded to 256 bytes when needed).
6. A WGSL shader converts YUV to RGB using BT.601/BT.709 coefficients and
   limited/full range; the result is drawn into the video rectangle.

Seeking: `avformat_seek_file`, decoder flush, frames before the target time are
discarded, and the clock is anchored at the target.

## Audio pipeline

- Independent demuxer/decoder thread; `libswresample` converts to device rate and
  F32 stereo (or mono for mono devices); samples go to a ring buffer.
- The cpal callback pops samples, applies volume/mute, counts played frames and
  publishes `position = base + played_frames / rate`.
- Seek drops samples before the requested PTS and re-anchors the position.
- When the audio stream ends and the buffer is empty, the engine releases the
  master clock so a video stream longer than the audio can finish normally.

## Fullscreen and monitors

Monitors are enumerated via `EnumDisplayMonitors`/`GetMonitorInfoW`. If a monitor
is explicitly selected, the window is moved to its origin before
`ViewportCommand::Fullscreen(true)`; otherwise the current monitor is used. The
window rectangle is saved before entering fullscreen and restored after leaving.

## Single instance

A named mutex (`Local\fs_play.SingleInstance.2026`) is the primary lock. If it is
inaccessible (different integrity level), or cannot be created, the process list
is checked for another `fs_play.exe`. A secondary process sends its file path (or
`show`) through the named pipe and exits.

## Settings

JSON in `%APPDATA%\fs_play\settings.json`. `settings_version` drives migrations;
files without the version are migrated (fullscreen on start, repeat one file).
Window geometry is stored as outer position + client size. Changes are saved
automatically (about 3 s after a change) and on exit.
