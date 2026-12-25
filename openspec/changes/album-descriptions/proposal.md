# Proposal

## Why

A collector wants to explain why an album matters once, even when it belongs to several lists (#661, FR-03.5).

## What Changes

Show a description in the album panel. Let owners and editors write, revise or clear it in Edit or through a Manage collection connection. Tell them who can read it before they save.

## Capabilities

### New Capabilities

### Modified Capabilities

- `album-records` gains a description that follows the album across all lists and Unsorted.

## Impact

Add a nullable album column and a mutation with a base value. Carry descriptions through sync, shared reads, copies, exports and MCP. Update Help pages `browse/album-panel`, `add-albums/fix-details`, `share/editing-a-share` and `agents/what-agents-do`. Check the pictures `browse-album-panel` and `add-albums-panel-editing` (FR-16).
