# Releasing Petrolium

1. Bump `version` in `Cargo.toml` (the only place the version lives) and run `cargo build` so `Cargo.lock` follows.
2. Commit, then tag and push:
   ```
   git tag v0.2.0
   git push origin main v0.2.0
   ```
3. `.github/workflows/release.yml` checks the tag matches `Cargo.toml`, runs the tests, builds the
   release exe and the Inno Setup installer, and publishes GitHub Release `v0.2.0` with
   `Petrolium-Setup-0.2.0.exe` and `Petrolium-Setup-0.2.0.exe.sha256`.

Installed copies pick it up from the **Check for updates** button: it reads the latest release of the
`repository` in `Cargo.toml`, downloads the installer, checks it against the `.sha256`, then quits and
runs the installer silently. The installer replaces the app in place and starts it again. A failed
download or a checksum mismatch installs nothing.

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
