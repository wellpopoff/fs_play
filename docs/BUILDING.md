# Building fs_play

## Requirements

- Windows 10/11 x64
- Rust stable with the MSVC toolchain (`x86_64-pc-windows-msvc`)
- Visual Studio Build Tools with “Desktop development with C++” (MSVC linker, Windows SDK)
- Python 3 + pip (used to install `libclang.dll` for bindgen)
- Internet access on the first build (FFmpeg SDK download)
- Optional: Inno Setup 6 for `fs_play-Setup-x64.exe`

## One-command build

From the repository root:

```powershell
.\scripts\build.ps1                 # debug, target\debug\fs_play.exe
.\scripts\build.ps1 -Release        # release + dist\fs_play
.\scripts\build.ps1 -Release -Package  # release + dist\fs_play + portable zip
```

`build.ps1` prepares everything:

1. Downloads FFmpeg 9.1 LGPL shared (BtbN) to `tools\ffmpeg`
   (`include`, MSVC `.lib`, DLLs, `LICENSE.txt`).
2. Installs `libclang` into `tools\libclang` with pip (no admin rights).
3. Sets `FFMPEG_DIR` and `LIBCLANG_PATH` and runs `cargo build`.
4. Copies the FFmpeg DLLs next to the executable.
5. For release: fills `dist\fs_play` with the exe, DLLs, README and help.

Run the player: `.\scripts\run.ps1 "D:\video.mkv"`.

## Manual setup

```powershell
$env:FFMPEG_DIR   = "tools\ffmpeg"
$env:LIBCLANG_PATH = "tools\libclang\clang\native"
cargo build --release
```

Requirements for `ffmpeg-sys-next`: FFmpeg headers and import libraries
(`FFMPEG_DIR`) and `libclang.dll` (`LIBCLANG_PATH`). The `.cargo/config.toml`
already points to the `tools/` layout created by `build.ps1`.

## Installer

```powershell
iscc installer\fs_play.iss
```

The script expects `dist\fs_play` to contain the release files and writes
`dist\fs_play-Setup-x64.exe`. Installer features: shortcuts, optional file
associations, optional autostart, help page and help shortcut, clean uninstall.

## Code quality

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release
```

## Continuous integration

GitHub Actions workflows:

- `.github/workflows/ci.yml` — format, clippy, build and tests on every push/PR.
- `.github/workflows/release.yml` — build of the portable package and installer on
  tags `v*`, attached to the GitHub release.

The workflows call `scripts/build.ps1`, which downloads FFmpeg and installs
libclang, so the same build path is used locally and in CI.

## Project layout

```text
Cargo.toml, build.rs      crate and Windows resources
src/                      application code
src/shaders/              WGSL YUV→RGB shader
assets/                   icon
installer/                Inno Setup script
scripts/                  build/run helpers
docs/                     documentation
tools/ (ignored)          downloaded FFmpeg SDK and libclang
target/ (ignored)         Cargo build output
dist/ (ignored)           packaged artifacts
```
