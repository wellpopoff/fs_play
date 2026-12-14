# Roadmap

## Next (0.3)

- Subtitles: embedded text tracks and external SRT/VTT; basic ASS rendering.
- Frame screenshots (PNG next to the video).
- Playback speed 0.5–2× with pitch correction.
- Media keys and Windows SMTC integration.
- Remember/resume playback position per file.

## Later

- HDR tone mapping (PQ/HLG → SDR) and correct BT.2020 output.
- Zero-copy D3D11VA → wgpu shared texture path.
- Playlist editing, recent files, “open containing folder”.
- Per-monitor DPI polish and multiple player windows (optional).
- Localization of the UI (English).

## Known limitations

- The executable is not code-signed.
- Windows 11 does not allow silently setting the default handler.
- Single instance is per user session.
- FFmpeg is LGPL shared; GPL-only codecs are not included.

Ideas and bug reports are welcome via GitHub Issues.
