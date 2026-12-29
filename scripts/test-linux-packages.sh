#!/usr/bin/env bash
# Exercise both installed payloads with X11 and Wayland, without FUSE or a physical GPU.
set -euo pipefail
# Weston needs a real seat to provide keyboard and pointer events to GPUI.
if [[ "${1:-}" != --xvfb ]]; then
    exec xvfb-run -a -s '-screen 0 1440x900x24' "$0" --xvfb "$@"
fi
shift
arch="$(dpkg --print-architecture)"
work="$(mktemp -d)"
compositor=
cleanup() {
    if [[ -n "$compositor" ]]; then
        kill "$compositor" 2>/dev/null || true
        wait "$compositor" || true
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT
export XDG_RUNTIME_DIR="$work/runtime"
install -d -m700 "$XDG_RUNTIME_DIR"
cd "${1:-$(dirname "$0")/../dist/desktop}"
deb="Tonaris-linux-$arch.deb"
image="./Tonaris-linux-$arch.AppImage"
dpkg-deb --extract "$deb" "$work/deb"
binary="$work/deb/usr/bin/tonaris-desktop"
[[ "$("$binary" --version)" == "tonaris-desktop $(dpkg-deb --field "$deb" Version)" ]]
export WGPU_BACKEND=vulkan
run() {
    echo "$*"
    timeout 60 "$@" --demo --smoke | tee "$work/smoke.log"
    grep -q '^Collection ready in ' "$work/smoke.log"
}
unset WAYLAND_DISPLAY
export XDG_SESSION_TYPE=x11
run "$binary"
run "$image" --appimage-extract-and-run
export XDG_SESSION_TYPE=wayland
export WAYLAND_DISPLAY=tonaris-test
weston --backend=x11-backend.so --use-pixman --socket="$WAYLAND_DISPLAY" --width=1280 --height=800 --idle-time=0 &
compositor=$!
unset DISPLAY
for _ in {1..100}; do
    if [[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]; then break; fi
    sleep 0.1
done
[[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]
run "$binary"
run "$image" --appimage-extract-and-run
