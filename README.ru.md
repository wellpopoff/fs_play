# fs_play

[![CI](https://github.com/wellpopoff/fs_play/actions/workflows/ci.yml/badge.svg)](https://github.com/wellpopoff/fs_play/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/wellpopoff/fs_play)](https://github.com/wellpopoff/fs_play/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D6)

**fs_play** — видеоплеер для Windows, написанный на Rust с полной поддержкой
FFmpeg: вывод видео на GPU, аппаратное декодирование D3D11VA, синхронизация по
звуку, работа в трее, плейлисты, режимы повтора и интерфейс, рассчитанный на
полноэкранный просмотр.

English documentation: [README.md](README.md) · [docs/USER_GUIDE.md](docs/USER_GUIDE.md)

![Окно fs_play](docs/images/main-window.png)

## Возможности

- **Полная поддержка FFmpeg 9.1** (LGPL shared): MP4, MKV, AVI, MOV, WebM, WMV,
  FLV, TS/M2TS, OGV и всё остальное, что открывает FFmpeg.
- **Видео**: H.264, HEVC (включая 10-бит), VP9, AV1, MPEG-2 и другие кодеки.
- **Звук**: AAC, MP3, AC3, FLAC, Opus, Vorbis, WAV. Аудиофайлы без видеодорожки
  тоже поддерживаются.
- **D3D11VA** с автоматическим переходом на CPU; плоскости NV12 преобразуются в
  RGB с помощью шейдера WGSL на GPU.
- **Синхронизация по звуку**: опорные часы — аудиопоток, видео подстраивается под
  него.
- **Запуск в полноэкранном режиме по умолчанию**: при запуске отображается
  только видео; панель управления и курсор появляются при движении мыши. Монитор
  для полноэкранного режима выбирается в настройках.
- **Режим киоска**: полноэкранное видео без элементов управления, мышь, касания
  и перетаскивание файлов отключены, горячие углы Windows заблокированы; выход —
  только `Esc`.
- **Плейлист** (файл, папка, перетаскивание), повтор: выкл. / всё / один файл
  (по умолчанию — один файл), перемешивание, переход к следующему и предыдущему
  файлу.
- **Трей**: показать или скрыть окно, пауза, следующий файл, повтор, справка,
  выход; закрытие окна в трей.
- **Одна копия**: при повторном запуске файл передаётся уже работающему плееру
  (или показывается его окно), а новый процесс завершается.
- **Интеграция с Windows**: ассоциации «Открыть с помощью», автозапуск, тёмный
  заголовок окна, запрет сна во время просмотра.
- **Все настройки сохраняются** в `%APPDATA%\fs_play\settings.json`.

## Скриншоты

| Плейлист | Настройки |
|---|---|
| ![](docs/images/playlist.png) | ![](docs/images/settings.png) |

![Справка](docs/images/help.png)

## Установка

Скачайте нужный файл в разделе [Releases](https://github.com/wellpopoff/fs_play/releases):

- `fs_play-Setup-x64.exe` / `fs_play-portable-x64.zip` — 64-битная версия
  (рекомендуется для Windows 10/11 x64).
- `fs_play-Setup-x86.exe` / `fs_play-portable-x86.zip` — 32-битная версия для
  Windows x86 и 32-битных приложений.

Установщик добавляет ассоциации файлов, автозапуск и ярлык справки. Visual C++
Redistributable не требуется. Требуется Windows 10 или 11 (x64 или x86). Файл не
подписан, поэтому SmartScreen может показать предупреждение: выберите
«Подробнее» → «Выполнить в любом случае».

## Быстрый старт

1. Запустите `fs_play.exe` — по умолчанию плеер открывается в полноэкранном
   режиме.
2. Нажмите `Ctrl+O` или перетащите файл либо папку в окно.
3. `F1` — встроенная справка, `F2` — настройки.
4. `Esc` — выйти из полноэкранного режима, `F11` или `Alt+Enter` — вернуться в
   него.

## Горячие клавиши

| Клавиши | Действие |
|---|---|
| `Пробел` / щелчок по видео | пуск / пауза |
| `←` / `→` | −5 / +5 секунд |
| `Shift` + `←` / `→` | −30 / +30 секунд |
| `↑` / `↓` | громкость |
| `M` | выключить / включить звук |
| `N`, `PageDown` | следующий файл |
| `P`, `PageUp` | предыдущий файл / в начало |
| `R` | режим повтора |
| `L` | плейлист |
| `F`, `F11`, `Alt+Enter`, двойной щелчок | полноэкранный режим |
| `Esc` | выйти из полноэкранного режима / закрыть справку |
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
fs_play.exe --kiosk            запустить в режиме киоска
```

## Сборка

Требования: Rust (MSVC), Visual Studio Build Tools (C++), Python и pip (для
libclang), доступ в интернет при первой сборке. Inno Setup 6 нужен только для
создания установщика.

```powershell
# из корня репозитория
.\scripts\build.ps1                    # отладочная сборка
.\scripts\build.ps1 -Release           # release-сборка + dist\fs_play
.\scripts\build.ps1 -Release -Package  # release-сборка + portable-архив
.\scripts\build.ps1 -Arch x86 -Release -Package  # 32-битная сборка
```

Скрипт скачивает FFmpeg 9.1 LGPL shared (сборка BtbN) в `tools\ffmpeg` для x64,
а для x86 собирает 32-битный FFmpeg 9.1 из исходников в `tools\ffmpeg-x86`
(нужны MSVC x86 и портативный MSYS2 — скрипт `scripts\build-ffmpeg-x86.ps1`).
libclang устанавливается в `tools\libclang`. Ручная настройка и описание CI
приведены в [docs/BUILDING.ru.md](docs/BUILDING.ru.md).

## Документация

- [Руководство пользователя](docs/USER_GUIDE.ru.md) · [User guide (EN)](docs/USER_GUIDE.md)
- [Сборка](docs/BUILDING.ru.md) · [Building (EN)](docs/BUILDING.md)
- [Архитектура](docs/ARCHITECTURE.ru.md) · [Architecture (EN)](docs/ARCHITECTURE.md)
- [Вопросы и ответы](docs/FAQ.ru.md) · [FAQ (EN)](docs/FAQ.md)
- [История изменений](CHANGELOG.ru.md) · [Changelog](CHANGELOG.md)
- [Планы развития](ROADMAP.ru.md) · [Roadmap](ROADMAP.md)
- [Безопасность](SECURITY.ru.md) · [Security](SECURITY.md)
- [Участие в проекте](CONTRIBUTING.ru.md) · [Contributing](CONTRIBUTING.md)
- [Публикация на GitHub](docs/GITHUB_PUBLISH.ru.md) · [Publishing (EN)](docs/GITHUB_PUBLISH.md)
- Встроенная справка: `F1`; в поставке — `HELP.html` и `HELP.txt`.

## Разработка с использованием ИИ

**Код, документация и скрипты сборки частично написаны с помощью
искусственного интеллекта** — ассистента OpenCode и больших языковых моделей —
под управлением, проверкой и редактурой автора проекта. ИИ-инструменты
использовались для черновиков кода, текстов, инструкций по сборке, разбора
ошибок и подготовки релизных материалов. Ответственность за итоговый код,
архитектурные решения, лицензирование и распространение несёт автор проекта;
ИИ не указан и не рассматривается как автор или правообладатель.

## Лицензии

Исходный код распространяется по лицензии **MIT** — см. [LICENSE](LICENSE).
FFmpeg подключается динамически как внешние библиотеки под лицензией LGPL 2.1+ —
см. [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) и `LICENSE-FFmpeg.txt` в
поставке.
