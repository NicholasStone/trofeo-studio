[简体中文](README.md) | [English](README.en.md) | [Bahasa Indonesia](README.id.md)

> **Note:** `README.id.md` is the preserved upstream driver documentation and does not yet cover the new Trofeo Studio features.

# Trofeo Studio

**This project was 100% written by AI and has not undergone human code review.**

**Version:** `0.18.6` | **License:** `GPL-3.0-or-later`

0.18.3 adds swaying, flute and violin animations, bringing the bundled pet to 25 actions and 2,866 frames. Default-enabled `follow_music` uses `media_state → media.state` to select five weighted idle actions during music playback, with complete clips and no consecutive repeats. Existing projects require an explicit draft upgrade, enabling the media input binding in the UI, and user application.

0.18.4 introduces Apple Watch inspired concentric subscription rings for mini/normal/large/4×4: the outer ring shows the longest window and the inner ring the shortest. Nano, balances and the six optional fields retain their 0.18.1 behavior. See the [layout contract](docs/subscription-usage-v1.md#0184-圆环布局合同).

0.18.5 fills tall narrow weather cards from top to bottom using the remaining height, adding detail rows for feels-like temperature, humidity, wind speed, a 3–5 day forecast, sunrise and sunset. Rows that do not fit are omitted entirely so the canvas never overflows; the footer keeps the source or update-delay status. When data is not ready, only the temperature and description remain; sunrise/sunset wrap onto two lines automatically when the width is insufficient.

0.18.6 adds an optional user-entered next recharge date to subscription balances, displayed as an exact date or as a countdown (empty by default; shown on balance cards from normal upward and in the large footer). The 17 built-in widgets with preset designs use fixed-tier footprints on the logical grid, with density steps of 48×12 (small), 40×10 (medium) and 32×8 (large); existing instance sizes are not migrated. The pixel-grid entry is retired, but read compatibility for old projects is retained, and images and custom Lua widgets without declared footprints keep free scaling.

v0.17.1 adds CodexBar-only Kimi, OpenCode Go and DeepSeek. DeepSeek displays a strictly parsed CNY balance instead of a percentage.

v0.17 adds the official CodexBar CLI source (which may refresh data and owns its credentials/cache) and pet image fitting with default `contain` and optional `cover`. The unified 22-action / 845-frame subject viewport remains; cover deliberately crops edges.

v0.16 adds an optional **Subscription Usage** Lua widget, manually added from the library. It shows plans, duration-based quota windows, remaining/used percentages, resets, update time and stale status. Native Codex uses the official CLI app-server; optional OpenUsage reads its v2 cache without refreshing or signing in. Collection requires an enabled widget in the currently applied playing scene. No automatic instances, save or apply; no native Claude/Kimi quota adapters. See the [contract](docs/subscription-usage-v1.md).

v0.14 adds local typed data ingress with per-app credentials, HTTP/CLI including offline delivery, TTL status, four generic display components and a management/debug panel. Pushes update runtime data without editing projects or controlling scenes/display/USB. See the [API guide](docs/external-api-v1.md).

v0.13 adds multiple scenes with shared project scripts/assets, separate draft preview and applied playback, manual hold, and typed time/media/Agent switching rules. Saving and applying remain project-wide; applying starts the default scene. Legacy projects remain a single scene with no automatic rules. New multi-scene archives require v0.13. See the [Studio guide](STUDIO_README.md#v013-多场景与自动切换).


---

0.18.0 samples all 22 bundled pet clips at 12fps (2,506 frames), with a default of 12 and the same clip durations and five-second holds. Existing project scripts/assets and saved FPS values are preserved.

## Overview

**Trofeo Studio** is a cross-platform Rust driver and visual layout editor for the **Thermalright Trofeo Vision 9.16 LCD** secondary display.

- **Hardware & Protocol**: Communicates over USB `0416:5408` using the **LY protocol** at `1920×462` resolution.
- **Pipeline**: Image rendering → JPEG encoding → USB transfer.
- **Important Distinction**: The display receives rendered image frames over a custom USB protocol; it is **not a system-recognized HDMI monitor**.

## Screenshots (Simulated Data)

The screenshots below were captured using `--demo` simulated data to illustrate the editor UI and rendered display frame:

| Trofeo Studio Editor (Demo Data) | Simulated LCD Output |
| --- | --- |
| ![Trofeo Studio Editor Demo Screenshot](docs/screenshots/studio-demo.png) | ![Simulated LCD Output](docs/screenshots/lcd-demo.png) |

## Features

### Visual Editor & Widget System

- **Editing Canvas**: Vue / Konva visual canvas supporting a **draft / save / apply** workflow.
- **Lua Widgets & Data Binding**: Supports Lua-based widgets and dynamic data binding.
- **Built-in Widgets**: CPU, Memory, Clock, Dial/Gauge, Monthly Calendar, Weather, Music, Lyrics, Agent Status, Audio Spectrum, Subscription Usage, and Custom Text/Image.
- **Subscription Usage**: Manually added from the widget library. For normal, large and 4×4, quota periods and local absolute reset times are shown per window on the right by default, ordered shortest to longest (unknown periods/times are shown as such; the rings on the left are unchanged); mini keeps a compact readout and nano stays text-only. Balances can optionally carry a user-entered "next recharge date" (exact date or countdown). Read-only display: no upstream sign-in or credential hosting (Codex/OpenUsage are read-only; CodexBar manages refresh through its official CLI).

### Layout, Themes & Display Controls

- **Layout & Adaptation**: Aspect-ratio adaptation, multi-line lyrics, 4-way rotation, and logical grid layout (the pixel-grid entry is retired, with read compatibility for old projects retained). Built-in widgets with preset designs use fixed-tier footprints on the logical grid; density steps are 48×12 (small), 40×10 (medium) and 32×8 (large), with anchored pixels rounded up when density changes. Images and custom Lua widgets without declared footprints keep free scaling; existing instance sizes are not migrated.
- **Rendering Acceleration**: On macOS, hardware JPEG and GPU-accelerated frosted glass are available behind a local toggle; hardware failures fall back to software automatically, and the UI reports the reason.
- **Themes & Visual Effects**: macOS-style rounded corners and minimalist tiles, an offline terminal color palette, an independent light/dark UI theme for Studio, and macOS full-resolution GPU-accelerated frosted glass with software cache fallback.
- **Screen & Rendering Controls**: Manual/scheduled screen blanking, software brightness, and frame rate settings.
  - **Note**: Software blanking renders a black frame, while the **LCD backlight remains on**.
- **Rendering Pipeline Status**: Primary rendering still uses `tiny-skia` / `fontdue`; macOS can optionally use VideoToolbox hardware JPEG encoding (with automatic CPU fallback), and frosted glass offers both GPU-accelerated and software-cache paths. A full GPU renderer migration has not been implemented; transparent pets and third-party data push became production features in v0.15 and v0.14 respectively.

## Agent Integration

- Supports receiving **Codex / Claude Hook** events and installing hook configurations.
- Supports reading local sessions from **Kimi / Cursor / DSH**.
- When a user **explicitly clicks to install Hooks**, the existing client configuration is backed up and merged.
- See [AGENT_HOOKS.md](AGENT_HOOKS.md) for full details.

## Operating Modes & Platform Status

### Three Operating Modes

1. **Studio Native Window**: Runs inside a native desktop application window.
2. **Web Server Mode**: Runs an authenticated local-only HTTP server accessed via a local browser.
3. **`simple` Mode**: Background-only rendering and output without exposing an HTTP server.

Closing the native window keeps the engine running in the background; the browser UI is opened explicitly via the menu.

### Platform Verification Status

- **macOS**: The native Studio host has been built locally; core compilation and offline tests pass in CI.
- **Linux**: Core compilation and offline tests pass in CI; Studio and USB hardware functionality have not been verified on a physical Linux machine.
- **Windows**: Driver paths are retained, but the current Studio build is blocked by a WinRT cover-reader interface conversion error (E0308) at `src/studio/now_playing/windows.rs:101`. Hardware testing remains pending.

## Sensors, Media, Weather & Lyrics Details

### Media & System Audio (macOS)

- macOS media reading and system audio capture (process tap) require **macOS 14.2+**.
- System audio capture requires appropriate OS permissions and must be explicitly enabled in the UI.

### Weather

- Uses **Open-Meteo** with access to multiple weather data sources and optional device geolocation.
- **Native App**: After clicking to grant permission, background updates run on-demand at most once per hour.
- **CLI / Browser Mode**: Performs a single one-shot geolocation lookup.
- **Vertical Card**: Emphasizes the weather icon and large temperature reading, layering high/low, feels-like temperature and humidity; secondary information is shown according to the remaining height, and the footer keeps the source or update-delay status.

### Lyrics

- Reads the local Apple Music cache and multiple public sources, querying by track metadata.
- Lyrics are **not queried** in simulated (`--demo`) mode.

### Hardware Sensors

- **New macOS Sensors**: Disk Data volume usage ratio, `en*` interface network throughput (`B/s`), HID/SMC temperatures and fan speeds, and `IOAccelerator` GPU utilization.
- **Status States**: Supports `ok`, `unavailable`, and `stale` states; missing values display `--`.
- **Windows / Linux**: These new sensors are currently interface stubs only on Windows and Linux.
- **Simulated Data**: Demo/simulated data is explicitly labeled in the UI and output.

## Build, Run & Verification

All commands below are relative to the repository root.

### 1. Prerequisites

- **Common**: Rust `stable`, Node.js `22+`, `npm`.
- **Linux**: `pkg-config`, `libudev-dev`, `libpulse-dev` (e.g., on Debian/Ubuntu: `sudo apt-get install pkg-config libudev-dev libpulse-dev`); USB permissions require the udev rule `99-trofeo-lcd.rules`.
- **Windows**: MSVC toolchain (native Studio packaging has not been verified).
- **macOS**: Xcode Command Line Tools and **macOS 14.2+**.

### 2. Build Frontend & Engine

```bash
npm --prefix studio-web ci
npm --prefix studio-web run build
cargo build --release --features studio --bin trofeo-studio
```

### 3. Safe Simulated Preview (No USB Output)

Run with an isolated data directory in demo mode:
```bash
./target/release/trofeo-studio serve --data-dir .studio-demo --demo --no-usb
```
Open the full local authenticated URL printed in the terminal.

> [!IMPORTANT]
> `--demo` is strictly for simulated editing preview. Keep `--no-usb` enabled and do not click to switch to live/USB mode to take over an existing display output.

### 4. Offline PNG Rendering

```bash
./target/release/trofeo-studio render --data-dir .studio-demo --demo --output lcd-demo.png
```

### 5. Local Production Use (Isolated Data Directory)

```bash
./target/release/trofeo-studio serve --data-dir .studio-local
```
Verify, save, and apply your layout in the UI, then explicitly enable USB output (and explicitly enable system audio if needed). By default, it only binds an authenticated server on `127.0.0.1` and does not listen publicly.

### 6. Build macOS Native App

```bash
npm --prefix studio-app ci
npm --prefix studio-app run build
```
Output bundle: `studio-app/src-tauri/target/release/bundle/macos/Trofeo Studio.app`.

> The bundle uses local ad-hoc signing only. No claim is made of Apple notarization or App Store distribution; GitHub Releases provides a prebuilt binary, also unnotarized, so the first launch must be allowed in System Settings.

### 7. Frontend Development

```bash
npm --prefix studio-web run dev
```
Connects to the discovery file of an already-running engine; see [STUDIO_README.md](STUDIO_README.md) for details.

### 8. Tests & Verification

```bash
npm --prefix studio-web test
cargo test --features studio -- --test-threads=1
```

- Tests requiring physical hardware or network access are marked `ignored`.
- Isolated API test (uses `target/release/trofeo-studio` by default in a temporary directory with USB disabled):
```bash
python3 scripts/test_studio_api.py
```

## Legacy Binaries & Related Documentation

- The legacy `trofeo_lcd` and `trofeo_screen` binaries are retained.
- Screen capture and virtual monitor setup for `trofeo_screen` are documented in [GUIDE_SECOND_MONITOR.md](GUIDE_SECOND_MONITOR.md).
- **Warning**: Do not run multiple programs that output to the USB display at the same time.
- Engineering & development usage: [STUDIO_README.md](STUDIO_README.md)
- Agent Hook integration: [AGENT_HOOKS.md](AGENT_HOOKS.md)
- Changelog: [CHANGELOG.md](CHANGELOG.md)

## License & Acknowledgements

- Licensed under **GPL-3.0-or-later**; see [LICENSE](LICENSE) in the repository root.
- **Upstream & Protocol Attribution**:
  - Upstream driver: [sukualam/trofeo-lcd](https://github.com/sukualam/trofeo-lcd)
  - Protocol reverse engineering: [Lexonight1/thermalright-trcc-linux](https://github.com/Lexonight1/thermalright-trcc-linux)
- **Acknowledgements**: MacTR, apple_sensors, tiny-skia, fontdue, mlua, MediaRemoteAdapter, MiSans, and NotoSC. Third-party asset licenses are detailed in [NOTICE.md](NOTICE.md) and the respective asset directories.

DSH-PET includes 25 transparent actions (2,866 frames at 12fps) by default: manually add the transparent pet component, with no import required. Seven state pools and three additional music actions play complete random clips without consecutive repeats; a shared source-space viewport preserves character scale across actions and keeps full-frame viewing. Selection `dsh` prefers an explicitly imported project pack of the same name; `builtin:dsh` always restores the bundled pack without deleting user assets. Artwork by PC2005-cloud/dsh-pet contributors; character by 上善无形, DeepSeek variant by ZipZipPipe. [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/): attribution, non-commercial, share alike. [Source, conversion details and NOTICE](docs/pet-animation-v1.md).
