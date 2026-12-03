#!/bin/sh
# Builds dist/petrolium-<version>-1-x86_64.pkg.tar.zst. Run on Arch (the release workflow uses an
# archlinux container): needs base-devel, rust, openssl, pkgconf.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release --locked
work=$(mktemp -d)
cp target/release/petrolium icon.png packaging/petrolium.desktop packaging/linux/90-petrolium-mangohud.conf packaging/linux/petrolium-tmpfiles.conf packaging/linux/petrolium.install "$work/"
sed "s/^pkgver=.*/pkgver=$version/" packaging/PKGBUILD > "$work/PKGBUILD"
# makepkg refuses to run as root.
if [ "$(id -u)" = 0 ]; then
    id builder >/dev/null 2>&1 || useradd -m builder
    chown -R builder "$work"
    su builder -c "cd '$work' && makepkg -f --nodeps"
else
    (cd "$work" && makepkg -f --nodeps)
fi
mkdir -p dist
cp "$work"/*.pkg.tar.zst dist/
