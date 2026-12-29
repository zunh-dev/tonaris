## Why

Desktop tree navigation, icon picking, Trash filtering, Activity status and streaming-service ordering trailed the web app, and desktop controls lacked short pointer transitions (#766).

## What Changes

Implement FR-01.3, FR-01.12, FR-01.19, FR-01.20, FR-06.6, FR-07.1, FR-09.3 and FR-11.13 refinements in the desktop workspace, along with DS-131 pointer-driven transitions and custom desktop icon masks.

- Add the sidebar row menu (ellipsis trigger, right-click and Shift+F10) with inline Rename, Color flyout, quick Icon picker and row-scoped container commands, plus 700 ms multi-character tree type-ahead.
- Add genre browsing, sibling-usage badges and custom 24-unit desktop icon masks for the 120 container icons and desktop controls.
- Show direct and inherited people and link sharing indicators in the owner tree and collection, add an in-memory Trash name filter and former-folder column, open Activity as a compact popover over the current view, add drag and Option/Alt+arrow service reordering in Preferences, widen Keyboard Shortcuts, and add pointer-driven control transitions respecting Reduce Motion.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-app`: adds sidebar row commands, genre icon browsing, Trash filtering, owner sharing indicators, Activity popover and desktop pointer motion (#766).

## Impact

Native crates (`tonaris-core` and `tonaris-desktop`), `apps/web/scripts/desktop-icons.tsx`, `apps/web/scripts/native-tables.ts`, `docs/product-requirements.md`, `docs/design-spec.md`, `docs/desktop-design.md` and `docs/tech-spec.md`. No web Help pages or pictures change (FR-16, TON-316).
