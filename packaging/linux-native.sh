#!/usr/bin/env bash
# Run from the repo root after cargo build --release on Ubuntu 24.04.
set -euo pipefail
export VERSION
VERSION=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)
test -n "$VERSION"
mkdir -p dist
out=dist/Snagster-linux-x86_64
nfpm package -f packaging/linux.yaml -p deb -t "$out.deb"
nfpm package -f packaging/linux.yaml -p rpm -t "$out.rpm"
nfpm package -f packaging/linux.yaml -p archlinux -t "$out.pkg.tar.zst"
test "$(dpkg-deb -f "$out.deb" Version)" = "$VERSION-1"
test "$(rpm -qp --queryformat '%{VERSION}' "$out.rpm")" = "$VERSION"
bsdtar -xOf "$out.pkg.tar.zst" .PKGINFO | grep -Fx "pkgver = $VERSION-1"
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
dpkg-deb -x "$out.deb" "$tmp/deb"
for ext in rpm pkg.tar.zst; do
    mkdir "$tmp/$ext"
    bsdtar -xf "$out.$ext" -C "$tmp/$ext"
done
for root in "$tmp"/*; do
    cmp target/release/snagster "$root/usr/bin/snagster"
    "$root/usr/bin/snagster" help | grep -Fx "Snagster $VERSION"
    test -f "$root/usr/share/applications/io.github.SoloSaftis.Snagster.desktop"
done
