# Native desktop feasibility, 28 December 2026

**Decision (#720).** Use GPUI for the desktop shell. The same lockfile built on Apple Silicon and both Linux targets. Keep the two shared crates independent of the window system (TS-05). This probe displays one fictional album. It does not sign in or sync a collection.

## Reproduce the checks

Install Rust through rustup and install mise. Run `bun run check:desktop` at the repository root or use `mise run desktop-check`. Both check formatting, Clippy and tests for each Cargo root, then build the locked release binary and check the desktop dependency graph with cargo-deny 0.22.3. The app is private. License checks cover its dependencies. The lockfile contains no Ghostty or Zig dependency.

These probe commands describe the #720 revision. From #725, use [the desktop client commands](../../README.md#desktop-client) for sign-in and the offline demo.

At the #720 revision, run `mise run desktop-dev` to see Night Bus Hymns. Without a network connection it uses the public demo sleeve. To check a server, set `TONARIS_PROBE_COVER` to a complete signed `/img/{signature}/{encoded}` URL for the demo cover. The app checks `GET /v1/health` on that origin and decodes the response from the proxy. Use HTTPS or loopback HTTP. Pass `--smoke` to the binary to quit after drawing.

From `native/crates/tonaris-desktop`, run `cargo test --locked launch_external_links -- --ignored` only when ready to open a browser and Spotify. Normal checks never launch another app.

## What ran

- **macOS on Apple Silicon.** The release binary opened a Metal window with Inter Variable. I ran it with a local Tonaris test API and its normal artwork signer. The proxy's upstream fetch returned the repository's Night Bus Hymns WebP. The server recorded the fetch and the smoke run exited successfully. The client decodes JPEG and WebP, with a 5 MiB download cap and 4,096 pixels per side. I tested WebP.
- **Linux.** I linked the standalone executable with `cargo build --locked` and ran headless tests in Debian trixie containers on ARM64 and emulated x86_64. The build includes the Wayland and X11 backends. Headless results do not verify a Vulkan display, drivers or window decorations. Test those on both display servers before release (#736).
- **All three builds.** A GPUI test rendered both gpui-cn buttons and found each exactly once. A second test opened a temporary bundled SQLite database in WAL mode, wrote a row, reopened it and received one HTTP callback on an ephemeral IPv4 loopback port. A third checked the sleeve and invalid bytes. The callback carries no credentials. Production OAuth needs the state and PKCE checks in #722 and #725.
- **OS links.** On macOS, `open` launched the Tonaris page. No application on the test Mac handled `spotify:`. On Linux ARM64, `xdg-open` passed both `https://tonaris.app/` and `spotify:search:Sodium%20Choir` intact to a temporary recording handler. Opening a live Spotify client remains unverified.

## Build details

Rust 1.100.0 with rustfmt and Clippy, edition 2024, resolver 3. Direct versions are gpui-kit 0.8.1 with gpui-fast 0.1.12, gpui-cn 0.9.0, rusqlite 0.44.0 with bundled SQLite, reqwest 0.13.5 with rustls and gzip, tokio 1.55.0, image 0.25.10, serde_json 1.0.157, anyhow 1.0.105 and tempfile 3.27.0. The Inter Variable TTF and its OFL-1.1 notice come from the fonts directory in cosmic-text 0.19.0. GPUI registers the font from memory. The palette uses the web tokens converted with `packages/ui/src/styles/color.ts`.

Linux build packages on Debian were `build-essential ca-certificates cmake file libfontconfig1-dev libfreetype-dev libvulkan-dev libwayland-dev libx11-dev libx11-xcb-dev libxcb-xkb-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libssl-dev pkg-config`. Install `xdg-utils` for opening links.

| Host | First build of the dependency graph | Incremental build with the probe |
| --- | --- | --- |
| macOS arm64 | 101 s release, 58 s test | 8.06 s release, 25,248,256 bytes |
| Linux arm64 | 104 s test | 47.69 s standalone build |
| Linux x86_64 under emulation | 361 s test | 116 s standalone build |

These are single runs with concurrent work on the host. The release time excludes lockfile resolution and most crates were already downloaded on the Mac. Cargo reported a future compatibility warning in the transitive `block` 0.1.6 crate. Cargo-deny reported duplicate dependency versions and passed its advisory, source, ban and license checks.
