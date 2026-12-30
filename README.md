<div align="center">

<img src="assets/icon.svg" width="84" alt="PlayFrame icon" />

# PlayFrame

**A fast, minimal video, music, and picture player built in pure Rust — zero external crates, sub-200 ms library scan, and ~13 MB RAM.**

Plays local files, online video via **yt-dlp**, music with three live visualizers, and pictures with smooth zoom and pan. No clutter, no cloud accounts, no telemetry.

<p>
  <img src="https://img.shields.io/badge/Rust-2021-orange?style=flat-square&logo=rust" alt="Rust 2021" />
  <img src="https://img.shields.io/badge/dependencies-0_crates-10b981?style=flat-square" alt="Zero external crates" />
  <img src="https://img.shields.io/badge/binary-~440_KB-38bdf8?style=flat-square" alt="440 KB binary" />
  <img src="https://img.shields.io/badge/RAM-~13.5_MB-6366f1?style=flat-square" alt="13.5 MB RAM" />
  <img src="https://img.shields.io/badge/scan-153_ms_(4,401_files)-22c55e?style=flat-square" alt="153 ms scan" />
  <img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="MIT License" />
</p>

<img src="assets/preview.png" width="900" alt="PlayFrame dark-mode media library with instant search, sidebar filters, and paginated grid" />

</div>

---

## Highlights

- **Online video (`yt-dlp`).** Paste a YouTube, TikTok, X, or direct URL to **stream right inside PlayFrame** or **download as MP4 / MP3** straight into your Downloads folder.
- **Plays nearly everything.** Local videos, music, and pictures (`MP4`, `MKV`, `AVI`, `WebM`, `MOV`, `MP3`, `FLAC`, `WAV`, `Opus`, `PNG`, `JPG`, `WebP`, `AVIF`, `GIF`, and more) with HTTP `206` byte-range seeking and automatic **FFmpeg** live transcoding fallback.
- **Zero-dependency Rust engine.** Builds with zero crates from crates.io in ~4 seconds to a ~440 KB binary.
- **Sub-200 ms parallel scanner.** Multi-threaded directory walker (`std::thread::scope`) automatically skips heavy build folders (`node_modules`, `target`, `.git`, `venv`).
- **Low RAM even on huge libraries.** No hidden `<video>` preload elements in the grid — CSS `content-visibility: auto`, lazy image decoding, and smooth infinite scroll let you browse every file at ~13.5 MB backend RAM.
- **Frosted-glass controls.** Dark studio interface, floating seek tooltips, skip OSD (`+5 sec | 01:02 / 03:21`), slide-out Up Next queue drawer, and side navigation arrows.
- **Private & offline-first.** Runs strictly on `127.0.0.1` with zero telemetry, zero login, and zero outbound requests.

---

## Video

<p align="center">
  <img src="assets/screenshot-video.png" width="900" alt="PlayFrame video player with frosted-glass Picture and Sound panel, skip OSD, and playback controls" />
</p>

- **Seek-bar hover timestamp tooltip** and skip OSD (`+5 sec | 01:02 / 03:21`)
- **Picture & Sound panel (`E`)**: live brightness, contrast, saturation, and warmth sliders plus horizontal mirroring
- **A–B repeat loop** (`A` / `B`) and **Save Clip** — exports just the marked A–B segment using lossless `ffmpeg -c copy`
- **Frame-by-frame stepping** (`,` / `.`), playback speed (`0.25×`–`3×`), screenshot frame to PNG (`S`), Picture-in-Picture (`P`), fullscreen (`F`), and Fit / Cover toggle
- **Resume playback memory** remembers where you left off on longer videos
- **Live FFmpeg transcode toggle** for non-browser codecs and containers (`.mkv`, `.avi`, `.wmv`, HEVC, AC3)

## Music

<p align="center">
  <img src="assets/screenshot-music.png" width="900" alt="PlayFrame music player with live Circle visualizer and style switcher" />
</p>

- **Three live visualizers** drawn straight from the audio stream: **Bars**, **Wave**, and **Circle**
- Smooth seeking, speed control, loop, shuffle, mute, and queue playback
- Auto-plays through your Up Next queue

## Pictures

<p align="center">
  <img src="assets/screenshot-photo.png" width="900" alt="PlayFrame photo viewer with resolution readout, rotate, mirror, zoom, and side navigation arrows" />
</p>

- **Smooth wheel zoom** (`0.4×`–`6×`), drag-to-pan, and double-click to toggle Fit / zoom
- **Rotate 90° (`R`)**, **Mirror horizontally**, and live **Picture & Sound** sliders
- **Natural resolution readout** in the header (`4096 × 2519 · 667 KB`)
- Side navigation arrows (`‹` / `›`) and keyboard stepping (`[` / `]`) through the library

## Queue & Online Video (`yt-dlp`)

<p align="center">
  <img src="assets/screenshot-queue.png" width="49%" alt="PlayFrame Up Next Queue drawer" />
  <img src="assets/screenshot-ytdlp.png" width="49%" alt="PlayFrame online URL streaming and download modal using yt-dlp" />
</p>

- Instant live search (`/`) across filenames and folder paths
- Sidebar views: **All Media**, **Videos**, **Audio**, **Photos**, **Favorites**, **Large (>50 MB)**, and **Recently Played**
- Hover any card for quick **+Q** (queue) and **♥** (favorite) actions
- Add or remove custom scan folders anytime; dynamic OS home-folder discovery works out of the box
- Reveal in file manager and safe **Recycle Bin** deletion

