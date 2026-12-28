# Proposal

## Why

The native client needs to show the owned collection on launch and keep edits across restarts and dropped connections (#724, FR-09.1 to FR-09.4, FR-13.2 to FR-13.5).

## What Changes

- Keep a local copy and resume the change stream at its saved position.
- Show edits immediately. Save the original requests and keep unanswered writes, conflicts and failures until the person can resolve them.
- Keep shared edits separate and check access on reconnect.
- Cache signed artwork within a size limit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-app` gains local persistence, live updates and durable recovery.

## Impact

The Rust sync crate uses SQLite, Tokio and reqwest. It speaks the existing API. Tests use an isolated API and the shared sync trace. No web Help pages or pictures change.
