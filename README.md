<p align="center">
  <img src="docs/images/icon.png" width="112" height="112" alt="Wind-cast icon" />
</p>

<h1 align="center">Wind-cast</h1>

<p align="center">
  <strong>A lightweight Windows 11 glass shell with macOS-style dock hover, desktop widget skins, Rainmeter import, and built-in screen recording.</strong><br/>
  Built with pure Rust + WinRT Composition + Direct2D WARP · By <a href="https://www.netfie.com">www.netfie.com</a>
</p>

<p align="center">
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%2011%20x64-0ea5e9?style=flat-square" />
  <img alt="Built with Rust" src="https://img.shields.io/badge/rust-1.90%2B-f97316?style=flat-square" />
  <img alt="License" src="https://img.shields.io/badge/license-GPL--3.0-22c55e?style=flat-square" />
  <img alt="No Telemetry" src="https://img.shields.io/badge/telemetry-none-6366f1?style=flat-square" />
</p>

<p align="center">
  <a href="https://github.com/debarjunmaharaj/wind-cast/releases"><strong>Latest Releases</strong></a> ·
  <a href="https://github.com/debarjunmaharaj/wind-cast"><strong>GitHub</strong></a> ·
  <a href="RELEASE.md"><strong>Release Notes</strong></a>
</p>

---

## Features

- **4 selectable taskbar UI/UX designs** — keep the classic floating glass islands (`Default`), or switch anytime to `macOS Dock`, `Minimal Pill`, or `Unified Edge`.
- **macOS-style hover magnification & lift** — smooth GPU-composited fisheye curve (`1.62×` default, `1.78×` in `macOS Dock`) with vertical lift, neighbor push, and live DWM window previews.
- **Modern glass & visual effects** — `Live`, **`Liquid`** (high saturation + crisp 3-stop specular rim + subtle micro-grain), `Wallpaper`, **`Minimal`** wireframe, and `Solid` presets, plus pointer-tracked radial glow across islands.
- **Startup loading splash** — translucent dark frosted card featuring the Wind-cast triangle + title-bar emblem and animated progress bar (toggleable).
- **Desktop widget skins** (`%LOCALAPPDATA%\Wind-cast\skins.toml`) — pinned above the wallpaper, clipped strictly to widget bounds so desktop icons stay 100% clickable:
  - Top-left minimal web links launcher (`Facebook`, `Twitter`, `DeviantArt`, `YouTube`)
  - Top-right oversized thin digital clock with translucent `AM`/`PM` (or weekday) watermark & date
  - Mid-left staggered octagon/hexagon stat meters (`R.Bin`, `RAM`, `CPU`)
  - Bottom-left minimal media player (uppercase track title, circular prev/play/next buttons, progress bar + timestamps)
  - Bottom-right quick folder dock (`Documents`, `Videos`, `Pictures`, `Music`, `Computer`)
  - **Drag-to-reposition edit mode** with magnetic edge & centerline snap guides
