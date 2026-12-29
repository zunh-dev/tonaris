# Shared by the two desktop packaging scripts. Keep the Cargo version as the single source.
root="$(cd "$(dirname "$0")/.." && pwd)"
package="$root/native/crates/tonaris-desktop"
output="${1:-$root/dist/desktop}"
mkdir -p "$output"
output="$(cd "$output" && pwd)"
work="$(mktemp -d "${TMPDIR:-/tmp}/tonaris-package.XXXXXXXX")"
trap 'rm -rf -- "$work"' EXIT
(
    cd "$package"
    cargo build --locked --release --target-dir "$package/target"
)
binary="$package/target/release/tonaris-desktop"
version="$("$binary" --version)"
[[ "$version" =~ ^tonaris-desktop\ ([0-9]+\.[0-9]+\.[0-9]+)$ ]] || {
    echo "Expected a release version, got $version" >&2
    exit 1
}
version="${BASH_REMATCH[1]}"
icon="$root/apps/web/public/favicon.svg"
# Both fonts, the SVGs and the demo sleeves are compiled into the executable.
notices() {
    mkdir -p "$1"
    install -m 644 "$package/assets/fonts/Inter-LICENSE" "$package/assets/fonts/LICENSE-JetBrainsMono.txt" \
        "$package/assets/LICENSE-Lucide.txt" "$1/"
}
