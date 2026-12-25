#!/usr/bin/env bash
set -eu
unset DISPLAY
export XDG_RUNTIME_DIR=$(mktemp -d)
export HOME="$XDG_RUNTIME_DIR" XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=vido-test LIBGL_ALWAYS_SOFTWARE=1
weston --backend=headless --socket=vido-test --idle-time=0 --log=target/weston.log &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT
for i in {1..50};do test -S "$XDG_RUNTIME_DIR/vido-test" && break; sleep .2;done
test -S "$XDG_RUNTIME_DIR/vido-test"
WAYLAND_DEBUG=1 "$1" >target/wayland.log 2>&1 &
app=$!
trap 'kill "$app" "$server" 2>/dev/null || true' EXIT
sleep 5
kill -0 "$app" || { tail -12 target/wayland.log; exit 1; }
grep -m1 'set_title("Vido")' target/wayland.log
grep -m1 'wl_surface.*attach(wl_buffer' target/wayland.log
