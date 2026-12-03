# Releasing Petrolium

1. Bump `version` in `Cargo.toml` (the only place the version lives) and run `cargo build` so `Cargo.lock` follows.
2. Commit, then tag and push:
   ```
   git tag v0.2.0
   git push origin main v0.2.0
   ```
3. `.github/workflows/release.yml` checks the tag matches `Cargo.toml`, runs the tests, builds every
   package in parallel and, only if all succeed, publishes GitHub Release `v0.2.0` with a `.sha256` for each:

   | System | File | Built by |
   |---|---|---|
   | Windows | `Petrolium-Setup-0.2.0.exe` | Inno Setup, `scripts/release.ps1` |
   | macOS (Intel + Apple silicon) | `Petrolium-0.2.0-macos.dmg` | `scripts/package-macos.sh` |
   | Debian / Ubuntu | `petrolium_0.2.0-1_amd64.deb` | `cargo deb` (metadata in `Cargo.toml`) |
   | Arch | `petrolium-0.2.0-1-x86_64.pkg.tar.zst` | `scripts/package-arch.sh`, `packaging/PKGBUILD` |

The macOS app is not signed or notarized (no Apple developer account), so on first launch it must be
opened with right-click > Open. Every system has the in-app **Check for updates**: it picks the file
for how that copy was installed (installer, dmg, .deb, Arch package), so all four names must stay as they are.

Installed copies pick it up from the **Check for updates** button: it reads the latest release of the
`repository` in `Cargo.toml`, downloads the file for its system, checks it against the `.sha256`, then
installs it: the Windows installer runs silently; on Linux `pkexec` asks for the password and runs
`apt-get install` / `pacman -U`; on macOS the app bundle is replaced from the dmg after the app quits.
The new version is started again. A failed download or a checksum mismatch installs nothing.

## Fallback: release from this machine

Needs Inno Setup 6 (`winget install JRSoftware.InnoSetup`) and, to publish, the GitHub CLI logged in.

```
.\scripts\release.ps1            # builds dist\Petrolium-Setup-<version>.exe and .sha256
.\scripts\release.ps1 -Publish   # also creates the GitHub Release
```

Without `gh`, create release `v<version>` on GitHub by hand and upload both files from `dist\`.
Both names must stay as they are: the updater looks for `Petrolium-Setup-*.exe` and its `.sha256`.

## Installer notes

- Per-user install to `%LOCALAPPDATA%\Programs\Petrolium`: no admin prompt. Nothing Petrolium
  reads needs admin; FPS capture asks for "Performance Log Users" membership itself when needed.
- Start menu entry "Petrolium" (found by Windows search); uninstall from Settings > Apps.
- Release builds have no console window; debug builds keep it for logs.
