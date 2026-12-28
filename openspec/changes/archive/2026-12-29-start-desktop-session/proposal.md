# Proposal

## Why

The desktop client needs a way to open the right person's collection and an isolated collection to try without signing in (#725, FR-11.1, FR-11.14).

## What Changes

- Use the existing sign-in page in the system browser and keep the resulting grant in the OS credential store.
- Check compatibility and agreement before starting sync. Warn about outstanding changes before signing out.
- Bundle the Help collection and covers for an offline demo.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-app` gains startup checks, session recovery and demo mode.

## Impact

The Rust app uses the desktop client registered in #722 and the local store from #724. Tests exercise browser handoff with the local API. No new HTTP contract. No web Help page or picture changes (FR-16).
