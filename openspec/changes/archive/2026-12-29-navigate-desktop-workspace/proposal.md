# Proposal

## Why

After signing in, people need to find their own and shared lists, keep a place in a deep collection and return to it later (#726, FR-01.1, FR-01.2, FR-01.3, FR-01.19, FR-01.20, FR-11.14).

## What Changes

- Open the approved desktop workspace with a pinned toolbar, profile and resizable navigation tree.
- Keep the current row distinct from keyboard focus. Use Tonaris type, drawings and inherited colors.
- Save the window and tree on the device. Restore the last accessible view.

## Capabilities

### New Capabilities

### Modified Capabilities

- `desktop-app` gains navigation, device preferences and the native window.

## Impact

The Rust client reads its local copy and the shared index, invitations and approvals. The index adds optional color and icon fields for available roots and descendants so the tree can show their symbols in one read. The desktop asset check uses the web icon source. No web Help steps or pictures change.
