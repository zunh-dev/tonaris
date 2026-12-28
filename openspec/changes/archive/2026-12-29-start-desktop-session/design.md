# Design

## Context

The API issues rotating grants to the public desktop client. The shared sync crate knows about bearer requests and local storage. GPUI runs on the main thread.

## Goals / Non-Goals

Implement the welcome and return flow from DS-132 and a backend that later workspace views can observe. Keep sign-in in the browser. The workspace shell follows in #726.

## Decisions

- Listen only on the IPv4 loopback interface on a port the OS assigns. Check the callback target and state before exchanging a code. Show safe error text even when the network library includes the URL in an error.
- Keep a single credential entry per origin in Keychain or Secret Service. Serialize refresh and sign-out. Replace the rotating pair together and allow one retry after a refused access token.
- Check compatibility and the account before enabling the live backend. An offline return may use a previously admitted owned copy. Check again before connecting.
- Keep GPUI separate from a Tokio worker. Both implementations publish snapshots. A memory database lets the demo reuse the same indexes and optimistic edits. Bundle the existing demo artwork at build time.

## Risks / Trade-offs

A locked keyring prevents sign-in. Show a recovery action and keep secrets out of fallback storage. A failed revoke while offline leaves the remote grant to expire. Tell the person if revocation could not be confirmed.
