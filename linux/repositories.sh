#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
v=$(awk -F'"' '/^version = / {print $2;exit}' Cargo.toml)
out=$PWD/target/linux-dist
export GNUPGHOME=$HOME/.local/share/vido-signing
key=31746A93D52EBC685753755C153DF65B8C42C0B6
base=https://raw.githubusercontent.com/canek565/vido/packages
repo=$HOME/.local/share/vido-packages
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$repo"/{apt,arch,rpm}
if [ ! -d "$repo/.git" ]; then git init -b packages "$repo"; fi
gpg --export "$key" >"$repo/vido.gpg"
gpg --armor --export "$key" >"$repo/vido.asc"
grep -Fxq "GPGKey=$(base64 -w0 "$repo/vido.gpg")" Vido.flatpakref || { echo "Check Flatpak reference signing key"; exit 1; }
grep -Fxq "Url=$base/flatpak/" Vido.flatpakref || exit 1
dpkg-deb -R "$out/vido_${v}_amd64.deb" "$tmp/pkg"
cd "$tmp/pkg"
touch usr/lib/vido/managed
id=io.github.canek565.Vido
app=$tmp/app
mkdir -p "$app/files"/{bin,share/applications,share/icons/hicolor/256x256/apps,share/doc}
cp usr/lib/vido/{vido,node,yt-dlp} "$app/files/bin/"
cp -r usr/share/doc/vido "$app/files/share/doc/"
printf '#!/bin/sh\nexec xdg-open "$1"\n' >"$app/files/bin/mpv"
chmod +x "$app/files/bin/mpv"
sed "s|/usr/bin/vido|vido|;s/^Icon=vido/Icon=$id/" usr/share/applications/vido.desktop >"$app/files/share/applications/$id.desktop"
cp usr/share/icons/hicolor/256x256/apps/vido.png "$app/files/share/icons/hicolor/256x256/apps/$id.png"
cat >"$app/metadata" <<EOF
[Application]
name=$id
runtime=org.freedesktop.Platform/x86_64/25.08
sdk=org.freedesktop.Sdk/x86_64/25.08
EOF
flatpak build-finish --command=vido --share=network --share=ipc --socket=fallback-x11 --socket=wayland --device=dri --filesystem=xdg-download --filesystem=xdg-videos --talk-name=org.kde.StatusNotifierWatcher --talk-name=org.freedesktop.Notifications "$app"
flatpak build-export --gpg-sign="$key" "$repo/flatpak" "$app" stable
flatpak build-update-repo --gpg-sign="$key" --title=Vido "$repo/flatpak"
cat >"$repo/vido.flatpakrepo" <<EOF
[Flatpak Repo]
Title=Vido
Url=$base/flatpak/
GPGKey=$(base64 -w0 "$repo/vido.gpg")
EOF
flatpak build-bundle --repo-url="$base/flatpak/" --gpg-keys="$repo/vido.gpg" --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo "$repo/flatpak" "$tmp/Vido.flatpak" "$id" stable
cp "$tmp/Vido.flatpak" "$out/Vido.flatpak"
dpkg-deb -Zxz -z1 --threads-max=2 --root-owner-group --build . "$repo/apt/vido_${v}_amd64.deb"
(
 cd "$repo/apt"
 dpkg-scanpackages . /dev/null >Packages
 gzip -knf Packages
 apt-ftparchive release . >"$tmp/Release"
 mv "$tmp/Release" .
 gpg --batch --yes -u "$key" -o InRelease --clearsign Release
)
pkg=vido-$v-1-x86_64.pkg.tar.zst
cat >.PKGINFO <<EOF
pkgname = vido
pkgbase = vido
pkgver = $v-1
pkgdesc = Vido video downloader
url = https://github.com/canek565/vido
builddate = $(date +%s)
packager = canek565
size = $(du -sb usr | cut -f1)
arch = x86_64
EOF
for dep in ffmpeg mpv xdg-utils libnotify libxkbcommon-x11 libx11 libxcursor libxi libxrandr wayland libglvnd ttf-dejavu xdg-desktop-portal; do echo "depend = $dep" >>.PKGINFO; done
tar --owner=0 --group=0 --zstd -cf "$repo/arch/$pkg" .PKGINFO usr
(
 cd "$repo/arch"
 gpg --batch --yes -u "$key" --detach-sign "$pkg"
 repo-add -R -s -k "$key" vido.db.tar.gz "$pkg"
 for f in vido.db vido.files; do cp --remove-destination "$f.tar.gz" "$f"; cp --remove-destination "$f.tar.gz.sig" "$f.sig"; done
)
top=$tmp/build
mkdir -p "$top"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
cat >"$top/vido.spec" <<EOF
Name: vido
Version: $v
Release: 1
Summary: Vido video downloader
License: LicenseRef-Proprietary
URL: https://github.com/canek565/vido
Requires: ffmpeg mpv xdg-utils libnotify libxkbcommon-x11 xdg-desktop-portal
%global debug_package %{nil}
%global __os_install_post %{nil}
%description
Native desktop video downloader for Linux.
%install
mkdir -p %{buildroot}
cp -a $tmp/pkg/usr %{buildroot}/
%files
/usr/bin/vido
/usr/lib/vido
/usr/share/doc/vido
/usr/share/applications/vido.desktop
/usr/share/icons/hicolor/256x256/apps/vido.png
EOF
rpmbuild --define "_topdir $top" --define '_binary_payload w3.zstdio' -bb "$top/vido.spec"
rpmfile=vido-$v-1.x86_64.rpm
cp "$top/RPMS/x86_64/$rpmfile" "$repo/rpm/"
cd "$repo/rpm"
rpmsign --define "_gpg_name $key" --define "__gpg /usr/bin/gpg" --addsign "$rpmfile"
createrepo_c .
gpg --batch --yes -u "$key" --armor --detach-sign repodata/repomd.xml
cat >"$repo/vido.repo" <<EOF
[vido]
name=Vido Linux
baseurl=$base/rpm/
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=$base/vido.asc
EOF
