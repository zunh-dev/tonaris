## Why

In #645, opening an album in View moves whole columns of albums into new rows. In Gatefold the pointer skews the cover. Both effects make it harder to keep a place in the list.

## What Changes

- Reuse the wide right column in View, including the list statistics, decade jumps and last album (FR-04.4).
- Restrict editing controls to Edit (FR-04.2).
- Keep Gatefold artwork flat under the pointer (FR-04.3).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `app-shell` keeps the column in both modes.
- `views-and-ordering` shows list details in View and keeps the artwork still on hover.

## Impact

Update Help's `organize/viewing-and-editing` and `browse/album-panel`. Refresh the affected pictures of lists, view options and the album panel (FR-16). The change uses existing collection data and needs no API changes.
