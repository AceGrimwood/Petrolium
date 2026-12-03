# Petrolium

GPU/CPU monitor and in-game overlay for Windows. Read-only replacement for MSI Afterburner's monitoring: no overclocking.

100% Vibecoded, but somehow it does the job better than Afterburner in terms of usability.

## Install

1. Download `Petrolium-Setup-<version>.exe` from [Releases](https://github.com/AceGrimwood/Petrolium/releases/latest).
2. Run it. No admin needed.
3. Start **Petrolium** from the Start menu.

Updates: click **Check for updates** in the top right of the app.

## First run

- **FPS:** Overlay tab → **Add me to Performance Log Users** (one admin prompt), then sign out and back in.
- **Overlay:** shows over games automatically. `Ctrl+Alt+O` toggles it.
- **Layout:** Overlay tab → **Open overlay editor** to drag, reorder, rename and recolor stats.
- **Benchmark:** `Ctrl+Alt+B` starts and stops recording the game in front.

Needs an NVIDIA GPU for GPU stats.

## Build from source

```
cargo build --release
```
