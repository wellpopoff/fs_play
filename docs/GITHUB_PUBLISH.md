# Publishing fs_play to GitHub

The repository is prepared locally: `git` is initialized, the first commit and the
`v0.2.0` tag are created, `.gitignore` excludes build caches, FFmpeg binaries and
session files.

## 1. Create the repository

Create an empty repository on GitHub (no README, no .gitignore), for example
`fs_play`. Then connect it:

```powershell
git remote add origin https://github.com/wellpopoff/fs_play.git
git push -u origin main
git push origin v0.2.0
```

If you use SSH:

```powershell
git remote add origin git@github.com:wellpopoff/fs_play.git
```

## 2. Update placeholders

Replace `wellpopoff` in:

- `Cargo.toml` (`repository`, `homepage`, `documentation`);
- `README.md` / `README.ru.md` badges and links.

```powershell
git add Cargo.toml README.md README.ru.md
git commit -m "docs: set repository owner"
```

## 3. GitHub Actions

The workflows `.github/workflows/ci.yml` and `release.yml` start automatically.
No repository secrets are required:

- CI runs on push/pull request: format, clippy, build, tests.
- Release runs on a `v*` tag: builds the portable zip and the Inno Setup
  installer and attaches them to the GitHub Release.

To publish a new version:

```powershell
# bump version in Cargo.toml and installer/fs_play.iss, update CHANGELOG
git commit -am "release: 0.2.1"
git tag v0.2.1
git push origin main --tags
```

## 4. Optional: GitHub CLI

If you install `gh` (`winget install GitHub.cli`) and authenticate:

```powershell
gh repo create wellpopoff/fs_play --public --source . --remote origin --push
```

## What is not published

- `SESSION.md`, `session.json` (session metadata);
- `target/`, `tools/` (Cargo output, FFmpeg SDK, libclang);
- `dist/` (release artifacts; CI builds them);
- `tmp/`, `data/`, local settings and logs.
