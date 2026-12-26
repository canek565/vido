#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/aur"
name=vido-canek565-bin
v=$(awk -F= '/^pkgver=/{print $2}' PKGBUILD)
[[ $v =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cp PKGBUILD .SRCINFO "$tmp/"
cd "$tmp"
makepkg --printsrcinfo | cmp - .SRCINFO
makepkg --verifysource
if [[ ${1:-} != --publish ]]; then echo "Verified $name $v. No upload."; exit 0; fi
git clone "ssh://aur@aur.archlinux.org/$name.git" upload
cd upload
if git rev-parse --verify HEAD >/dev/null 2>&1; then
    grep -Fxq "url='https://github.com/canek565/vido'" PKGBUILD || { echo "Unexpected upstream"; exit 1; }
    old=$(awk -F= '/^pkgver=/{print $2}' PKGBUILD)
    test "$(vercmp "$v" "$old")" -ge 0
fi
cp ../PKGBUILD ../.SRCINFO .
git add PKGBUILD .SRCINFO
if git diff --cached --quiet; then echo 'Already current'; exit; fi
git commit -m "Package Vido $v"
git push origin HEAD:master
