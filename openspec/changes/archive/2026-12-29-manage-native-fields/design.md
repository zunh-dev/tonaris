## Context

DS-142 and TS-14 use counts and confirmation scopes from the authenticated API.

## Goals / Non-Goals

Reuse the manual-add editors and keep user-defined fields separate from built-in album metadata. No changes to the protocol.

## Decisions

Bind the value editor to the original album, field and base value. Fetch the latest removal scope before confirmation. Keep owner definitions out of viewer pages. Use the existing command queue for edits.

## Risks / Trade-offs

Concurrent use or rename can invalidate a scope. Show the refusal and require a fresh preview even after reconnect.
