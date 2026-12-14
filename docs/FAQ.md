# FAQ / Troubleshooting

## SmartScreen blocks the executable

The binary is not code-signed. Click **More info → Run anyway**. If you build the
project yourself, the same warning applies to your unsigned build.

## Double-clicking a video does not open fs_play

On Windows 11 the default handler can only be chosen by the user. Use
**Open with → Choose another app → fs_play** or run
`fs_play.exe --register` and pick the player in “Open with”. Windows may still ask
for confirmation.

## 4K video stutters

Check that the status bar shows `D3D11VA`. Update the GPU driver. If the GPU does
not support the codec/profile, the player falls back to CPU decoding; you can also
disable hardware decoding in settings to test.

## No sound

Check the Windows output device and volume. The status bar shows the audio codec.
The player uses the default output device; changing the device may require a
restart.

## A second launch does not open a new window

By design: only one copy runs. The second process forwards its file (or shows the
existing window) and exits. This also works when the window is hidden in the tray.

## The window starts in fullscreen and I want a window

Press `Esc` or `F11`, open settings (`F2`) and disable
“Start in fullscreen mode”. The choice is saved.

## Fullscreen opens on the wrong monitor

Open settings and choose the monitor under “Monitor for fullscreen”. With
“System (default)” the player uses the monitor where the window currently is.

## How do I reset settings?

Delete `%APPDATA%\fs_play\settings.json` (or use Settings → the path is shown at
the bottom). The next start uses defaults: fullscreen on, repeat one file.

## Where are the logs?

Logs go to standard error. In release builds the console is hidden; run the exe
from a terminal (`fs_play.exe`) to see them.

## Audio-only files

MP3/FLAC/WAV/OGG are supported and shown on the “AUDIO” screen with seek, pause
and repeat.

## Is FFmpeg included?

The release package ships FFmpeg LGPL shared DLLs next to `fs_play.exe`. The
source repository does not contain the binaries; the build script downloads them.
