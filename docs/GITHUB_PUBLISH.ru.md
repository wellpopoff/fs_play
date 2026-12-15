# Публикация fs_play на GitHub

Репозиторий уже опубликован:

- GitHub: <https://github.com/wellpopoff/fs_play>
- Релизы: <https://github.com/wellpopoff/fs_play/releases>
- Лицензия: MIT

Метаданные репозитория (`Cargo.toml`, значки и ссылки в README) указывают на
`wellpopoff/fs_play`. Если вы публикуете форк под другой учётной записью,
замените `wellpopoff` на имя владельца в `Cargo.toml`, `README.md` и
`README.ru.md`.

## Отправка изменений

```powershell
git add -A
git commit -m "docs: описание изменения"
git push origin main
```

Непрерывная интеграция запускается автоматически при push и pull request:
проверка форматирования, clippy, release-сборка, тесты и portable-артефакт.

## Выпуск новой версии

1. Обновите версию в `Cargo.toml` и `installer/fs_play.iss`.
2. Добавьте записи в `CHANGELOG.ru.md` и `CHANGELOG.md`.
3. Закоммитьте изменения, создайте тег и отправьте его:

```powershell
git commit -am "release: 0.2.1"
git tag v0.2.1
git push origin main --tags
```

Workflow `Release` (`.github/workflows/release.yml`) собирает portable-архив и
установщик Inno Setup и прикрепляет оба файла к GitHub Release для этого тега.
Секреты репозитория не требуются: `GITHUB_TOKEN` предоставляется GitHub Actions
автоматически.

## Создание нового репозитория с нуля

Если проект переносится в другой репозиторий или организацию:

```powershell
gh repo create <owner>/fs_play --public --source . --remote origin --push
git push origin v0.3.0
```

Без GitHub CLI создайте пустой репозиторий в веб-интерфейсе GitHub, а затем
выполните:

```powershell
git remote add origin https://github.com/<owner>/fs_play.git
git push -u origin main
git push origin v0.3.0
```

## Что не публикуется

- `SESSION.md`, `session.json` — служебные файлы сессии;
- `target/`, `tools/` — результаты сборки Cargo, FFmpeg SDK и libclang;
- `dist/` — готовые пакеты (их собирает CI);
- `tmp/`, `data/`, локальные настройки и журналы.

Библиотеки FFmpeg не хранятся в Git. Workflow релиза скачивает FFmpeg 9.1 LGPL
(сборка BtbN) и упаковывает его вместе с `LICENSE-FFmpeg.txt`.
