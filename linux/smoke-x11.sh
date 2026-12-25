set -eu
unset WAYLAND_DISPLAY WAYLAND_SOCKET
export XDG_SESSION_TYPE=x11 LIBGL_ALWAYS_SOFTWARE=1
export XDG_RUNTIME_DIR=$(mktemp -d)
export HOME="$XDG_RUNTIME_DIR"
bin=$1
"$bin" >target/linux-window.log 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
for i in {1..60};do
 if xdotool search --onlyvisible --name '^Vido$' >target/linux-window-id;then break;fi
 kill -0 "$pid" || { cat target/linux-window.log;exit 1; }
 sleep .3
done
test -s target/linux-window-id
sleep 1
ffmpeg -loglevel error -y -f x11grab -video_size 960x740 -i "$DISPLAY" -frames:v 1 -vf scale=720:-1 target/linux-screen.png
"$bin" 'vido://add?url=https%3A%2F%2Fyoutu.be%2Faqz-KE-bpKQ'
sleep 2
xdotool search --onlyvisible --name '^Vido$' | wc -l
ffmpeg -loglevel error -y -f x11grab -video_size 960x740 -i "$DISPLAY" -frames:v 1 -vf scale=720:-1 target/linux-links.png
cat target/linux-window.log
