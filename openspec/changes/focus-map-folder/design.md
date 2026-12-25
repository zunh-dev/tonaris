# Navigate within the map

## Context

The client already has the person's ordered collection and a camera for each history entry.

## Goals / Non-Goals

Keep the map open while exploring folders. Preserve list navigation and the usual folder page. Keep all changes local to the web client.

## Decisions

- Store the focused folder ID in the map URL. Resolve the path and children from the active owned tree on every change.
- Use the existing layout for the selected subtree. Count its descendants and show lists automatically only when a focused folder has lists and no folders.
- Move the selected folder to the center, spread its children and fade the previous branches. Restore the earlier camera on Back. Skip motion when requested.

## Risks / Trade-offs

A moved or deleted folder can invalidate a saved path. Derive the path from the tree and fall back to the whole map when a folder no longer exists.
