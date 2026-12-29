## Context

The native workspace already edits albums and stores commands locally. Capture can require a decision after a restart.

## Goals / Non-Goals

Use the existing wire commands and server matching. Leave provider credentials and metadata retrieval on the server.

## Decisions

Reuse the inspector controls. Validate before queuing. Replace a pending decision atomically in its original report with a fresh mutation ID.

## Risks / Trade-offs

Avoid duplicate submissions by checking the stored state in the same transaction. Keep a draft when local validation fails.
