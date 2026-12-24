# fs_play

[![CI](https://github.com/wellpopoff/fs_play/actions/workflows/ci.yml/badge.svg)](https://github.com/wellpopoff/fs_play/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/wellpopoff/fs_play)](https://github.com/wellpopoff/fs_play/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6)

**fs_play** is a Windows video player written in Rust with full FFmpeg support:
GPU video output, D3D11VA hardware decoding, audio-clock synchronization, tray,
playlists, repeat modes and a fullscreen-first UI.

Русская документация: [README.ru.md](README.ru.md) · [docs/USER_GUIDE.ru.md](docs/USER_GUIDE.ru.md)

![fs_play main window](docs/images/main-window.png)

## Features

- **Full FFmpeg 9.1** (LGPL shared): MP4, MKV, AVI, MOV, WebM, WMV, FLV, TS/M2TS,
  OGV and anything FFmpeg can open.
- **Video**: H.264, HEVC (including 10-bit), VP9, AV1, MPEG-2 and more.
- **Audio**: AAC, MP3, AC3, FLAC, Opus, Vorbis, WAV; audio-only files are supported.
- **D3D11VA** hardware decoding with automatic CPU fallback; NV12 planes are
  converted to RGB by a WGSL shader on the GPU.
- **Audio master clock**: video is synchronized to audio playback.
- **Fullscreen-first**: starts in fullscreen by default; only video is visible,
  controls and cursor appear on demand. Choose the fullscreen monitor in settings.
- **Kiosk mode**: fullscreen video without any controls; mouse, touch and
  drag-and-drop are disabled, Windows hot corners are blocked; `Esc` is the only
  way out.
- **Playlist** (file/folder/drag & drop), repeat off/all/one (one file by default),
  shuffle, next/previous.
- **Tray**: show/hide, play/pause, next, repeat, help, exit; close-to-tray.
- **Single instance**: a second launch forwards its file (or shows the window) to
  the running player and exits.
- **Windows integration**: “Open with” associations, autostart, dark title bar,
  sleep prevention while playing.
- **All user settings are persisted** in `%APPDATA%\fs_play\settings.json`.

## Screenshots

| Playlist | Settings |
|---|---|
| ![](docs/images/playlist.png) | ![](docs/images/settings.png) |

![Help](docs/images/help.png)

## Install

Download from the [Releases](https://github.com/wellpopoff/fs_play/releases) section:

- `fs_play-Setup-x64.exe` / `fs_play-portable-x64.zip` — 64-bit build (recommended
  for Windows 10/11 x64).
- `fs_play-Setup-x86.exe` / `fs_play-portable-x86.zip` — 32-bit build for Windows
  x86 and 32-bit setups.

The installer adds file associations, autostart and a help shortcut. No Visual
C++ Redistributable is required. Windows 10/11 (x64 or x86) is supported. The
executable is not code-signed, so SmartScreen may show a warning (“More info” →
“Run anyway”).

## Quick start

1. Launch `fs_play.exe`. With default settings the player opens in fullscreen.
2. Press `Ctrl+O` or drag a file/folder into the window.
3. Press `F1` for the built-in help, `F2` for settings.
4. Press `Esc` to leave fullscreen, `F11`/`Alt+Enter` to return.

## Hotkeys

| Keys | Action |
|---|---|
| `Space` / click on video | play / pause |
| `←` / `→` | seek −5 / +5 s |
| `Shift`+`←`/`→` | seek −30 / +30 s |
| `↑` / `↓` | volume |
| `M` | mute |
| `N`, `PageDown` | next file |
| `P`, `PageUp` | previous file / restart |
| `R` | repeat mode |
| `L` | playlist |
| `F`, `F11`, `Alt+Enter`, double click | fullscreen |
| `Esc` | leave fullscreen / close help |
| `Ctrl+O` | open file |
| `F2`, `Ctrl+,` | settings |
| `F1` | help |

## Command line

```text
fs_play.exe "D:\video.mkv"     open a file
fs_play.exe --register         add "Open with" associations
fs_play.exe --unregister       remove associations
fs_play.exe --autostart        enable autostart
fs_play.exe --no-autostart     disable autostart
fs_play.exe --kiosk            start in kiosk mode
```

## Build

Requirements: Rust (MSVC toolchain), Visual Studio Build Tools (C++), Python +
pip (libclang), internet for the first build. Inno Setup 6 is needed only for the
installer.

```powershell
# from the repository root
.\scripts\build.ps1                 # debug build
.\scripts\build.ps1 -Release        # release build + dist\fs_play
.\scripts\build.ps1 -Release -Package  # portable zip
.\scripts\build.ps1 -Arch x86 -Release -Package  # 32-bit build
```

The script downloads FFmpeg 9.1 LGPL shared (BtbN) into `tools\ffmpeg` for x64; for
x86 it builds 32-bit FFmpeg 9.1 from source into `tools\ffmpeg-x86` (MSVC x86 and
portable MSYS2 are required — see `scripts\build-ffmpeg-x86.ps1`). libclang is
installed into `tools\libclang`. See [docs/BUILDING.md](docs/BUILDING.md) for manual
setup and CI details.

## Documentation

- [User guide](docs/USER_GUIDE.md) · [Руководство (RU)](docs/USER_GUIDE.ru.md)
- [Building](docs/BUILDING.md) · [Сборка (RU)](docs/BUILDING.ru.md)
- [Architecture](docs/ARCHITECTURE.md) · [Архитектура (RU)](docs/ARCHITECTURE.ru.md)
- [FAQ](docs/FAQ.md) · [FAQ (RU)](docs/FAQ.ru.md)
- [Changelog](CHANGELOG.md) · [История (RU)](CHANGELOG.ru.md)
- [Roadmap](ROADMAP.md) · [Планы (RU)](ROADMAP.ru.md)
- [Security](SECURITY.md) · [Безопасность (RU)](SECURITY.ru.md)
- [Contributing](CONTRIBUTING.md) · [Участие (RU)](CONTRIBUTING.ru.md)
- [Publishing to GitHub](docs/GITHUB_PUBLISH.md)
- In-app help: `F1`; shipped `HELP.html` / `HELP.txt`.

## AI-assisted development

**Some of the code, documentation, and build scripts were written with the
help of artificial intelligence** — the OpenCode assistant and large language
models — under the direction, review, and editing of the project author. AI
tools were used for drafting code, texts, build instructions, debugging, and
release materials. The author is responsible for the final code, architectural
decisions, licensing, and distribution; AI is not credited as, or considered to
be, an author or copyright holder.

## License

Source code is licensed under the **MIT License** — see [LICENSE](LICENSE).
FFmpeg is used as external LGPL 2.1+ shared libraries; see
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and `LICENSE-FFmpeg.txt` in the
release package.
