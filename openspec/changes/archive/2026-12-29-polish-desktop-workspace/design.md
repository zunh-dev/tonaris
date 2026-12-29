## Context

See `proposal.md` for motivation. The desktop shell already loads the owned collection, inbox, sharing dialogs, Trash view and icon guide through `tonaris-core` and `tonaris-sync`.

## Goals / Non-Goals

**Goals:**
- Bring desktop tree menus, genre icon browsing, Trash filtering, sharing indicators, Activity status and service reordering into parity with the web app.
- Add scoped pointer-driven transitions that stop scheduling frames once settled and disable immediately under Reduce Motion or keyboard input.
- Reuse existing API endpoints (`GET /v1/sharing` via generated `Audience`) and mutation commands without changing `/v1` or web behavior.

**Non-Goals:**
- Changing server permissions, retention rules or `/v1` contracts.
- Rewriting the web app's icon source (`container-drawings.ts`).

## Decisions

- **Presentation-only pane motion:** Keep sidebar and inspector transition progress in `panes.rs` without persisting intermediate widths or delaying focus and route updates.
- **Row-scoped actions:** Anchor `tree_menu.rs` to the invoked row (or pointer position in grid/list views) and target that row ID directly so the open collection page stays undisturbed.
- **Single `Audience` wire type:** Reuse `tonaris_sync::core::wire::Audience` for `GET /v1/sharing` in both inbox badge resolution and Settings profile views.
- **Custom 24-unit desktop icon masks:** Compile `native/crates/tonaris-desktop/assets/icon-paths.txt` into `icons.txt` via `apps/web/scripts/desktop-icons.tsx`, rounding computed arc coordinates to avoid floating-point noise.
- **Genre browse keyboard handling:** Handle Escape and arrow keys inside `picker.rs` whenever genre browsing is open, even after Tab moves focus onto a shelf button.

## Risks / Trade-offs

- Desktop icon paths (`icon-paths.txt`) now evolve separately from web `container-drawings.ts`, mitigated by validating the exact shared `containerIcons` name set in `desktop-icons.tsx --check`.
- Large Trash lists filter synchronously in memory on the UI thread; keep the filter scoped to Trash unit names and clear hidden selections on filter change.
