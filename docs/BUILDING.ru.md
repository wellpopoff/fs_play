# Сборка fs_play

## Требования

- Windows 10/11 x64
- Rust stable с MSVC (`x86_64-pc-windows-msvc`)
- Visual Studio Build Tools с «Desktop development with C++» (линкер MSVC, Windows SDK)
- Python 3 + pip (для установки `libclang.dll` для bindgen)
- Интернет при первой сборке (скачивание FFmpeg SDK)
- Опционально: Inno Setup 6 для `fs_play-Setup-x64.exe`

## Сборка одной командой

Из корня репозитория:

```powershell
.\scripts\build.ps1                 # debug, target\debug\fs_play.exe
.\scripts\build.ps1 -Release        # release + dist\fs_play
.\scripts\build.ps1 -Release -Package  # release + dist\fs_play + portable zip
```

`build.ps1` делает всё сам:

1. Скачивает FFmpeg 9.1 LGPL shared (BtbN) в `tools\ffmpeg`
   (`include`, MSVC `.lib`, DLL, `LICENSE.txt`).
2. Ставит `libclang` в `tools\libclang` через pip (без прав администратора).
3. Задаёт `FFMPEG_DIR` и `LIBCLANG_PATH`, запускает `cargo build`.
4. Копирует DLL FFmpeg рядом с exe.
5. Для release: собирает `dist\fs_play` (exe, DLL, README, справка).

Запуск: `.\scripts\run.ps1 "D:\video.mkv"`.

## Ручная настройка

```powershell
$env:FFMPEG_DIR   = "tools\ffmpeg"
$env:LIBCLANG_PATH = "tools\libclang\clang\native"
cargo build --release
```

Для `ffmpeg-sys-next` нужны заголовки и импорт-библиотеки FFmpeg (`FFMPEG_DIR`)
и `libclang.dll` (`LIBCLANG_PATH`). `.cargo/config.toml` уже указывает на
структуру `tools/`, которую создаёт `build.ps1`.

## Установщик

```powershell
iscc installer\fs_play.iss
```

Скрипт ожидает готовую папку `dist\fs_play` и создаёт
`dist\fs_play-Setup-x64.exe`. Установщик: ярлыки, ассоциации по галочке,
автозапуск по галочке, страница и ярлык справки, чистое удаление.

## Качество кода

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release
```

## CI

GitHub Actions:

- `.github/workflows/ci.yml` — форматирование, clippy, сборка и тесты на каждый push/PR.
- `.github/workflows/release.yml` — portable-пакет и установщик по тегу `v*`,
  с загрузкой в GitHub Release.

Workflow ставит LLVM (для libclang) и вызывает `scripts/build.ps1` — тот же путь
сборки, что и локально.

## Структура проекта

```text
Cargo.toml, build.rs      crate и ресурсы Windows
src/                      код приложения
src/shaders/              WGSL-шейдер YUV→RGB
assets/                   иконка
installer/                скрипт Inno Setup
scripts/                  сборка/запуск
docs/                     документация
tools/ (игнорируется)     FFmpeg SDK и libclang
target/ (игнорируется)    артефакты Cargo
dist/ (игнорируется)      готовые пакеты
```
