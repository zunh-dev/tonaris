# Collection history

## Why

After a batch of edits, a collector needs to see how the collection was organized and undo just the mistakes. Issue #664 adds FR-09.6.

## What Changes

Show recent changes and yesterday's organization. Let the owner undo selected edits that still apply.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sync-and-conflicts` adds owner history and guarded undo.

## Impact

Add three signed-in API routes, private change log columns and a web page. Update Help account/export and its account-data picture.
