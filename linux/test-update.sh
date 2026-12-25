#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export VIDO_VERIFY_KEY="$(cat src/release.pem)"
version=$(awk -F'"' '/^version = / {print $2;exit}' Cargo.toml)
tag=v$version
helper=$(cat src/update.cjs)
if [[ ${1:-} == live ]]; then
 node -e "$helper" check 0.0.1 "$d" >"$d/log"
else
 export TEST_TAG=$tag
 mock='global.fetch=async url=>{
 const f=require("node:fs");
 if(url.includes("api.github.com"))return Response.json([{tag_name:"v99.0.0"},{tag_name:"linux-v99.0.0",draft:true},{tag_name:"linux-"+process.env.TEST_TAG}]);
 if(!url.includes("/linux-"+process.env.TEST_TAG+"/"))throw Error(url);
 return new Response(f.readFileSync("target/linux-dist/"+url.split("/").pop()));
 };'
 node -e "$mock$helper" check 0.0.1 "$d" >"$d/log"
fi
test "$(tail -1 "$d/log")" = "$tag"
file="$d/$tag.tar.xz"
mv "$file.sig" "$file.good"
printf bad >"$file.sig"
if node -e "$helper" verify 0.0.1 "$d" "$tag" 2>"$d/err"; then exit 1; fi
grep -q 'Error: signature' "$d/err"
mv "$file.good" "$file.sig"
printf bad >>"$file"
if node -e "$helper" verify 0.0.1 "$d" "$tag" 2>"$d/err"; then exit 1; fi
grep -q 'Error: hash' "$d/err"
truncate -s -3 "$file"
test ! -e "$d/current"
node -e "$helper" verify 0.0.1 "$d" "$tag"
test "$(cat "$d/current")" = "$tag"
test -x "$d/$tag/vido"
echo "Signed update to $tag OK"
xvfb-run -a -s "-screen 0 1024x768x24" dbus-run-session -- bash linux/smoke-x11.sh "$d/$tag/vido" >target/linux-updated.log 2>&1
echo "Updated Vido X11 OK"
