# Collection history

## Context

The owner already has a serialized stream and 30 days of retention.

## Goals / Non-Goals

Owners can inspect changes and reverse safe ones. A full backup and restoration are outside this change.

## Decisions

Store versioned, allowlisted edit data beside the change. This keeps pruning and deletion together and avoids copying the whole collection daily. Use a snapshot for yesterday's tree and counts. Check the original sequence again under the write lock and issue fresh ordinary commands for undo. Avoid restoring old snapshots because that would overwrite unrelated edits.

## Risks / Trade-offs

A newer write to the same target can prevent undo even when values happen to match again. Explain this. Moves and memberships that could affect access stay unavailable. Records before rollout can leave gaps.
