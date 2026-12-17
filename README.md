# RustIDM

**Fast Multi-Segment Download Manager & Reels/Video Downloader for Windows**  
**مدير تحميل ملفات متعدد الأجزاء وتحميل الريلز والفيديوهات لنظام ويندوز — مبني بلغة Rust وTauri v2**

---

## Features | المميزات الرئيسية

- **Multi-Segment HTTP/HTTPS Engine (`core-engine`):** Dynamic byte-range segmentation (1–16 parallel connections), pause/resume via `ETag`/`Last-Modified`, speed limiting, and SQLite persistence.
- **Reels, Shorts & Social Video Downloader (`media-reels`):** Powered by `yt-dlp` and `ffmpeg` for probing formats/sizes, downloading 1080p/720p/480p MP4, or extracting MP3/M4A audio.
- **IDM-Style Automatic Categorization:** Saves downloads cleanly inside `%USERPROFILE%\Downloads` by file type:
  - `Video`, `Reels`, `Documents`, `Compressed`, `Music`, `Programs`, `General`
- **Browser Extension + Native Auto-Launcher (`extension/` & `native-host`):**
  - Floating format/quality menu directly over `<video>` players on Chrome, Edge, and Brave.
  - Pops up the **Start Download** confirmation dialog directly over your browser and launches RustIDM automatically via Windows Native Messaging even if closed.
  - Built-in **Browser Setup Wizard** after installation to detect your browser and register the extension without manual scripts.
- **Offline File Conversion (`Filee`):** Convert completed downloads or any local file across 50+ formats offline via [Filee](https://github.com/KnifeLemon/Filee).
- **Modern Bilingual UI:** Clean Light & Dark themes, full **Arabic RTL** & **English LTR** switching, live speed sparkline, clipboard monitor, Windows system tray integration, and optional background auto-start.

---

## Quick Install (Windows x64) | التثبيت السريع

1. Go to [**Releases**](../../releases/latest) and download:
   - `RustIDM_0.1.0_x64-setup.exe` *(NSIS Setup Installer — recommended)*, or
   - `RustIDM_0.1.0_x64_en-US.msi` *(Windows MSI Installer)*
2. Run the installer and open **RustIDM**.
3. Follow the built-in **Browser Setup Wizard** to load the bundled `extension/` folder in Chrome / Edge / Brave (`Developer Mode` → `Load unpacked`) and click **Auto-Detect & Link**.

### Runtime Prerequisites (for Reels & Conversion)
- [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) and [`ffmpeg`](https://ffmpeg.org/) installed on `PATH` for Reels/YouTube video & audio merging.
- *(Optional)* [`Filee`](https://github.com/KnifeLemon/Filee) CLI for offline multi-format file conversion.

---

## Project Architecture | هيكل المشروع

```text
rust-idm/
├── crates/
│   ├── storage/        # SQLite state store & download category classification
│   ├── core-engine/    # Multi-segment async HTTP/HTTPS downloader & rate limiter
│   ├── media-reels/    # yt-dlp + ffmpeg wrapper, format prober & progress parser
│   └── native-host/    # Chrome/Edge Native Messaging host (auto-launches RustIDM)
├── app/
│   ├── src/            # React + TypeScript + Tailwind CSS v4 + Framer Motion UI
│   └── src-tauri/      # Tauri v2 desktop shell, HTTP bridge, Filee & browser wizard
└── extension/          # Manifest V3 Chrome/Edge/Brave extension
```

---

## Build From Source | البناء من المصدر

### Requirements
- **Rust** (stable toolchain + Visual Studio C++ Build Tools on Windows)
- **Node.js** 18+ and `npm`

### Run Tests & Build Installers
```powershell
# 1. Install frontend dependencies & build UI
cd app
npm install
npm run build

# 2. Run all Rust unit + integration tests
cd ..
cargo test --offline

# 3. Build native messaging host binary
cargo build --release -p native-host
mkdir release -Force
Copy-Item target\release\rust-idm-host.exe release\rust-idm-host.exe

# 4. Build Windows NSIS & MSI installers
cd app
npm run tauri build -- --bundles msi,nsis
```

---

## License

Released under the [MIT License](LICENSE).
