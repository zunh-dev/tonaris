#!/usr/bin/env bash
# Require all five installers and list them in the same order on every platform.
set -euo pipefail
cd "${1:-$(dirname "$0")/../dist/desktop}"
archives=(Tonaris-darwin-arm64.dmg Tonaris-linux-{amd64,arm64}.{AppImage,deb})
for file in "${archives[@]}"; do [[ -s "$file" ]] || { echo "Missing $file" >&2; exit 1; }; done
shasum -a 256 "${archives[@]}" > checksums.txt
shasum -a 256 -c checksums.txt
