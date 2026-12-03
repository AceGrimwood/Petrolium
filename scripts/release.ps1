# Builds Petrolium and its installer into dist\, with a SHA-256 file for the in-app updater.
# Used by .github/workflows/release.yml, and by hand as a fallback:
#   .\scripts\release.ps1            build dist\Petrolium-Setup-<version>.exe and .sha256
#   .\scripts\release.ps1 -Publish   also create GitHub Release v<version> with them (needs gh, logged in)
param([switch]$Publish)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $version) { throw 'No version in Cargo.toml' }
Write-Host "Petrolium $version"

cargo build --release --locked
if ($LASTEXITCODE) { throw 'cargo build failed' }

$iscc = (Get-Command iscc.exe -ErrorAction SilentlyContinue).Source
if (-not $iscc) {
    $iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe") |
        Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $iscc) { throw 'Inno Setup 6 not found: install it from https://jrsoftware.org/isdl.php (or: winget install JRSoftware.InnoSetup)' }
& $iscc /Q "/DAppVersion=$version" installer\petrolium.iss
if ($LASTEXITCODE) { throw 'iscc failed' }

$name = "Petrolium-Setup-$version.exe"
$setup = "dist\$name"
$hash = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$PWD\$setup.sha256", "$hash  $name`n")
Write-Host "$setup`n$hash"

if ($Publish) {
    gh release create "v$version" $setup "$setup.sha256" --title "Petrolium $version" --generate-notes
    if ($LASTEXITCODE) { throw 'gh release create failed' }
}
