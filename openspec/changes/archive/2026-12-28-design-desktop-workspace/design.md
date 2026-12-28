# Design

## Context

The web app already defines album identity, permissions and personal display choices. GPUI gives the native window control over focus, menus and scrolling. It also makes the app responsible for contrast after color conversion. The spike in #720 established the font and rendering path.

## Goals / Non-Goals

Keep the artwork and typography familiar, give inspection a stable place and keep all actions reachable by keyboard. The design covers macOS and Linux. It leaves the web layout, authorization and sync contracts intact. Later issues build the screens.

## Decisions

1. Compare Panorama, Library table and Cover focus on one page using the same albums. Panorama gives lists an identity. The table shows more metadata and Cover focus gives one record room. The creator approved all three with a shared toolbar, the full web tree and neutral selection. Keep the row edges plain. Changing mode keeps the layout.
2. Reserve the right column on wide editable lists to prevent cover tiles from reflowing. Overlay it below 1100 logical pixels so compact windows still fit a useful grid.
3. Map web colors to native theme roles once. Recheck the rounded colors, including hover and selection. Use neutral labels with colored status symbols where a colored label would fail.
4. Give each overlay a return target. A global listener for single keys would steal text input, so the active focus context decides which actions run.

## Risks / Trade-offs

- A palette above a field can interrupt a draft. Restore the insertion point and selection when the palette closes.
- A narrow tree can run out of room for labels. Limit visual indentation and provide a complete path.
- A mockup cannot verify real fonts, platform chrome or keyboard dispatch. The implementation issues cover headless tests and native runs.
