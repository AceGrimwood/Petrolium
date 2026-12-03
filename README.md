<p align="center"><img src="icon.png" alt="Petrolium icon" width="96"></p>

# Petrolium

Rust-based GPU/CPU monitor and in-game overlay for Windows. Read-only replacement for MSI Afterburner's monitoring: no overclocking.

100% Vibecoded, but somehow it does the job better than Afterburner in terms of usability. It's my first Public repo, please be gentle.

## Install

Get the file for your system from [Releases](https://github.com/AceGrimwood/Petrolium/releases/latest):

| System | File | How |
|---|---|---|
| Windows | `Petrolium-Setup-<version>.exe` | Run it. No admin needed. |
| macOS | `Petrolium-<version>-macos.dmg` | Drag to Applications. Not signed: first time, right-click → Open. |
| Debian / Ubuntu | `petrolium_<version>-1_amd64.deb` | `sudo apt install ./petrolium_*.deb` |
| Arch | `petrolium-<version>-1-x86_64.pkg.tar.zst` | `sudo pacman -U petrolium-*.pkg.tar.zst` |

Start **Petrolium** from the Start menu / app launcher. Update on every system with **Check for updates** in the app (Linux asks for your password). Uninstall: Settings → Apps (Windows), delete the app (macOS), `apt remove petrolium`, `pacman -R petrolium`.

The macOS, Debian and Arch packages are new and untested on real machines. Bug reports welcome.

## First run

- **FPS on Windows:** Overlay tab → **Add me to Performance Log Users** (one admin prompt), then sign out and back in.
- **FPS on Linux:** the package installs MangoHud and turns it on for Vulkan games (Proton and most native games) with its own HUD hidden. Sign out and back in once after installing. OpenGL games need the Steam launch option `mangohud %command%`. If you use MangoHud yourself: Petrolium's setting replaces your MangoHud config for games it starts.
- **FPS on macOS:** start the game with Apple's Metal HUD logging, e.g. Steam launch option `MTL_HUD_ENABLED=1 MTL_HUD_LOG_ENABLED=1 %command%` (the Overlay tab has a Copy button). macOS then also draws its own small HUD.
- **Overlay:** shows over fullscreen games automatically. Windowed game? Overlay tab → Games → **Add an open window**. Not over exclusive fullscreen: set the game to windowed or borderless. `Ctrl+Alt+O` toggles it.
- **Exclusive fullscreen:** Overlay tab → **Inject RTSS** next to the game. [RivaTuner Statistics Server](https://www.guru3d.com/download/rtss-rivatuner-statistics-server-download/) (free; the installer and the Overlay tab offer its download page) then draws the overlay inside the game. Like Afterburner, Petrolium starts it in the background with one tray icon: **Set up RivaTuner** once (one admin prompt), after that no prompts. Start RivaTuner before the game (Petrolium does when it starts). No graphs there.
- **Game vs system:** the *Game CPU / RAM / GPU / VRAM* stats show what the game in front uses, next to the whole system's numbers.
- **Layout:** Overlay tab → **Open overlay editor** to drag, reorder, rename and recolor stats.
- **Benchmark:** `Ctrl+Alt+B` starts and stops recording the game in front.

Full GPU stats need an NVIDIA GPU. AMD and Intel GPUs on Windows show usage and VRAM only (no temperature, clocks, fan or power yet).

## Other systems and graphics cards (experimental)

Petrolium is built and tested on **Windows with an NVIDIA GPU only**. The code also contains theoretical support for other setups. It has never been run on them and **might not work**:

| | Linux | macOS |
|---|---|---|
| App starts, CPU / RAM stats, graphs | should compile and run | should compile and run |
| NVIDIA GPU (via NVML) | should work | not available |
| AMD / Intel GPU | read from `/sys/class/drm` (amdgpu: usage, temp, clocks, VRAM, fan, power; Intel: little) | not available |
| FPS, benchmark | via MangoHud (installed and turned on by the package) | via the Metal HUD log, for games started with it |
| Game detection | X11 and XWayland games (not native Wayland) | games you add to the list |
| Hotkeys, start at sign-in | X11 | should work |
| Game CPU / RAM / GPU / VRAM | CPU, RAM; GPU and VRAM on amdgpu, Intel (Linux 5.19+) and NVIDIA | CPU, RAM |
| In-app updates | yes (.deb and Arch package) | yes |
| Tray icon | no | should work |
| See-through overlay | needs a compositing window manager; use **Always show** | untested |

Neither Linux nor macOS lets another program see a game's frames on its own, so FPS there comes from tools that sit in the game: MangoHud (a Vulkan layer, like the overlays of Steam and Discord) and Apple's Metal HUD. Neither FPS path has been tried on a real machine yet.

Build on Linux needs OpenSSL development files (`libssl-dev` / `openssl-devel`) and `pkg-config`. Bug reports from these systems are welcome.

## Fonts

Appearance tab: pick any font installed on your system for the interface. Overlay editor: pick one for the overlay.

## Build from source

```
cargo build --release
```
