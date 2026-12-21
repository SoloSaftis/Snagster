#!/usr/bin/env bash
# Run from the repo root after cargo build --release on Ubuntu 24.04.
set -euo pipefail
export VERSION
VERSION=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)
test -n "$VERSION"
# The same Apache-2.0 integer LSTM weights as the Flatpak. Verify before packaging.
mkdir -p dist/tessdata
for lang in eng nor; do
    curl -fsSL --retry 3 "https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/4.1.0/$lang.traineddata" -o "dist/tessdata/$lang.traineddata"
done
sha256sum -c <<'SUMS'
7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2  dist/tessdata/eng.traineddata
0451eb4f8049ae78196806bf878a389a2f40f1386fe038568cf4441226ba6ef2  dist/tessdata/nor.traineddata
SUMS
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
    for lang in eng nor; do cmp "dist/tessdata/$lang.traineddata" "$root/usr/share/snagster/tessdata/$lang.traineddata"; done
    cmp target/release/snagster "$root/usr/bin/snagster"
    "$root/usr/bin/snagster" help | grep -Fx "Snagster $VERSION"
    test -f "$root/usr/share/applications/io.github.SoloSaftis.Snagster.desktop"
done
