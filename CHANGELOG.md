# Changelog

All notable changes to this project.

## [0.3.0] — 2026-12-15

### Added

- Fullscreen-on-start is the default (configurable).
- Monitor selection for fullscreen mode, applied immediately.
- Built-in help window (`F1`, `?` button, tray menu, settings).
- Detailed `HELP.html` / `HELP.txt` shipped with the player and shown by the installer;
  Start-menu help shortcut.
- Audio-only playback (MP3/FLAC/WAV/OGG) with an “AUDIO” screen.
- Persistence for all user settings: volume, mute, repeat, shuffle, close-to-tray,
  autostart, hardware decoding, fullscreen start, monitor, playlist visibility,
  last folder, window position and client size.
- Fallback single-instance detection via the process list.
- New application, tray (playing and paused) and UI icons; unified green palette.
- Kiosk mode (`--kiosk` or settings): fullscreen video with no controls, mouse,
  touch and drag-and-drop disabled, Windows hot corners blocked, exit only via
  `Esc`.
- 32-bit (x86) build: `fs_play-Setup-x86.exe` installer and
  `fs_play-portable-x86.zip` portable archive; FFmpeg 9.1 x86 LGPL shared is built
  from source.
- GitHub CI/release workflows (repository preparation).

### Changed

- Modern interface: dark theme with green accents, floating control dock with a
  custom seek bar, icon buttons with tooltips, welcome and audio cards, refreshed
  playlist, modal settings and help windows.
- Renamed the product, executable, installer, registry keys, tray, documentation and
  settings folder to **fs_play**.
- Settings from the old `RustPlayer` folder are migrated automatically; legacy
  registry entries are removed.
- Settings schema versioning (`settings_version`); old files are migrated.

### Fixed

- Named-pipe race could lose the file forwarded by a second launch.
- `Applications\<exe>.exe` registry key was created with a duplicated extension.
- Double-click on video no longer toggles pause (single-click pause is deferred).
- Window geometry was not restored after leaving fullscreen; size drifted because
  outer and inner sizes were mixed.
- “System/default” monitor no longer forces the primary monitor.
- Hidden tray window requested repaints every 4 ms.
- No-op registry values/keys were left behind on uninstall.
- Audio device rate/channels were hardcoded; planar frames produced silence.
- Audio after seek started at a keyframe and lost A/V sync.
- JSON settings with a UTF-8 BOM were ignored.
- Alignment padding from FFmpeg audio frames could leak into the audio buffer, and
  video/audio frame buffers were not checked for sufficient length.
- The cursor is now reliably hidden in kiosk mode, even while the mouse moves,
  and shown again after leaving with `Esc`.
- A new file always starts playback from the beginning; a stale seek-drag position
  is no longer carried over to another file.
- Window geometry is not captured during the fullscreen-exit transition.
- Audio is paused as well when video playback fails.
- Seeking accounts for the stream `start_time` (files with a nonzero start, e.g. TS).
- The “Watch again” button now has sufficient contrast.
- Settings are saved atomically; a crash mid-write cannot corrupt the file.
- Forwarding a path from a second instance is no longer truncated at 4096 bytes.
- FFmpeg DLL copying compares modification time, not only size.
- Clicking the settings scrollbar no longer toggles options accidentally.

## [0.1.0] — 2026-12-14

First working build: FFmpeg 9.1 decoding, D3D11VA, NV12 GPU shader, audio clock,
playlist, repeat, tray, associations, autostart, installer and portable package.
