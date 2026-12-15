# fs_play user guide

fs_play is a video player for Windows 10/11 written in Rust with full FFmpeg
support. It decodes video and audio with FFmpeg libraries, renders frames on the
GPU, supports fullscreen playback, the system tray, playlists and repeat modes.

## Requirements

- Windows 10 or 11, x64.
- No Visual C++ Redistributable: the CRT is linked statically and FFmpeg DLLs are
  shipped with the player.
- An unsigned executable: SmartScreen may warn on first launch.

## Formats

- Containers: MP4, MKV, AVI, MOV, WebM, WMV, FLV, TS/M2TS, OGV and anything
  FFmpeg 9.1 can open.
- Video: H.264, HEVC (10-bit), VP9, AV1, MPEG-2, VP8 and more.
- Audio: AAC, MP3, AC3, FLAC, Opus, Vorbis, WAV. Audio-only files play on the
  AUDIO screen.

## Playback

- Open a file with `Ctrl+O`, the **File…** button, a double click in Explorer, or
  by dropping it into the window.
- Play/pause: `Space`, the button, or a single click on the video (the click is
  delayed by 300 ms so a double click does not pause playback).
- Seek: `←`/`→` (±5 s), `Shift+←`/`→` (±30 s), or the timeline.
- Volume: `↑`/`↓` or the slider; `M` mutes.
- The end of a file shows “The end” with a replay button unless repeat is enabled.

## Fullscreen and monitor

- The player starts in fullscreen by default. Disable this in settings if needed.
- In fullscreen only the video is visible. The transport bar and cursor appear
  when you move the mouse or press a key, then hide again.
- `Esc` leaves fullscreen; `F`, `F11`, `Alt+Enter` or a double click enter it.
- Settings → **Monitor for fullscreen** selects a monitor. “System (default)”
  uses the monitor where the window currently is.

## Kiosk mode

- Enable it with **Kiosk mode** in settings or with the `--kiosk` command-line
  flag (optionally together with a file or folder).
- The player runs fullscreen on the selected monitor: the control dock, playlist,
  cursor and tray icon are hidden.
- Mouse, touch and drag-and-drop do not control playback. Playback keys (Space,
  arrows, `M`, `N`/`P`, `R`) keep working.
- `Esc` is the only way out; close requests and `Alt+F4` are ignored.
- Windows hot corners and edges are blocked: the cursor is clipped inside the
  screen with a small inset from the monitor edges.
- Pressing `Esc` returns to the normal windowed mode and turns off the kiosk
  setting.

## Playlist and repeat

- Open a folder to add all supported files (sorted by name), or drop several files.
- Playlist panel: `L` or the **Playlist** button. Click an item to play it.
- Repeat: off / all / one. The default is **one file**. With “all” the next item
  plays at the end; with “one” the file restarts.
- Shuffle is available in the playlist panel.
- `N`/`PageDown` — next, `P`/`PageUp` — previous (or restart if playback is past
  3 seconds).

## Tray and single instance

- Closing the window hides the player to the tray (configurable).
- Click the tray icon to show/hide the window.
- Tray menu: show/hide, play/pause, next file, repeat, help, exit.
- Only one copy of the player runs. A second launch forwards its file (or asks to
  show the window) to the running instance and exits.

## Settings (F2 or Ctrl+,)

- **Close window to tray** — hide instead of exit.
- **Start with Windows** — autostart for the current user (HKCU).
- **Hardware decoding (D3D11VA)** — disable only if the driver misbehaves.
- **Start in fullscreen** — enabled by default.
- **Monitor for fullscreen** — choose a specific monitor.
- **Kiosk mode** — fullscreen video without controls; `Esc` exits.
- **File associations** — add/remove the “Open with” entry.
- **Help** — opens the built-in help.

All settings are saved in `%APPDATA%\fs_play\settings.json`:

- volume, mute, repeat mode, shuffle;
- close-to-tray, autostart, hardware decoding;
- fullscreen start, kiosk mode, monitor;
- playlist visibility, last folder;
- window position and client size.

Changes are saved automatically (about 3 seconds after a change) and on exit.
The window size is stored as the client size, so the frame does not make it grow
on every start.

## Files and paths

- Settings: `%APPDATA%\fs_play\settings.json`.
- FFmpeg DLLs and `LICENSE-FFmpeg.txt`: next to `fs_play.exe`.
- Help: built-in (`F1`) and `HELP.html` / `HELP.txt` in the installation folder.

## Command line

```text
fs_play.exe "D:\video.mkv"
fs_play.exe --register       add “Open with” associations
fs_play.exe --unregister     remove associations
fs_play.exe --autostart      enable autostart
fs_play.exe --no-autostart   disable autostart
fs_play.exe --kiosk          start in kiosk mode
```

## Integration with Windows

- Associations are written to HKCU only (“Open with” list). Windows 11 does not
  allow changing the default handler silently; the user confirms it.
- Autostart uses `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- The display is kept awake while a video is playing.
- Dark title bar, per-monitor DPI awareness.

## Troubleshooting

See [FAQ.md](FAQ.md). Typical cases: SmartScreen warning, default handler on
Windows 11, 4K performance and audio device selection.

## Screenshots

| Main window | Playlist |
|---|---|
| ![Main window](images/main-window.png) | ![Playlist](images/playlist.png) |

| Settings | Help |
|---|---|
| ![Settings](images/settings.png) | ![Help](images/help.png) |