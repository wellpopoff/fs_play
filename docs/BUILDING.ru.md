# Сборка fs_play

## Требования

- Windows 10 или 11 (x64 или x86).
- Стабильная версия Rust с набором инструментов MSVC; для 32-битной сборки
  дополнительно `rustup target add i686-pc-windows-msvc`.
- Visual Studio Build Tools с рабочей нагрузкой «Разработка классических
  приложений на C++» (Desktop development with C++): компоновщик MSVC, Windows
  SDK и 32-битные библиотеки x86.
- Python 3 и pip — для установки `libclang.dll`, необходимой bindgen.
- Доступ в интернет при первой сборке (загрузка FFmpeg SDK; для x86 также
  исходников FFmpeg и портативного MSYS2).
- Дополнительно: Inno Setup 6 — для создания `fs_play-Setup-x64.exe` и
  `fs_play-Setup-x86.exe`.

## Сборка одной командой

Из корня репозитория:

```powershell
.\scripts\build.ps1                    # отладочная сборка, target\debug\fs_play.exe
.\scripts\build.ps1 -Release           # release-сборка + dist\fs_play
.\scripts\build.ps1 -Release -Package  # release-сборка + dist\fs_play + portable-архив
.\scripts\build.ps1 -Arch x86 -Release -Package  # 32-битная сборка
```

Скрипт `build.ps1` выполняет все шаги сам:

1. Для x64 скачивает FFmpeg 9.1 LGPL shared (сборка BtbN) в `tools\ffmpeg`
   (`include`, библиотеки импорта MSVC `.lib`, DLL, `LICENSE.txt`).
   Для x86 собирает 32-битный FFmpeg 9.1 LGPL shared из исходников в
   `tools\ffmpeg-x86` скриптом `scripts\build-ffmpeg-x86.ps1` (портативный MSYS2
   + MSVC x86; BtbN не публикует 32-битные сборки).
2. Устанавливает `libclang` в `tools\libclang` через pip (права администратора не
   нужны).
3. Задаёт переменные `FFMPEG_DIR` и `LIBCLANG_PATH` и запускает `cargo build`
   (для x86 — с `--target i686-pc-windows-msvc`).
4. Копирует библиотеки DLL FFmpeg рядом с исполняемым файлом.
5. В режиме release собирает папку `dist\fs_play` для x64 или `dist\fs_play-x86`
   для x86 (exe, DLL, README, справка, скриншоты).

Запуск: `.\scripts\run.ps1 "D:\video.mkv"`.

## Ручная настройка

```powershell
$env:FFMPEG_DIR    = "tools\ffmpeg"
$env:LIBCLANG_PATH = "tools\libclang\clang\native"
cargo build --release
```

Для `ffmpeg-sys-next` нужны заголовочные файлы и библиотеки импорта FFmpeg
(`FFMPEG_DIR`), а также `libclang.dll` (`LIBCLANG_PATH`). Файл
`.cargo/config.toml` уже указывает на структуру `tools/`, которую создаёт
`build.ps1`.

Для 32-битной сборки вручную:

```powershell
.\scripts\build-ffmpeg-x86.ps1
$env:FFMPEG_DIR    = "tools\ffmpeg-x86"
$env:LIBCLANG_PATH = "tools\libclang\clang\native"
cargo build --release --target i686-pc-windows-msvc
```

В репозитории лежит локальная копия `vendor/ffmpeg-sys-next` с исправленной
проверкой размера Vulkan-структуры для 32-битных указателей.

## Установщик

```powershell
iscc installer\fs_play.iss
iscc /DAppX86=1 installer\fs_play.iss
```

Первый вариант ожидает `dist\fs_play` и создаёт `dist\fs_play-Setup-x64.exe`,
второй ожидает `dist\fs_play-x86` и создаёт `dist\fs_play-Setup-x86.exe`.
Установщик создаёт ярлыки, по выбору пользователя добавляет ассоциации файлов и
автозапуск, устанавливает страницу и ярлык справки и корректно удаляет программу.

## Иконки

Мастер-иконка приложения — `assets/icon.svg`. Набор растровых иконок
(многомасштабный `assets/fs_play.ico`, иконки трея и интерфейса в
`assets/icons/`) генерируется скриптом:

```powershell
python scripts\make_icons.py
```

Скрипту нужны Pillow и numpy; превью сохраняются в `tmp\icons-preview\`.
Иконки интерфейса встраиваются в исполняемый файл как RGBA-данные и
загружаются модулем `src/ui_icons.rs`.

## Проверка качества кода

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --release
```

## Непрерывная интеграция

GitHub Actions:

- `.github/workflows/ci.yml` — проверка форматирования, clippy, сборка и тесты
  для x64 и x86 при каждом push и pull request.
- `.github/workflows/release.yml` — portable-архивы и установщики x64/x86 по
  тегу `v*` с загрузкой в GitHub Release.

Сценарий вызывает `scripts/build.ps1` — тот же путь сборки, что и на локальной
машине: скрипт сам скачивает FFmpeg и устанавливает libclang через pip.

## Структура проекта

```text
Cargo.toml, build.rs      crate и ресурсы Windows
src/                      код приложения
src/shaders/              шейдер WGSL YUV→RGB
src/ui/                   тема и стилизованные виджеты egui
assets/                   иконки и мастер-SVG
vendor/ffmpeg-sys-next/   патч ffmpeg-sys-next для 32-битной сборки
installer/                скрипт Inno Setup
scripts/                  сборка, запуск, FFmpeg x86 и генерация иконок
docs/                     документация
tools/ (игнорируется)     FFmpeg SDK (x64/x86), MSYS2 и libclang
target/ (игнорируется)    артефакты Cargo
dist/ (игнорируется)      готовые пакеты
```
