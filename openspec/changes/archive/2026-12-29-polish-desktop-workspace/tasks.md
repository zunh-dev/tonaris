## 1. Desktop sidebar, icons and motion

- [x] 1.1 Add sidebar row menu, Color flyout, inline Rename, 700 ms tree type-ahead and collection context actions with GPUI tests (`desktop_row_hover`, `desktop_row_escape`, `desktop_collection_context`).
- [x] 1.2 Add genre icon browsing, sibling-usage hints, custom 24-unit desktop icon masks and rounded SVG expansion (`desktop-icons.tsx --check`, `icon_search`, `desktop_row_escape`).
- [x] 1.3 Add scoped pointer-driven transitions across desktop controls, panes, dialogs, reorders and undo notices respecting Reduce Motion (`desktop_pointer_motion`).

## 2. Sharing indicators, Trash filter, Activity popover and Preferences

- [x] 2.1 Resolve direct and inherited owner sharing indicators using the generated `Audience` wire type (`sharing_uses_direct_access_then_inherits_both_types`).
- [x] 2.2 Add in-memory Trash filtering and former-folder column, Activity popover over the current view, wide Keyboard Shortcuts and drag/Option+arrow service reordering (`trash_filter_limits_selection_and_keyboard_actions`, Activity and Preferences GPUI tests).
- [x] 2.3 Update PRD, design spec, desktop design spec and tech spec; confirmed no web Help pages or Help pictures change (FR-16).

## 3. Verification

- [x] 3.1 Run `bun run format`, `bun run check:desktop --debug-only` and repository checks (`format:check`, `lint`, `typecheck`, `check:workspace`, `check:refs`, `check:specs`).

## Workflow follow-up

- Sync the delta spec into `openspec/specs/desktop-app/spec.md` and archive `polish-desktop-workspace` as the PR's last commit.
