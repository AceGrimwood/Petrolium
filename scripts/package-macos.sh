#!/bin/sh
# Builds dist/Petrolium-<version>-macos.dmg (Intel + Apple silicon in one app). Run on a Mac.
# Not signed or notarized: see RELEASING.md for what users see on first launch.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --locked --target aarch64-apple-darwin
cargo build --release --locked --target x86_64-apple-darwin

work=$(mktemp -d)
app="$work/Petrolium.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/petrolium" target/aarch64-apple-darwin/release/petrolium target/x86_64-apple-darwin/release/petrolium

icons="$work/petrolium.iconset"
mkdir "$icons"
for s in 16 32 64 128 256 512; do
    sips -z $s $s icon.png --out "$icons/icon_${s}x${s}.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/petrolium.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Petrolium</string>
  <key>CFBundleIdentifier</key><string>io.github.acegrimwood.petrolium</string>
  <key>CFBundleExecutable</key><string>petrolium</string>
  <key>CFBundleIconFile</key><string>petrolium</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST

# Ad-hoc signature: Apple silicon will not run a bundle without one.
codesign --force --deep --sign - "$app"

dmg="$work/dmg"
mkdir "$dmg"
cp -R "$app" "$dmg/"
ln -s /Applications "$dmg/Applications"
mkdir -p dist
hdiutil create -volname Petrolium -srcfolder "$dmg" -ov -format UDZO "dist/Petrolium-$version-macos.dmg"
