# Design

## Context

The desktop and future mobile clients need one implementation of TS-20 to TS-28. Owned data works offline. Access to shared data can end at any time.

## Goals / Non-Goals

Keep storage, synchronization, queued requests, recovery and signed artwork independent of the window. Sign-in, credential storage and rendering have separate issues.

## Decisions

- Scope SQLite and cache directories by server and account. Use SQLite WAL so a reader can keep an immutable view as the writer commits the next one. Publish a snapshot through a watch channel after each commit.
- Stream bootstrap rows in one transaction. Batch replay and commit rows with the cursor. Roll back on malformed input. On reset replace the copy and preserve outstanding work.
- Persist pending edits separately from server values. Use one clock for both queues. Capture waits for earlier main requests, then runs independently. Wait for the stream position before dropping a confirmed edit.
- Give each shared root its own queue. On a fresh read use its role and the owner's write count. Hide the share while access is uncertain.
- Fetch compressed artwork only from the API proxy. Coordinate simultaneous requests and evict least recently used files.

## Risks / Trade-offs

A snapshot held too long keeps the WAL alive. Readers should release older versions as updates arrive. Exercise late and repeated answers, restart, revoked access, bad cursors and a large collection in tests.
