## Context

The native outbox already holds attempts and replies. The API owns history and undo checks.

## Goals / Non-Goals

Make failures recoverable on desktop. Keep the existing API and web behavior.

## Decisions

Use a pinned collection snapshot for Activity and compare again in the write transaction. Keep an unanswered undo request ID for retry.

## Risks / Trade-offs

Disconnects can make outcomes uncertain. Retry only after checking saved state or with the same request ID.
