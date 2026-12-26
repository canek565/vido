#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
test "$(uname -m)" = x86_64
out=$PWD/target/linux-dist
cache=$PWD/target/linux-tools
runtime=$cache/runtime-x86_64
mkdir -p "$cache"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
if ! test -f "$runtime"; then
    curl -fsSL --retry 3 https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 -o "$tmp/runtime"
    cp "$tmp/runtime" "$runtime"
fi
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  $runtime" | sha256sum -c -
(cd "$out"; sha256sum -c SHA256SUMS-linux.txt)
app=$tmp/AppDir
mkdir -p "$app/usr/bin" "$app/usr/share/applications" "$app/usr/share/icons/hicolor/256x256/apps"
tar -xJf "$out/vido-linux-x86_64.tar.xz" -C "$app/usr/bin" --strip-components=1
cp "$app/usr/bin/vido.png" "$app/vido.png"
cp "$app/vido.png" "$app/usr/share/icons/hicolor/256x256/apps/"
ln -s vido.png "$app/.DirIcon"
sed 's|Exec=/usr/bin/vido|Exec=vido|' linux/vido.desktop >"$app/vido.desktop"
desktop-file-validate "$app/vido.desktop"
cp "$app/vido.desktop" "$app/usr/share/applications/"
cat >"$app/AppRun" <<'EOF'
#!/bin/sh
exec "$(dirname "$0")/usr/bin/vido" "$@"
EOF
chmod 755 "$app/AppRun"
mksquashfs "$app" "$tmp/image" -noappend -all-root -comp zstd -processors 2 -no-progress
file=Vido-x86_64.AppImage
cat "$runtime" "$tmp/image" >"$tmp/$file"
install -m755 "$tmp/$file" "$out/$file"
(cd "$out"; sha256sum "$file" >"$file.sha256")
