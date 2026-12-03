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
| Frame rate, frame time, 1% low | ETW present events via bundled Intel PresentMon (no injection) | yes, needs admin or "Performance Log Users" |

**FPS capture** — Petrolium runs a bundled copy of Intel PresentMon 2.6 (MIT licence, shipped next to it as `PresentMon-LICENSE.txt`) that reads the present events Windows already logs. Nothing is injected, so anti-cheat has nothing to object to. Windows lets only administrators and members of the local "Performance Log Users" group read those events: either run Petrolium as administrator, or press "Add me to Performance Log Users" in the Overlay tab once (one admin prompt; the group is found by its well-known SID, so it works on any Windows language), then sign out and back in. Without it, everything else works and FPS shows "n/a".

**Overlay** — always-on-top, click-through, transparent window in the game's top-left corner, drawn like Afterburner's by default: no box, dark-outlined text, a clock, one line per group with the name colored (GPU and MEM green, CPU and RAM blue, FPS pink), orange values in aligned columns with small units, memory in MB, and a frame-time graph (flat = smooth, spikes = stutter). Every part can be switched off or recolored. Each stat can be shown as text, as a graph (last 60 s; frame time per frame), or both. "CPU usage per core" lists every core with its own name (CPU1, CPU2…; the prefix is editable), a chosen number of cores per line. The background is see-through (alpha 0) or solid. It appears and disappears instantly, without Windows' fade.

**Overlay editor** — "Open overlay editor" (Overlay tab or tray menu, or start with `--overlay-editor`) opens a fullscreen editor over a dimmed screenshot of the game. Drag the overlay to where it should sit; drag stats by their handle into order; tick which to show; type a new name and pick a name color per stat (in grouped mode the whole group follows); set text size, value color, background, font, outline, units, grouping, graph and clock. Live preview with real values (sample FPS when no game is running). Esc or Done closes; everything saves automatically. Presets: Minimal, Detailed, Esports. Works over windowed / borderless games (not exclusive fullscreen — that needs DLL injection, which we refuse to do: anti-cheat risk).

It appears only over games: the foreground program counts as a game when it is drawing frames and either fills its monitor or has a profile (without FPS capture: fills its monitor or has a profile; the desktop never counts). "Always show" (off by default) keeps it up everywhere. The Overlay tab lists the programs drawing frames right now, with a "Make profile" button for windowed games. Per-game profiles: each profile is a full overlay style tied to a program (e.g. `game.exe`) and applies automatically while that program is in front; otherwise the Default style is used. Row names are editable ("Rename rows"). Global hotkeys (no admin needed): Ctrl+Alt+O overlay on/off, Ctrl+Alt+P cycles Auto, Default, then each profile (pinning a style), Ctrl+Alt+B starts/stops recording a benchmark of the game in front.

**Benchmark** — built in, no extra app. Renders a fixed GPU-heavy scene for 30 s while sampling sensors. Reports FPS avg / 1% low / min / max, temp, power, throttle events. Saves past runs and compares against the previous one. Same scene every time, so runs are comparable on one machine (not across machines or against other tools).

In-game recording: Ctrl+Alt+B in a game starts recording its frames, Ctrl+Alt+B again stops (the overlay shows "REC n s"). The run lands in the Benchmark tab with average FPS, 1% and 0.1% low, temperature, power and throttling, and is compared with the previous recording of the same game.

**Appearance** — default look is MSI Afterburner (dark grey, red graphs on black). Five themes (Afterburner, Dark, Light, Midnight, Terminal), then everything is editable: UI scale, font size, corner rounding, 8 UI colors, graph height / time window / line width / fill / background / grid, a line color per stat, and full overlay styling (stats, text size, width, position, units, colors). Saved automatically; "Reset everything" restores defaults.

**History** — a session is recorded while the app is open (1 sample/s, last hour in memory). Shown as a graph over the recorded time. CSV export button.

**Tray & startup** — closing the window keeps Petrolium running in the notification area (needed for the overlay). Tray menu: Open, Show overlay over games, Always show overlay, Start with Windows, Quit. "Start with Windows" adds a per-user Run entry that launches hidden in the tray (`--background`). Only one instance runs; launching again opens the existing window.

**Alerts** — "tell me if temp > X." Off by default. Shown as a banner in-app and on the overlay.

## What it won't do

No clock edit. No power limit. No voltage curve. No fan curve. Read-only, always. Can't break your GPU if it can't touch it. No process injection.

## Tech

- Rust, `eframe`/`egui` (GPU-rendered UI, one binary), OpenGL renderer: the overlay is a layered window with a color key (black = see-through and click-through), which only works for windows drawn through their regular surface; wgpu's Vulkan/DX12 swapchains bypass the key. eframe skips `App::ui` while the main window is hidden, so everything that must run from the tray (sensors, hotkeys, overlay, editor, saving) lives in `App::logic`.
- `nvml-wrapper` — NVML loaded at runtime from the NVIDIA driver, read-only calls only.
- `sysinfo` — CPU / RAM.
- Intel PresentMon 2.6 console (MIT), embedded and unpacked to `%APPDATA%\Petrolium`; run hidden in a job object so it never outlives Petrolium.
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
src/overlay.rs    overlay painter (shared with the editor), window, presets
src/editor.rs     fullscreen drag-and-drop overlay editor
src/profiles.rs   per-game overlay styles, auto/pinned choice
src/fps.rs        PresentMon process, per-program frame times, recording
src/winapi.rs     hotkeys, foreground window, autostart, single instance, job object, clock, screen capture (raw Win32)
vendor/presentmon PresentMon.exe + its MIT licence
src/tray.rs       notification-area icon + menu
src/benchmark.rs  scene, run, stats, saved runs
src/alerts.rs     threshold checks
src/store.rs      JSON persistence
```

## For who

People who want clean stats + overlay + benchmark, and nothing that can fry their card.
