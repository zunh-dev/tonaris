## Context

The first desktop session already supplies a live or sample snapshot. DS-130 through DS-133 set the proportions and behavior.

## Goals / Non-Goals

Give every location a stable route and keep navigation usable during updates. An initial Add albums form exercises the destination selected by navigation. Later changes fill in recovery, collection views, editors and sharing actions.

## Decisions

- Build the tree from snapshot data outside GPUI rendering. Keep one flat set of visible row identities and ask GPUI for the viewport only. Recursive widget creation for the entire tree would make each scroll depend on collection size.
- Reuse the web glyph components at build time. Bundle the resulting SVG masks and use the same test for generated asset drift as for the welcome screen.
- Keep ordinary window geometry per installation and server, and tree state per account. A demo never opens an account database.
- Fetch shared outlines from the authorized index, including each available root and its own symbols. Return only colors and icons set inside the share. Keep the optional fields absent after revocation. Drop them on disconnect. Keep the system toolbar and native app menu behavior where the platform supplies it.

## Risks / Trade-offs

A saved display can disappear. Center the window on a remaining display if the old titlebar would be unreachable. Shared items can disappear between visits. Recheck before restoring a path.
