#!/usr/bin/env bash
# Usage: scripts/package-macos-dmg.sh [output directory]
set -euo pipefail
[[ "$(uname -s)-$(uname -m)" == Darwin-arm64 ]] || { echo "Use an Apple Silicon Mac." >&2; exit 1; }
source "$(dirname "$0")/desktop-build.sh"
[[ "$(lipo -archs "$binary")" == arm64 ]]
app="$work/stage/Tonaris.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources" "$work/Tonaris.iconset"
swift -module-cache-path "$work/swift" "$root/scripts/desktop-icon.swift" "$icon" "$work/Tonaris.iconset"
iconutil -c icns "$work/Tonaris.iconset" -o "$contents/Resources/Tonaris.icns"
notices "$contents/Resources/Licenses"
install -m 755 "$binary" "$contents/MacOS/Tonaris"
cat > "$contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Tonaris</string>
  <key>CFBundleIdentifier</key><string>dev.zunh.tonaris</string>
  <key>CFBundleExecutable</key><string>Tonaris</string>
  <key>CFBundleIconFile</key><string>Tonaris.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
plutil -lint "$contents/Info.plist"
identity="${TONARIS_SIGN_IDENTITY:--}"
profile="${TONARIS_NOTARY_PROFILE:-}"
if [[ "$identity" == "-" ]]; then
    [[ -z "$profile" ]] || { echo "Notarization requires a Developer ID signing identity." >&2; exit 1; }
    codesign --force --sign - "$app"
else
    codesign --force --options runtime --timestamp --sign "$identity" "$app"
fi
codesign --verify --deep --strict "$app"
[[ "$("$contents/MacOS/Tonaris" --version)" == "tonaris-desktop $version" ]]
ln -s /Applications "$work/stage/Applications"
dmg="$work/Tonaris-darwin-arm64.dmg"
hdiutil create -quiet -volname Tonaris -srcfolder "$work/stage" -format UDZO "$dmg"
if [[ "$identity" != "-" ]]; then
    codesign --timestamp --sign "$identity" "$dmg"
    if [[ -n "$profile" ]]; then
        xcrun notarytool submit "$dmg" --keychain-profile "$profile" --wait
        xcrun stapler staple "$dmg"
        xcrun stapler validate "$dmg"
    fi
fi
hdiutil verify -quiet "$dmg"
mv "$dmg" "$output/"
echo "Packaged Tonaris $version for Apple Silicon in $output"
