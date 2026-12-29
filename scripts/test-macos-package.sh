#!/usr/bin/env bash
# Exercise a fresh copy from a mounted DMG. Leave /Applications alone.
set -euo pipefail
image="${1:-$(dirname "$0")/../dist/desktop/Tonaris-darwin-arm64.dmg}"
work="$(mktemp -d)"
mounted=false
cleanup() {
    if [[ "$mounted" == true ]]; then hdiutil detach "$work/disk" || return; fi
    rm -rf -- "$work"
}
trap cleanup EXIT
mkdir "$work/disk"
hdiutil attach -nobrowse -readonly -mountpoint "$work/disk" "$image"
mounted=true
ditto "$work/disk/Tonaris.app" "$work/Tonaris.app"
codesign --verify --deep --strict "$work/Tonaris.app"
"$work/Tonaris.app/Contents/MacOS/Tonaris" --demo --smoke | tee "$work/smoke.log"
grep -q '^Collection ready in ' "$work/smoke.log"