- **Direct Rainmeter widget importer** — load `.ini` skins or `.rmskin` packages directly into Wind-cast (no separate Rainmeter process required).
- **Built-in screen recording & live audio wave** — one-click `Record` tile in Quick Settings + live red `REC MM:SS` indicator and real-time 5-bar WASAPI mic wave in both the Pill and Quick Settings banner. Captures crisp H.264 MP4/MKV/WebM (`Balanced` CRF 18 default, `High` CRF 15, `Fast` CRF 21) + optional 192 kbps AAC microphone audio via auto-discovered `ffmpeg` (PATH, WinGet, Scoop, Chocolatey, or custom path).
- **Upgraded Quick Settings & built-in Calculator** — macOS Control Center-style rim-bordered cards, unified sliders card, and a built-in Calculator (`÷ × − + =`, keyboard input, click-to-copy result).
- **GitHub auto-updates** — checks [debarjunmaharaj/wind-cast/releases](https://github.com/debarjunmaharaj/wind-cast/releases) with SHA-256 verification and automatic 20s rollback handover. See [RELEASE.md](RELEASE.md) for the latest notes.
- **Zero-risk taskbar guard** — saves Explorer's taskbar state before hiding it; a detached guard process automatically restores the taskbar if Wind-cast quits, crashes, or is force-killed.
- **Low RAM & CPU footprint** — compact per-widget desktop layers (only ~0.78 MB total on 1080p vs ~8.3 MB full-screen), dirty-hash repaint skipping, 20s cached Recycle Bin queries, 3s idle stats cadence, and automatic working-set trimming.

---

## Previews

| Minimal Desktop Skins | Frosted Preset |
| :---: | :---: |
| ![Minimal desktop widget skins](docs/images/skins-minimal.png) | ![Frosted desktop widget skins](docs/images/skins-frosted.png) |

| Drag-to-Reposition Edit Mode | Taskbar Styles |
| :---: | :---: |
| ![Edit mode with snap guides](docs/images/skins-edit.png) | ![Settings - Bar](docs/images/settings-bar.png) |

| Quick Settings & Record Tile | Skins & Rainmeter Import |
| :---: | :---: |
| ![Quick settings with Record](docs/images/quick-settings.png) | ![Settings - Skins](docs/images/settings-skins.png) |

---

## Step-by-Step Tutorial

### Step 1 — Build (or download) `wind-cast.exe`

Requirements:
- **Windows 11 (x64)**
- **Rust 1.90+** (`https://rustup.rs`)
- **Visual Studio C++ Build Tools** (Desktop development with C++)
- Optional (for screen recording): **`ffmpeg`** — install with:
  ```powershell
  winget install Gyan.FFmpeg
  ```

Build the release binary from the repo root:
```powershell
cargo build --release
```
Your single standalone executable is produced at:
```text
target\release\wind-cast.exe
```

### Step 2 — Try Safely Alongside the Windows Taskbar

Always test with `--try` first. This leaves the Windows taskbar untouched and does not hijack global keys:
```powershell
.\target\release\wind-cast.exe --try
```

### Step 3 — Run as Your Desktop Shell (Optional Install)

When you're ready to replace the taskbar:
```powershell
.\target\release\wind-cast.exe
```
To install permanently into `%LOCALAPPDATA%\Programs\wind-cast` with a Start Menu shortcut and *Installed apps* entry:
```powershell
.\target\release\wind-cast.exe --install
```

> **Safety net:** If anything ever looks stuck, run `wind-cast.exe --restore` to bring back the Windows taskbar immediately, or `wind-cast.exe --quit` to exit cleanly.

### Step 4 — Switch Taskbar UI/UX Style & Hover Effect

1. Click the clock/status island (or press `Win+A`) → **Settings** (gear icon) → **Bar**.
2. Under **Design → Taskbar style**, pick one of:
   - **Default** — classic floating glass islands
   - **macOS Dock** — curved tighter dock with stronger `1.78×` hover magnification and vertical lift
   - **Minimal Pill** — ultra-compact centered Pill + Apps + Status
   - **Unified Edge** — full-width sleek Windows 11-style edge bar
3. Toggle **Magnify icons** on/off under **Apps** as desired.

### Step 5 — Choose Glass Material & Loading Screen

1. Go to **Settings → Appearance → Background**:
   - **Live** — standard translucent blur over windows
   - **Liquid** — boosted saturation, crisp 3-stop specular rim, and subtle micro-grain
   - **Wallpaper** — static blurred wallpaper backdrop (lightest GPU cost)
   - **Minimal** — ultra-clean hairline wireframe glass
   - **Solid** — opaque fallback (zero blur, zero glow texture allocation)
2. Toggle the startup splash card anytime under **Settings → General → Show loading screen**.

### Step 6 — Customize Desktop Widget Skins

1. Open **Settings → Skins**.
2. Toggle **Show desktop widgets** on or off.
3. Pick a **Style**: `Minimal`, `Frosted`, or `Wire`.
4. Adjust **Opacity**, toggle **Text shadow**, and switch **Meter shape** between `Octagon` and `Hexagon`.
5. Toggle individual widgets (`Web links`, `Watermark clock`, `System meters`, `Minimal media player`, `Folder dock`).

#### Move Widgets with Drag-to-Reposition Edit Mode
1. Enable **Edit layout (drag widgets)** in **Settings → Skins**.
2. Drag any widget directly on your desktop — cyan/accent magnetic guides snap edges and centers automatically.
3. Disable **Edit layout** in **Settings → Skins** (your positions are saved immediately to `skins.toml`).

#### Customize Web & Folder Links
1. Click **Edit file** next to **Custom links (`skins.toml`)** in **Settings → Skins**.
2. Edit the `[[web_links]]` or `[[folder_links]]` entries:
   ```toml
   [[web_links]]
   label = "GitHub"
   target = "https://github.com"

   [[folder_links]]
   label = "Downloads"
   target = "shell:Downloads"
   ```
3. Save the file, then click **Reload** in **Settings → Skins**.

### Step 7 — Import Rainmeter Widgets Directly (`.ini` / `.rmskin`)

1. Open **Settings → Skins → Rainmeter import**.
2. Click **Import** and choose any Rainmeter `.ini` skin file or `.rmskin` package.
3. `.rmskin` archives are extracted automatically to `%LOCALAPPDATA%\Wind-cast\rainmeter\<name>` using Windows' built-in `tar.exe`.
4. Supported Rainmeter features:
   - `[Variables]` (case-insensitive `#Var#` expansion)
   - Measures: `Time`, `CPU`, `PhysicalMemory`, `RecycleManager`, `NowPlaying` (`Title` / `Artist`)
   - `[MeterString]` text, position (`X`, `Y`), `FontSize`, `FontColor` (`R,G,B[,A]` or `#RRGGBB`), and clickable `LeftMouseUpAction` URLs/paths.
5. Toggle or remove imported skins directly under **Settings → Skins → Rainmeter import**.

### Step 8 — Record Your Screen (with Live Audio Wave)

1. Configure recording defaults in **Settings → General → Recording** (save folder, `15 / 30 / 60 fps`, `MP4 / MKV / WebM`, quality `Fast` CRF 21 / `Balanced` CRF 18 / `High` CRF 15, `Audio: Mic / Off`, mouse cursor, custom `ffmpeg` path).
2. Open **Quick Settings** (`Win+A` or click the status island) and click **Record**.
3. Both the center **Pill** (`REC MM:SS`) and the **Quick Settings** recording banner show a live **5-bar microphone wave** when audio is enabled — bouncing green bars confirm your mic is working.
4. Click the **Pill** (or **Stop** in Quick Settings) to finalize cleanly — the file opens automatically in `%USERPROFILE%\Videos\wind-cast`.

> `ffmpeg` is auto-detected from `PATH`, WinGet, Scoop, Chocolatey, or your custom path. If missing, run `winget install Gyan.FFmpeg`.

---

## Keyboard Shortcuts

| Keys | Action |
| :--- | :--- |
| `Win` or `Ctrl+Esc` | Start menu & search |
| `Win+1` … `9` | Focus / launch pinned app (`+Shift` for new window) |
| `Win+A` | Quick settings (incl. Screen Record) |
| `Win+N` | Notifications & Home panel |
| `Win+V` | Clipboard history & screenshot stash |
| `Win+Ctrl+V` | Per-app volume mixer |
| `Win+B` | Focus notification-area icons |
| `Alt+Tab` | Live window switcher |

---

## CLI Reference

| Command | Description |
| :--- | :--- |
| `wind-cast.exe` | Start Wind-cast (or open Settings if already running) |
| `wind-cast.exe --try` | Run beside Windows taskbar (no hiding, no global key hooks) |
| `wind-cast.exe --quit` | Stop running instance and restore taskbar |
| `wind-cast.exe --restore` | Force-restore the Windows taskbar |
| `wind-cast.exe --install` | Install to `%LOCALAPPDATA%\Programs\wind-cast` with shortcut |
| `wind-cast.exe --uninstall` | Uninstall Wind-cast cleanly |
| `wind-cast.exe --version` | Print `Wind-cast <version>` |
| `wind-cast.exe --render <view> <out.png>` | Render offline preview (`skins`, `skins-frosted`, `skins-accent`, `skins-edit`, `quick`, `settings-bar`, `settings-skins`, etc.) |

Environment variables:
- `WINDCAST_HOME` — override data directory (default `%LOCALAPPDATA%\Wind-cast`)
- `WINDCAST_SCREEN` — comma-separated monitor indices to show the bar on (e.g. `0,1`)
- `WINDCAST_TEST=1` — headless/automated check mode (never steals focus or clipboard)

---

## Workspace Crates

```text
crates/
├── shapes/     Colors, wallpaper palette extraction, rectangles   (MIT OR Apache-2.0)
├── motion/     Interruptible damped harmonic springs              (MIT OR Apache-2.0)
├── compose/    Glass, micro-grain, radial glow, Lens, Direct2D    (MIT OR Apache-2.0)
├── core/       Config, skins, Rainmeter INI parser, i18n, tests   (GPL-3.0)
├── platform/   Win32/WinRT taskbar, tray, audio, ffmpeg recorder  (GPL-3.0)
└── shell/      Main binary (wind-cast.exe), desktop layer, UI     (GPL-3.0)
```

---

## Troubleshooting

- **Taskbar disappeared after a force-kill:** Run `wind-cast.exe --restore`. Normally the detached guard process restores it automatically within seconds.
- **Screen recording says `ffmpeg not found`:** Run `winget install Gyan.FFmpeg`, reopen your terminal/shell, and try again.
- **Desktop widget click-through:** Empty areas outside widgets are clipped out with `SetWindowRgn`, so desktop icons remain clickable. If you turned on **Edit layout**, turn it back off in **Settings → Skins** once done moving widgets.
- **Build check / unit tests:**
  ```powershell
  cargo test -p wind-cast-core --lib
  ```

---

## Licence & Attribution

Free software under **GNU GPL v3.0** ([LICENSE](LICENSE)). `wind-cast-shapes`, `wind-cast-motion`, and `wind-cast-compose` are dual-licensed MIT OR Apache-2.0.  
**Wind-cast** by [www.netfie.com](https://www.netfie.com) — independent project, not affiliated with Microsoft.
