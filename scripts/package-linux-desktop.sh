#!/usr/bin/env bash
# Usage: scripts/package-linux-desktop.sh [output directory]. Build on the target architecture.
set -euo pipefail
export LC_ALL=C
[[ $(uname -s) == Linux ]] || { echo "Use a Linux builder." >&2; exit 1; }
case "$(uname -m)" in
    x86_64)
        arch=amd64
        tool_sha=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
        runtime_sha=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
        ;;
    aarch64)
        arch=arm64
        tool_sha=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
        runtime_sha=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
        ;;
    *) echo "Use an amd64 or arm64 builder." >&2; exit 1 ;;
esac
source "$(dirname "$0")/desktop-build.sh"
[[ "$(dpkg --print-architecture)" == "$arch" ]]
needed="$(readelf --version-info "$binary" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)"
dpkg --compare-versions "${needed#GLIBC_}" le 2.39 || {
    echo "$binary requires $needed. Use an Ubuntu 24.04 builder." >&2
    exit 1
}
echo "Highest glibc requirement is $needed"
id=dev.zunh.tonaris
desktop="$package/assets/$id.desktop"
desktop-file-validate "$desktop"
prefix="Tonaris-linux-$arch"
stage="$work/package"
install -d -m755 "$stage/DEBIAN"
install -Dm755 "$binary" "$stage/usr/bin/tonaris-desktop"
install -Dm644 "$desktop" "$stage/usr/share/applications/$id.desktop"
install -Dm644 "$icon" "$stage/usr/share/icons/hicolor/scalable/apps/$id.svg"
notices "$stage/usr/share/doc/tonaris-desktop"
cat > "$stage/DEBIAN/control" <<EOF
Package: tonaris-desktop
Version: $version
Section: sound
Priority: optional
Architecture: $arch
Installed-Size: $(du -sk "$stage/usr" | cut -f1)
Maintainer: Tonaris <dev@tonaris.app>
Homepage: https://tonaris.app
Depends: libc6 (>= 2.39), libgcc-s1, libfontconfig1, libfreetype6, libxkbcommon0, libxkbcommon-x11-0, libxcb1, libx11-6, libwayland-client0, libvulkan1, xdg-utils
Recommends: gnome-keyring | org.freedesktop.secrets, xdg-desktop-portal, fonts-noto-core
Description: Personal album collection
 Organize your albums in folders and lists. Browse downloaded collections
 offline and synchronize changes with Tonaris.
EOF
dpkg-deb --build --root-owner-group "$stage" "$work/$prefix.deb"
dpkg-deb --info "$work/$prefix.deb"
dpkg-deb -x "$work/$prefix.deb" "$work/check"
cmp "$work/check/usr/bin/tonaris-desktop" "$binary"

# Pin the runtime inside the AppImage as well as the tool that builds it.
cache="${XDG_CACHE_HOME:-$HOME/.cache}/tonaris-packaging"
mkdir -p "$cache"
fetch() {
    local url="$1" sha="$2" dest="$3"
    if ! printf '%s  %s\n' "$sha" "$dest" | sha256sum --check --status 2>/dev/null; then
        curl --proto '=https' -fLsS --retry 3 "$url" -o "$work/download"
        printf '%s  %s\n' "$sha" "$work/download" | sha256sum --check
        install -m755 "$work/download" "$dest"
    fi
}
ARCH="$(uname -m)"
export ARCH
tool="$cache/appimagetool-1.9.1-$ARCH"
runtime="$cache/runtime-20251108-$ARCH"
fetch "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-$ARCH.AppImage" "$tool_sha" "$tool"
fetch "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-$ARCH" "$runtime_sha" "$runtime"
dir="$work/Tonaris.AppDir"
mkdir "$dir"
mv "$stage/usr" "$dir/usr"
cp "$desktop" "$dir/$id.desktop"
cp "$icon" "$dir/$id.svg"
ln -s "$id.svg" "$dir/.DirIcon"
ln -s usr/bin/tonaris-desktop "$dir/AppRun"
image="$work/$prefix.AppImage"
"$tool" --appimage-extract-and-run --runtime-file "$runtime" --no-appstream "$dir" "$image"
chmod 755 "$image"
[[ "$("$image" --appimage-extract-and-run --version)" == "tonaris-desktop $version" ]]
mv "$work/$prefix.deb" "$image" "$output/"
echo "Packaged Tonaris $version for Linux $arch in $output"
