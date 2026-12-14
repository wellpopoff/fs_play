# Contributing

Thanks for your interest in fs_play!

## Development setup

1. Install Rust (MSVC toolchain) and Visual Studio Build Tools (C++).
2. From the repository root: `.\scripts\build.ps1` (it downloads FFmpeg and
   libclang into ignored `tools/`).
3. Run: `.\scripts\run.ps1 "D:\video.mkv"`.

## Before a pull request

```powershell
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test --release
```

- Keep the public UI in Russian unless the change is specifically about
  localization.
- Do not commit `target/`, `tools/`, `dist/`, `tmp/`, `SESSION.md` or personal
  settings.
- Add a note to `CHANGELOG.md` (and `CHANGELOG.ru.md`) for user-visible changes.

## Reporting bugs

Open an issue with:

- Windows version, GPU and driver version;
- the FFmpeg version from the log (`fs_play.exe` run from a terminal);
- the file container/codec and whether the status bar shows `D3D11VA` or `CPU`;
- steps to reproduce and, if possible, a short sample.

Do not attach copyrighted media you cannot share; a synthetic sample or
`ffmpeg -f lavfi` command is enough.

## Code style

- Rust 2024 edition, `rustfmt` defaults.
- Keep platform-specific code in `src/platform/`.
- Prefer small, focused modules and clear logging via `log`.
- Unsafe blocks must have a `// SAFETY:` comment.

By contributing you agree that your code is licensed under the MIT license.
