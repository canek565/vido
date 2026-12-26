#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
test "$(uname -m)" = x86_64
version=$(awk -F'"' '/^version = / {print $2;exit}' Cargo.toml)
out="$PWD/target/linux-dist"
tools="$PWD/target/linux-tools"
mkdir -p "$out" "$tools"
(
 cd "$tools"
 yt=2026.12.12
 node=node-v22.24.0-linux-x64
 if ! test -f yt-dlp_linux; then
  curl -fLSs "https://github.com/yt-dlp/yt-dlp/releases/download/$yt/yt-dlp_linux" -o yt-dlp_linux
 fi
 echo '57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a  yt-dlp_linux' | sha256sum -c -
 test -f yt-dlp.LICENSE || curl -fLSs "https://raw.githubusercontent.com/yt-dlp/yt-dlp/$yt/LICENSE" -o yt-dlp.LICENSE
 test -f "$node.tar.xz" || curl -fLSs "https://nodejs.org/dist/v22.24.0/$node.tar.xz" -o "$node.tar.xz"
 echo "d97f6cf3dcda8aac8401ffc168b0e6b6debb387a10816752e40e4bc88de33fa2  $node.tar.xz" | sha256sum -c -
 tar -xJf "$node.tar.xz" --strip-components=1 "$node/bin/node" "$node/LICENSE"
)
cargo build --locked --release
target=${CARGO_TARGET_DIR:-$PWD/target}
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
root="$stage/pkg"
app="$root/usr/lib/vido"
doc="$root/usr/share/doc/vido"
mkdir -p "$root/DEBIAN" "$root/usr/bin" "$app" "$doc"
install -m755 "$target/release/vido" "$app/vido"
install -m755 "$tools/yt-dlp_linux" "$app/yt-dlp"
install -m755 "$tools/bin/node" "$app/node"
install -m644 "$tools/LICENSE" "$doc/node.LICENSE"
install -m644 "$tools/yt-dlp.LICENSE" linux/README.md "$doc"
install -m644 /usr/share/common-licenses/GPL-3 "$doc/GPL-3"
ln -s ../lib/vido/vido "$root/usr/bin/vido"
install -Dm644 linux/vido.desktop "$root/usr/share/applications/vido.desktop"
desktop-file-validate "$root/usr/share/applications/vido.desktop"
icon=$(find "$target/release/build/vido" "$target/release/build" -name icon.rgba -path '*/vido*/*' -print -quit 2>/dev/null || true)
test -n "$icon"
ffmpeg -loglevel error -f rawvideo -pixel_format rgba -video_size 256x256 -i "$icon" -frames:v 1 "$stage/vido.png"
install -Dm644 "$stage/vido.png" "$root/usr/share/icons/hicolor/256x256/apps/vido.png"
cat > "$root/DEBIAN/control" <<EOF
Package: vido
Version: $version
Architecture: amd64
Section: video
Priority: optional
Maintainer: canek565 <282060643+canek565@users.noreply.github.com>
Homepage: https://github.com/canek565/vido
Depends: libc6 (>= 2.35), libgcc-s1, libstdc++6, ca-certificates, xz-utils, ffmpeg, mpv, xdg-utils, libnotify-bin, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxrandr2, libwayland-client0, libegl1, libgl1, fonts-dejavu-core, xdg-desktop-portal
Recommends: xdg-desktop-portal-gtk | xdg-desktop-portal-kde, libgl1-mesa-dri
Description: Vido native desktop video and audio downloader
 Rust desktop application for X11 and Wayland. Includes yt-dlp and Node.js.
EOF
dpkg-deb -Zxz -z2 --threads-max=3 --root-owner-group --build "$root" "$out/vido_${version}_amd64.deb"
mkdir "$stage/vido-linux-x86_64"
cp -a "$app/." "$doc/." "$stage/vido.png" "$stage/vido-linux-x86_64/"
XZ_OPT="-T3 -2" tar -C "$stage" -cJf "$out/vido-linux-x86_64.tar.xz" vido-linux-x86_64
(cd "$out" && sha256sum "vido_${version}_amd64.deb" vido-linux-x86_64.tar.xz > SHA256SUMS-linux.txt)
bash linux/appimage.sh
bash linux/prepare-aur.sh
