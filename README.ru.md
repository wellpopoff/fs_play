# fs_play

[![CI](https://github.com/wellpopoff/fs_play/actions/workflows/ci.yml/badge.svg)](https://github.com/wellpopoff/fs_play/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/wellpopoff/fs_play)](https://github.com/wellpopoff/fs_play/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6)

**fs_play** — видеоплеер для Windows на Rust с полной поддержкой FFmpeg:
вывод видео на GPU, аппаратное декодирование D3D11VA, синхронизация по звуку,
трей, плейлисты, режимы повтора и интерфейс с упором на полноэкранный просмотр.

English documentation: [README.md](README.md) · [docs/USER_GUIDE.md](docs/USER_GUIDE.md)

![Окно fs_play](docs/images/main-window.png)

## Возможности

- **FFmpeg 9.1 полностью** (LGPL shared): MP4, MKV, AVI, MOV, WebM, WMV, FLV,
  TS/M2TS, OGV и всё, что открывает FFmpeg.
- **Видео**: H.264, HEVC (включая 10-bit), VP9, AV1, MPEG-2 и другие.
- **Звук**: AAC, MP3, AC3, FLAC, Opus, Vorbis, WAV; аудиофайлы без видео
  поддерживаются.
- **D3D11VA** с автоматическим откатом на CPU; плоскости NV12 конвертируются в RGB
  шейдером WGSL на GPU.
- **Аудио-клок — мастер**: видео синхронизируется по звуку.
- **Полноэкранный запуск по умолчанию**: на экране только видео, панель и курсор
  появляются при движении мыши. Монитор для полного экрана выбирается в настройках.
- **Плейлист** (файл/папка/drag&drop), повтор выкл/всё/один (по умолчанию — один
  файл), перемешивание, следующий/предыдущий.
- **Трей**: показать/скрыть, пауза, следующий, повтор, справка, выход;
  закрытие в трей.
- **Одна копия**: второй запуск передаёт файл (или показывает окно) уже
  запущенному плееру и завершается.
- **Интеграция с Windows**: ассоциации «Открыть с помощью», автозапуск, тёмный
  заголовок, запрет сна во время просмотра.
- **Все настройки сохраняются** в `%APPDATA%\fs_play\settings.json`.

## Скриншоты

| Плейлист | Настройки |
|---|---|
| ![](docs/images/playlist.png) | ![](docs/images/settings.png) |

| Справка | Полный экран |
|---|---|
| ![](docs/images/help.png) | ![](docs/images/fullscreen.jpg) |

## Установка

Скачайте в разделе [Releases](https://github.com/wellpopoff/fs_play/releases):

- `fs_play-Setup-x64.exe` — установщик с ассоциациями, опцией автозапуска и
  ярлыком справки. Visual C++ Redistributable не требуется.
- `fs_play-portable-x64.zip` — распакуйте и запустите `fs_play.exe`.

Windows 10/11 x64. Файл не подписан, поэтому SmartScreen может предупредить
(«Подробнее» → «Выполнить в любом случае»).

## Быстрый старт

1. Запустите `fs_play.exe` — по умолчанию плеер открывается в полном экране.
2. Нажмите `Ctrl+O` или перетащите файл/папку в окно.
3. `F1` — встроенная справка, `F2` — настройки.
4. `Esc` — выйти из полного экрана, `F11`/`Alt+Enter` — вернуться.

## Горячие клавиши

| Клавиши | Действие |
|---|---|
| `Пробел` / клик по видео | пуск / пауза |
| `←` / `→` | −5 / +5 секунд |
| `Shift`+`←`/`→` | −30 / +30 секунд |
| `↑` / `↓` | громкость |
| `M` | выключить звук |
| `N`, `PageDown` | следующий файл |
| `P`, `PageUp` | предыдущий файл / в начало |
| `R` | режим повтора |
| `L` | плейлист |
| `F`, `F11`, `Alt+Enter`, двойной клик | полный экран |
| `Esc` | выйти из полного экрана / закрыть справку |
| `Ctrl+O` | открыть файл |
| `F2`, `Ctrl+,` | настройки |
| `F1` | справка |

## Командная строка

```text
fs_play.exe "D:\video.mkv"     открыть файл
fs_play.exe --register         добавить ассоциации «Открыть с помощью»
fs_play.exe --unregister       удалить ассоциации
fs_play.exe --autostart        включить автозапуск
fs_play.exe --no-autostart     выключить автозапуск
```

## Сборка

Требования: Rust (MSVC), Visual Studio Build Tools (C++), Python + pip (libclang),
интернет при первой сборке. Inno Setup 6 нужен только для установщика.

```powershell
# из корня репозитория
.\scripts\build.ps1                 # debug-сборка
.\scripts\build.ps1 -Release        # release + dist\fs_play
.\scripts\build.ps1 -Release -Package  # portable zip
```

Скрипт скачивает FFmpeg 9.1 LGPL shared (BtbN) в `tools\ffmpeg` и ставит libclang
в `tools\libclang`. Ручная настройка и CI описаны в
[docs/BUILDING.ru.md](docs/BUILDING.ru.md).

## Документация

- [Руководство пользователя](docs/USER_GUIDE.ru.md) · [User guide (EN)](docs/USER_GUIDE.md)
- [Сборка](docs/BUILDING.ru.md) · [Building (EN)](docs/BUILDING.md)
- [Архитектура](docs/ARCHITECTURE.ru.md) · [Architecture (EN)](docs/ARCHITECTURE.md)
- [FAQ](docs/FAQ.ru.md) · [FAQ (EN)](docs/FAQ.md)
- [История изменений](CHANGELOG.ru.md) · [Changelog](CHANGELOG.md)
- [Планы](ROADMAP.ru.md) · [Roadmap](ROADMAP.md)
- [Безопасность](SECURITY.ru.md) · [Security](SECURITY.md)
- [Участие в проекте](CONTRIBUTING.ru.md) · [Contributing](CONTRIBUTING.md)
- [Публикация на GitHub](docs/GITHUB_PUBLISH.md)
- Встроенная справка: `F1`; в поставке `HELP.html` / `HELP.txt`.

## Лицензии

Код распространяется по лицензии **MIT** — см. [LICENSE](LICENSE).
FFmpeg используется как внешние динамические библиотеки LGPL 2.1+ — см.
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) и `LICENSE-FFmpeg.txt` в поставке.
