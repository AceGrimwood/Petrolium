# Petrolium

Show GPU stats. Show overlay. Run benchmark. That's it.

No overclock. No voltage. No fan control. No risk.

## Why

Other tools = confusing. Tiny graphs, no labels, settings everywhere. Petrolium = simple. Numbers big, words plain.

## Features

**Dashboard** — big cards, plain words ("cool" / "warm" / "throttling"). History graph on tap. Trackable stats:

- GPU temp (+ hotspot temp)
- GPU usage %
- GPU core clock
- GPU memory clock
- Memory usage / VRAM usage %
- Fan speed (RPM + %)
- Power draw (watts)
- Power limit %
- Voltage
- Memory usage (system RAM)
- CPU usage %
- CPU temp
- CPU clock
- Frame rate (FPS)
- Frame time (ms)

**Overlay** — drag stat onto screen, done. Presets: Minimal, Detailed, Esports. Per-game profiles, hotkey swap.

**Benchmark** — built in, no extra app. Shows FPS avg/min/max, temp, power, throttle events. Saves past runs for compare. Export as image.

**History** — past sessions in-app, no CSV digging. CSV export still there if you want it.

**Alerts** — "tell me if temp > X." Off by default.

## What it won't do

No clock edit. No power limit. No voltage curve. No fan curve. Read-only, always. Can't break your GPU if it can't touch it.

## Tech

- Rust — fast, low overhead
- Read-only vendor sensor APIs (NVIDIA/AMD)
- GPU-accelerated overlay render
- No driver write access needed

## For who

People who want clean stats + overlay + benchmark, and nothing that can fry their card.
