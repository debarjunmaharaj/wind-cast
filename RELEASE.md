# Wind-cast Release Notes

Latest release page: [github.com/debarjunmaharaj/wind-cast/releases](https://github.com/debarjunmaharaj/wind-cast/releases)  
Repository: [github.com/debarjunmaharaj/wind-cast](https://github.com/debarjunmaharaj/wind-cast) · Brand: [www.netfie.com](https://www.netfie.com)

---

## v0.6.0 — Initial Wind-cast Release

### Highlights
- **Full rebrand to Wind-cast** — all 6 Rust crates (`wind-cast-shapes`, `wind-cast-core`, `wind-cast-motion`, `wind-cast-compose`, `wind-cast-platform`, `wind-cast-shell`), multi-size triangle + title-bar icon (`wind-cast.ico`), manifest, VERSIONINFO, data dir (`%LOCALAPPDATA%\Wind-cast`), and all 16 language catalogs.
- **GitHub auto-updater connected** — checks `debarjunmaharaj/wind-cast` releases for new `wind-cast.exe` assets with SHA-256 verification and automatic 20s rollback handover if startup fails.
- **4 selectable taskbar UI/UX styles** — `Default` (classic floating glass islands), `macOS Dock`, `Minimal Pill`, and `Unified Edge` (*Settings → Bar*).
- **macOS-style hover magnification & lift** — boosted GPU-composited fisheye curve (`1.62×` default / `1.78×` in `macOS Dock`) with vertical lift and live DWM window previews.
- **Modern glass effects** — `Live`, **`Liquid`** (higher saturation + 3-stop specular rim + subtle micro-grain), `Wallpaper`, **`Minimal`** wireframe, and `Solid` presets, plus pointer-tracked radial glow.
- **Startup loading splash screen** — sleek translucent frosted card featuring the triangle + title-bar emblem and animated progress shimmer (toggleable in *Settings → General*).
- **Desktop widget skins** (`skins.toml`) — top-left web links, top-right watermark clock & date, mid-left staggered octagon/hexagon meters (`R.Bin`, `RAM`, `CPU`), bottom-left minimal media player, bottom-right quick folder dock, **drag-to-reposition edit mode** with magnetic snap guides, opacity slider, and *Minimal / Frosted / Wire* presets.
- **Direct Rainmeter widget import** — import `.ini` skins or `.rmskin` packages directly via *Settings → Skins → Rainmeter import* (case-insensitive `#Variable#`, Time/CPU/RAM/RecycleBin/NowPlaying measures, clickable actions).
- **Upgraded Quick Settings & built-in Calculator** — macOS Control Center-style rim-bordered grouped cards, unified sliders card, live recording banner, and built-in `Calculator` popup (`÷ × − + =`, keyboard input, click-to-copy result).

### Screen Recorder Fixes & Upgrades
- **Fixed `ffmpeg` discovery** — auto-detects `ffmpeg.exe` across custom Settings path, `PATH`, WinGet Links, WinGet Packages (`*ffmpeg*`), Chocolatey, and Scoop (fixes launch-from-Startup failures).
- **Fixed bad video quality** — upgraded default from blurry `ultrafast CRF 26` to crisp **`Balanced` (`veryfast CRF 18`, `-movflags +faststart`)**; `Fast` is now `superfast CRF 21`, `High` is `fast CRF 15`.
- **Added DirectShow microphone audio recording** — `Mic` (auto-detects default audio input, `192 kbps AAC` / `128 kbps Opus`) or `Off` (*Settings → General → Recording*).
- **Added live audio waveform** — real-time 5-bar WASAPI microphone wave inside **both** the center Pill (`REC MM:SS`) and the Quick Settings recording banner so you can immediately verify audio is live.
- **Better error diagnostics** — captures `stderr` to `%TEMP%\wind-cast-rec.log` and checks immediate process exit before showing `REC`.

### RAM & CPU Optimizations
- Compact per-widget desktop layers (~0.78 MB total on 1080p vs ~8.3 MB full-screen; ~42× smaller on 4K).
- Dirty-hash repaint skipping on every desktop widget and imported Rainmeter layer.
- Recycle Bin item count cached for 20s (`SHQueryRecycleBinW`).
- Idle stats polling slowed from `2s` → `3s` with automatic idle working-set trimming (`SetProcessWorkingSetSize`).
- `192×192` radial glow texture skipped in `Solid` and `Minimal` glass modes.

### Publishing This Release on GitHub
1. Build release binary:
   ```powershell
   cargo build --release
   ```
2. Upload `target\release\wind-cast.exe` to a new release tagged `v0.6.0` at:  
   `https://github.com/debarjunmaharaj/wind-cast/releases/new`
3. Paste the **v0.6.0** notes above into the release description.

> **Note:** `wind-cast.exe` is currently unsigned, so Windows SmartScreen/Defender may warn on first run. Prefer installing via `wind-cast.exe --install` (with Start Menu shortcut / `Run` registry entry) rather than dropping the raw `.exe` inside `Startup`.
