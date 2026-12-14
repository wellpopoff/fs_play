# Third-party notices

`fs_play` is MIT-licensed. It uses third-party components with their own licenses.

## FFmpeg (LGPL 2.1 or later)

The player dynamically links against FFmpeg shared libraries
(`avcodec`, `avformat`, `avutil`, `swscale`, `swresample`, `avfilter`,
`avdevice`) built by the [BtbN/FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds)
project, configuration `ffmpeg-n9.1-latest-win64-lgpl-shared-9.1`.

- FFmpeg is licensed under the GNU Lesser General Public License, version 2.1
  or later (LGPL-2.1-or-later). See `LICENSE-FFmpeg.txt` in the release package.
- FFmpeg source code: <https://ffmpeg.org/download.html>
- The libraries are shipped as separate DLL files next to `fs_play.exe` and can be
  replaced with a compatible FFmpeg build.
- `fs_play` does not statically link FFmpeg and does not include GPL-only
  components in its default distribution.

## Rust crates

The project uses open-source Rust crates (see `Cargo.lock`), including:

- `eframe` / `egui` / `egui-wgpu` — MIT / Apache-2.0
- `wgpu`, `naga` — MIT / Apache-2.0
- `winit` — MIT / Apache-2.0
- `cpal` — MIT / Apache-2.0
- `tray-icon`, `muda` — MIT / Apache-2.0
- `windows` (windows-rs) — MIT / Apache-2.0
- `ffmpeg-next` — WTFPL; `ffmpeg-sys-next` — WTFPL
- `serde`, `serde_json` — MIT / Apache-2.0
- `rfd` — MIT
- `bytemuck` — Zlib / MIT / Apache-2.0

Copyright and license texts remain with their respective authors. When
redistributing binaries, keep the FFmpeg license file and this notice.

## Trademarks

Windows is a trademark of Microsoft Corporation. FFmpeg is a trademark of
Fabrice Bellard and the FFmpeg project. This project is not affiliated with
Microsoft or the FFmpeg project.
