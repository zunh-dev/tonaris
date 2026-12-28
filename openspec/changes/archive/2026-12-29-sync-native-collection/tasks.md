# Tasks

## 1. Collection

- [x] 1.1 Store an atomic, versioned SQLite copy per account and publish indexed snapshots. Test restart, preference order and copy removal.
- [x] 1.2 Implement bootstrap and replay, resets, elsewhere markers, sign-out and reconnection. Run the portable trace and test gaps.

## 2. Writes and shares

- [x] 2.1 Store optimistic changes and both queues. Test capture ordering, dependencies, chunking, delay and retries.
- [x] 2.2 Resolve outcomes at their saved position and persist reports, conflicts and failures. Test recovery with fresh values.
- [x] 2.3 Track shared edits separately and test a change in access and a missing share.

## 3. Verification

- [x] 3.1 Cache signed artwork and test concurrent requests and eviction.
- [x] 3.2 Run conformance tests against the test API and benchmark a 50,000-album collection.
- [x] 3.3 Record the implementation and measurements and run the desktop checks.
