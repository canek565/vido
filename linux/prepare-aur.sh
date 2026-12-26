#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F'"' '/^version = / {print $2;exit}' Cargo.toml)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
out=$PWD/target/linux-dist
sha=$(sha256sum "$out/vido-linux-x86_64.tar.xz" | cut -d' ' -f1)
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
sed -E "s/^pkgver=.*/pkgver=$version/;s/^sha256sums=.*/sha256sums=('$sha')/" linux/aur/PKGBUILD >"$tmp/PKGBUILD"
(cd "$tmp"; makepkg --printsrcinfo >.SRCINFO)
cp "$tmp/PKGBUILD" "$tmp/.SRCINFO" linux/aur/
tar -C "$tmp" -czf "$out/vido-canek565-bin-aur.tar.gz" PKGBUILD .SRCINFO
