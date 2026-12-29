## Why

#734 brings sharing into the native workspace. An owner needs to see who can view and edit. Collaborators need live updates without losing their personal arrangement.

## What Changes

Implement FR-07.1 through FR-07.24 and FR-11.3 using the existing invitation, link, People, sharing and collection APIs.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-app` adds the workflow in #734.

## Impact

Desktop, Rust contract bindings, sync and the disposable browser test change. The API advertises scoped deletion on the shared index. Optional arguments on album.delete and membership.add limit deletion to the open share and prove the last list removal for Undo. The database uses the existing mutation and change records. No web Help pages or pictures change.
