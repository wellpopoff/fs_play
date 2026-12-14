# Security policy

## Supported versions

The latest release (currently 0.2.x) receives security fixes.

## Reporting a vulnerability

Please open a private security advisory on GitHub (Security → Advisories →
“Report a vulnerability”) instead of a public issue. Include:

- affected version and Windows build;
- description and impact;
- reproduction steps;
- any relevant logs (without personal data).

## Security model

- The player reads local media files and writes only its own settings in
  `%APPDATA%\fs_play\settings.json`.
- File associations and autostart are written to **HKCU** only; no elevation is
  requested by the app or the installer.
- A named pipe (`\\.\pipe\fs_play-ipc-2026`) accepts a single file path from a
  second local instance; it is limited to the current user session.
- FFmpeg processes untrusted media; keep the bundled FFmpeg libraries up to date.
  As with any media player, malformed files may trigger bugs in decoders.
- The executable is not code-signed; verify the source of downloaded builds.

## Privacy

No telemetry, analytics or network requests. The only network access happens
during the build (downloading FFmpeg/libclang), not at runtime.
