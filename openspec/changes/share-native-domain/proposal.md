# Proposal

## Why

The desktop app needs the same collection rules as the browser while it is offline. Issue #723 covers FR-01, FR-02.6, FR-02.13, FR-03.5, FR-05, FR-09, FR-12 and FR-13.

## What Changes

- Give native clients typed API records, commands and outcomes and preserve data sent by newer servers.
- Share the examples that define order, grouping, search, hierarchy, links, validation and descriptions with the web client.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-app` applies Tonaris rules to local records and accepts additive API changes.

## Impact

The Rust workspace gains a client library and tests against the domain fixtures and OpenAPI. Server behavior stays in `packages/domain`. No Help steps, labels, keys, limits or pictures change (FR-16).
