# Changelog

All notable changes to PlayFrame are documented in this file.

## [1.2.0] - 2026-12-31

### Added
- Cached video preview thumbnails via `GET /api/thumb` using `ffmpeg` (420 px JPEG, max 3 concurrent jobs, stored in system temp dir, falls back to video icon when unavailable).
- Proxied online streaming via `GET /api/ytdlp/stream` so `yt-dlp` handles cookies, referers, and site challenges (fixes blank playback on TikTok and similar sites).
- Full Linux support: XDG data directory lookup (`$XDG_DATA_HOME/playframe`, `~/.local/share/playframe`), safe Trash via `gio trash` / `trash-put`, PNG app icons (`assets/icon-256.png`, `assets/icon-512.png`), `scripts/install-linux.sh`, and `scripts/uninstall-linux.sh`.
- Standalone desktop app-window launch mode (`--app=` with dedicated profile, no tabs or URL bar) in both `scripts/launcher.rs` (Windows) and `scripts/install-linux.sh` (Linux).

### Fixed
- Fixed TikTok / online `yt-dlp` streams showing a black frame and looping retries when direct CDN URLs required headers or cookies.
- Fixed video cards showing no frame preview in the library grid.

## [1.1.0] - 2026-12-31

### Added
- Multi-size Windows application icon (`assets/icon.ico`, 16–256 px) matching `assets/icon.svg`.
- Zero-dependency Windows icon embedding via `build.rs` and `assets/playframe.rc` using `rc.exe`.
- `.ico` favicon fallback links in `static/index.html`.
- Crisp inline SVG file-type icons on every grid card (kind badge + video/audio medallions), list row, and queue item.
- Per-user Windows icon registration scripts (`scripts/register-icons.ps1` and `scripts/unregister-icons.ps1`) for 34 media file extensions.
- Optional Windows launcher source (`scripts/launcher.rs`) that starts the local server without a console window and opens PlayFrame in the browser.

### Fixed
- Fixed tall/portrait videos and photos getting cut off in the viewer stage by locking `.stage` to `100vw × 100vh` (`overflow: hidden`), adding `flex-shrink: 0` to header/controls, and constraining `.stage-body` (`flex: 1 1 0; min-height: 0; min-width: 0;`).

## [1.0.0] - 2026-12-23

### Added
- Initial release of PlayFrame: zero-dependency Rust media player and parallel library scanner.
- Local video, audio (Bars, Wave, Circle visualizers), and photo viewer with zoom/pan.
- HTTP `206` byte-range streaming, optional FFmpeg live transcoding, and lossless A–B clip export.
- Online URL streaming and MP4/MP3 downloading via `yt-dlp`.
- Queue drawer, favorites, instant search, and live feature screenshots.
