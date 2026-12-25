# Design

## Context

The persistent list panel already hosts the album inspector. A separate panel for list descriptions takes its place. An album can also appear in Unsorted, in several shares, or on a phone.

## Goals / Non-Goals

Give each album one description wherever people read its details. Keep private custom fields, search and the public profile unchanged.

## Decisions

- Store the text on the album. Membership records disappear when an album goes to Unsorted.
- Use the existing Markdown renderer and 2,000-character limit. Embed the editor in the inspector so the album remains in view. Hide empty text in View.
- Compare only the saved description in `album.describe`. Carry the original base through the optimistic edit. Other metadata can change independently.
- Keep both earlier bootstrap and stream pairs closed. The new `/sync/details` pair includes the description at the same cursor. The signed-in and guest snapshots use `/details` with the same access checks and invalidation streams.
- Treat missing text in old records as empty. Keep the new field optional on the wire and in version 1 exports.

## Risks / Trade-offs

A reader may reach the album from another list. Explain visibility beside the field. Apply sharing checks to the album and treat every description as untrusted text. A stale base produces a conflict instead of replacing another person's changes.
