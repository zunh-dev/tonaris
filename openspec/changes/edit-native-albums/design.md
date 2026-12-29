## Context

The shell reserves a panel and tracks list selection. The web client saves one command per changed group of fields.

## Goals / Non-Goals

Support personal album edits and explicit service choices. Reuse shared validation and the sync queue. Field definitions and managing shares follow separately.

## Decisions

Hold immutable starting records with the input entities. Send a metadata patch, independent description and artwork commands, and one change per membership or link. Keep list statistics derived from the current ordered snapshot. Use the existing authenticated client to search and the artwork cache to decode signed candidates. Open parsed destinations through the OS.

## Risks / Trade-offs

A search can outlive an editor. Discard its task when the album changes. Keep invalid drafts available until corrected or discarded. Show a web fallback only for the same service and release.
