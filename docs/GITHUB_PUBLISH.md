# Publishing fs_play to GitHub

The repository is already published:

- GitHub: <https://github.com/wellpopoff/fs_play>
- Releases: <https://github.com/wellpopoff/fs_play/releases>
- License: MIT

Repository metadata (`Cargo.toml`, README badges and links) points to
`wellpopoff/fs_play`. If you fork the project under another account, replace
`wellpopoff` with your GitHub owner in `Cargo.toml`, `README.md` and
`README.ru.md`.

## Pushing changes

```powershell
git add -A
git commit -m "docs: describe the change"
git push origin main
```

CI runs automatically on pushes and pull requests: format check, clippy, release
build, tests and a portable artifact.

## Publishing a new release

1. Update the version in `Cargo.toml` and `installer/fs_play.iss`.
2. Add notes to `CHANGELOG.md` and `CHANGELOG.ru.md`.
3. Commit, tag and push:

```powershell
git commit -am "release: 0.2.1"
git tag v0.2.1
git push origin main --tags
```

The `Release` workflow (`.github/workflows/release.yml`) builds the portable zip
and the Inno Setup installer and attaches both to the GitHub Release for the tag.
No repository secrets are required (`GITHUB_TOKEN` is provided by Actions).

## Creating a new repository from scratch

If you move the project to a new GitHub repository or organization:

```powershell
gh repo create <owner>/fs_play --public --source . --remote origin --push
git push origin v0.2.0
```

Without GitHub CLI: create an empty repository in the GitHub web interface, then

```powershell
git remote add origin https://github.com/<owner>/fs_play.git
git push -u origin main
git push origin v0.2.0
```

## What is not published

- `SESSION.md`, `session.json` (session metadata);
- `target/`, `tools/` (Cargo output, FFmpeg SDK, libclang);
- `dist/` (release artifacts; CI builds them);
- `tmp/`, `data/`, local settings and logs.

FFmpeg shared libraries are not committed to git. The release workflow downloads
FFmpeg 9.1 LGPL (BtbN) and packages it together with `LICENSE-FFmpeg.txt`.
