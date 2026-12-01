#!/bin/bash
# Shows an app under Wayland and leaves a picture of the screen in /out/wayland.png; fails without one:
#   look.sh /target/debug/katalog --page 9 --window 1280x800
# Weston runs nested in a virtual X display (Xvfb): headless, Weston offers no seat and GPUI stops. The app draws
# through Vulkan on the CPU (llvmpipe). X11 itself cannot be looked at this way: llvmpipe shows nothing in Xvfb.
# DRAW_SECONDS: how long the app is given to draw its first frames on the CPU (default 12).
set -u
mkdir -p /tmp/xdg && chmod 700 /tmp/xdg
export XDG_RUNTIME_DIR=/tmp/xdg
rm -f /out/wayland.png /out/wayland-screenshot-*.png

# Waits up to `$2` seconds for the file `$1` to stand.
await() {
    for _ in $(seq 1 "$2"); do [ -e "$1" ] && return 0; sleep 1; done
    echo "gave up waiting for $1" >&2
    exit 1
}

Xvfb :99 -screen 0 1600x1000x24 >/dev/null 2>&1 &
await /tmp/.X11-unix/X99 20
export DISPLAY=:99
weston --backend=x11-backend.so --use-pixman --width=1560 --height=980 --socket=wayland-1 --debug \
    > /out/weston.log 2>&1 &
await /tmp/xdg/wayland-1 30
export WAYLAND_DISPLAY=wayland-1
"$@" > /out/app.log 2>&1 &
app=$!
sleep "${DRAW_SECONDS:-12}"
if ! kill -0 "$app" 2>/dev/null; then
    echo "the app ended before it was looked at:" >&2
    tail -20 /out/app.log >&2
    exit 1
fi
(cd /out && weston-screenshooter >/dev/null 2>&1)
kill "$app"
shot=$(ls /out/wayland-screenshot-*.png 2>/dev/null | head -1)
if [ -z "$shot" ]; then
    echo "weston took no picture" >&2
    exit 1
fi
mv "$shot" /out/wayland.png
echo "/out/wayland.png"
