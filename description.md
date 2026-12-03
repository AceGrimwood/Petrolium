# Petrolium

Show GPU stats. Show overlay. Run benchmark. That's it.

No overclock. No voltage. No fan control. No risk.

A read-only, plain-language replacement for the *monitoring* half of MSI Afterburner (and RivaTuner's overlay). The tuning half is left out on purpose.

## Why

Other tools = confusing. Tiny graphs, no labels, settings everywhere. Petrolium = simple. Numbers big, words plain.

## Platform & scope

- Windows 10/11, NVIDIA GPUs first (NVML). AMD (ADLX) = later.
- Single exe, no installer, no driver, no admin rights.
- Every stat is `Option`: if the hardware or API does not report it, the card says **n/a** and why. Never a fake zero.

## Features

**Dashboard** — two views. *Monitoring* (default, Afterburner-style): one stacked graph per stat, red line on black, min/max and current value. *Cards*: big cards with plain words ("cool" / "warm" / "hot" / "throttling") and a graph of the selected stat. Trackable stats:

| Stat | Source | Status |
|---|---|---|
| GPU temp | NVML | v0.1 |
| GPU hotspot temp | not exposed by NVML | n/a (needs vendor API, later) |
| GPU usage % | NVML | v0.1 |
| GPU core clock | NVML | v0.1 |
| GPU memory clock | NVML | v0.1 |
| VRAM used / % | NVML | v0.1 |
| Fan speed (% and RPM) | NVML (laptops often report none) | v0.1 |
| Power draw (W) | NVML | v0.1 |
| Power limit (W, % used) | NVML | v0.1 |
| Throttle reason | NVML | v0.1 |
| Voltage | not exposed by NVML | n/a |
| System RAM | OS | v0.1 |
| CPU usage % | OS | v0.1 |
| CPU clock | OS | v0.1 |
| CPU temp | no unprivileged Windows API | n/a |
| Frame rate / frame time | needs ETW present events (PresentMon-style) | later; benchmark has its own FPS |

**Overlay** — always-on-top, click-through, transparent window with the stats you pick. Presets: Minimal, Detailed, Esports. Works over windowed / borderless games (not exclusive fullscreen — that needs DLL injection, which we refuse to do: anti-cheat risk). Per-game profiles: each profile is a full overlay style tied to a program (e.g. `game.exe`) and applies automatically while that program is the foreground window; otherwise the Default style is used. With "auto-show" on (default) the overlay also appears by itself while a profile's program is in front and hides when you leave it; Ctrl+Alt+O hides it until the foreground program changes. Row names are editable ("Rename rows"). Global hotkeys (no admin needed): Ctrl+Alt+O shows/hides the overlay, Ctrl+Alt+P cycles Auto, Default, then each profile (pinning a style).

**Benchmark** — built in, no extra app. Renders a fixed GPU-heavy scene for 30 s while sampling sensors. Reports FPS avg / 1% low / min / max, temp, power, throttle events. Saves past runs and compares against the previous one. Same scene every time, so runs are comparable on one machine (not across machines or against other tools).

**Appearance** — default look is MSI Afterburner (dark grey, red graphs on black). Five themes (Afterburner, Dark, Light, Midnight, Terminal), then everything is editable: UI scale, font size, corner rounding, 8 UI colors, graph height / time window / line width / fill / background / grid, a line color per stat, and full overlay styling (stats, text size, width, position, units, colors). Saved automatically; "Reset everything" restores defaults.

**History** — a session is recorded while the app is open (1 sample/s, last hour in memory). Shown as a graph over the recorded time. CSV export button.

**Tray & startup** — closing the window keeps Petrolium running in the notification area (needed for auto-show). Tray menu: Open, Show overlay, Auto-show with games, Start with Windows, Quit. "Start with Windows" adds a per-user Run entry that launches hidden in the tray (`--background`). Only one instance runs; launching again opens the existing window.

**Alerts** — "tell me if temp > X." Off by default. Shown as a banner in-app and on the overlay.

## What it won't do

No clock edit. No power limit. No voltage curve. No fan curve. Read-only, always. Can't break your GPU if it can't touch it. No process injection.

## Tech

- Rust, `eframe`/`egui` (GPU-rendered UI, one binary).
- `nvml-wrapper` — NVML loaded at runtime from the NVIDIA driver, read-only calls only.
- `sysinfo` — CPU / RAM.
- A sampler thread polls at 1 Hz and publishes immutable snapshots; the UI never blocks on a driver call.
- Settings and benchmark runs stored as JSON under `%APPDATA%\Petrolium`.

## Layout

```
src/main.rs       window, tabs, app state
src/sensors.rs    Snapshot + sampler thread (NVML, sysinfo)
src/words.rs      numbers -> plain words, colors
src/history.rs    ring buffer, CSV export
src/dashboard.rs  monitoring graphs + cards
src/theme.rs      appearance model, themes, egui styling
src/customize.rs  Appearance + overlay settings tabs
src/overlay.rs    overlay window + presets
src/profiles.rs   per-game overlay styles, auto/pinned choice
src/winapi.rs     hotkeys, foreground program, autostart, single instance (raw Win32)
src/tray.rs       notification-area icon + menu
src/benchmark.rs  scene, run, stats, saved runs
src/alerts.rs     threshold checks
src/store.rs      JSON persistence
```

## For who

People who want clean stats + overlay + benchmark, and nothing that can fry their card.