---

## Benchmarks

Tested on Windows 11 (NVMe SSD, warm OS cache, NTFS hardlinks across 24 folders, isolated port `8799`).

<p align="center">
  <img src="assets/benchmark.png" width="900" alt="PlayFrame v1.1.0 sandbox benchmark from 1,204 to 144,144 files" />
</p>

| Metric | PlayFrame v1.1.0 (Rust std) |
| :--- | :---: |
| **Release binary** | `506.5 KB` (`518,656` B, with `.ico`) |
| **External Rust crates** | `0` |
| **Clean release build** | `4.44 s` |
| **Cold scan (4,401 real files, v1.0.0)** | `153 ms` |

### Scale Stress Test (`1,204` to `144,144` files)

| Files | Vid / Img / Aud | Scan | `/api/library` | Payload | First Card | Private RAM | Working Set |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `1,204` | `513 / 605 / 86` | `1 ms` | `2.9 ms` | `0.46 MB` | `110.4 ms` | `3.68 MB` | `10.84 MB` |
| `9,421` | `4,035 / 4,713 / 673` | `7 ms` | `45.5 ms` | `3.63 MB` | `115.8 ms` | `9.75 MB` | `15.51 MB` |
| `61,796` | `26,481 / 30,901 / 4,414` | `31 ms` | `113.2 ms` | `23.81 MB` | `256.6 ms` | `34.52 MB` | `41.19 MB` |
| **`144,144`** | `61,773 / 72,075 / 10,296` | **`89 ms`** | `288.2 ms` | `55.55 MB` | `878.8 ms` | `92.12 MB` | `82.11 MB` |

---

## Quick Start

### Prerequisites
- [Rust](https://rustup.rs/) (edition 2021)
- *(Optional)* [FFmpeg](https://ffmpeg.org/) on `PATH` for live transcoding and **Save Clip** export

### Build & Run

```bash
git clone https://github.com/RugerDiv/playframe.git
cd playframe
cargo build --release
./target/release/playframe
```

Open **`http://127.0.0.1:8788`** (override with `PLAYFRAME_PORT=9000`).

### Linux Install

```bash
git clone https://github.com/RugerDiv/playframe.git
cd playframe
bash scripts/install-linux.sh
```

Installs `playframe` and `playframe-app` to `~/.local/bin`, static assets to `~/.local/share/playframe`, hicolor icons (`svg`, `256`, `512`), and a **PlayFrame** desktop menu entry (`playframe.desktop`). No `sudo` required.

Optional packages (for video thumbnails, transcoding, clip export, and online URLs):

- **Ubuntu / Debian:** `sudo apt install ffmpeg yt-dlp`
- **Arch Linux:** `sudo pacman -S ffmpeg yt-dlp`
- **Fedora:** `sudo dnf install ffmpeg yt-dlp`

Run `playframe-app` (or launch **PlayFrame** from your app menu) to start the server and open the browser. Uninstall with `bash scripts/uninstall-linux.sh`.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Space` | Play / Pause |
| `←` / `→` | Seek ±5s (shows OSD) |
| `,` / `.` | Frame step backward / forward |
| `[` / `]` | Previous / Next item |
| `A` / `B` | Set A–B loop start / end markers |
| `E` | Toggle Picture & Sound panel |
| `L` | Toggle loop |
| `M` | Toggle mute |
| `↑` / `↓` | Volume ±5% |
| `F` | Fullscreen |
| `P` | Picture-in-Picture |
| `S` | Save current video frame as PNG |
| `R` | Rotate photo 90° |
| `Wheel` | Zoom photo in / out |
| `H` | Toggle Favorite |
| `Q` | Toggle Queue drawer |
| `/` | Focus search |
| `Esc` | Close active player / modal |

---

## Project Structure

```text
playframe/
├── assets/
│   ├── banner.svg       # Header banner
│   └── preview.png      # Live UI screenshot
├── src/
│   ├── main.rs          # Entry point, HTTP bind & config
│   ├── scanner.rs       # Parallel media indexer & OS folder discovery
│   ├── state.rs         # Persistent roots & favorites store
│   ├── http.rs          # HTTP/1.1 router, Range (206), transcode & clip export
│   └── platform.rs      # OS Recycle Bin & reveal-in-Explorer helpers
├── static/
│   ├── index.html       # Studio UI shell & frosted panels
│   ├── styles.css       # Dark theme & frosted-glass styling
│   └── app.js           # Visualizers, A–B loop, clip export, zoom/pan & queue
├── Cargo.toml
├── LICENSE
└── README.md
```

---

## FAQ

**Does PlayFrame work completely offline?**
Yes. Everything runs locally on `127.0.0.1` with zero telemetry, zero cloud accounts, and zero external requests.

**Why does PlayFrame stay around ~13 MB RAM?**
PlayFrame never preloads `<video>` elements inside the library grid, decodes images lazily, paginates 80 items per batch, and serves files via a zero-dependency Rust HTTP `206` server.

**Can it play MKV, AVI, WMV, or HEVC files?**
Yes. PlayFrame automatically falls back to live FFmpeg transcoding when a browser cannot decode a codec natively (requires `ffmpeg` on `PATH`).

**Does it need any Rust crates from crates.io?**
No. `Cargo.toml` has zero external dependencies and compiles strictly with the Rust standard library.

---

## License

Released under the [MIT License](LICENSE) by [RugerDiv](https://github.com/RugerDiv).
