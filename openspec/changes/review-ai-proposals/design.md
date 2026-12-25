# Design

## Context

Direct MCP writes use the same commands as the app. Approval links authorize specific gated writes.

## Goals / Non-Goals

Allow owners to choose ordinary edits without changing direct tools or extending approval authority.

## Decisions

Persist a grant-bound batch with server-generated IDs and immutable bases. Restrict its schema to edits of owned records. Use a single database transaction for decision and outcomes so a lost response is safe to retry. Exclude network-dependent changes to bound lock duration.

## Risks / Trade-offs

The collection can change during review. Compare saved fields again, report conflicts and skip dependent edits. Revoking the grant removes the proposal.
