# Design

## Context

Native clients must read the same API as the web app, including while upgrading at different times. The domain package remains authoritative for business rules.

## Goals / Non-Goals

Provide a pure Rust library for local browsing and command construction. Keep network traffic, persistent storage, UI, permissions and command execution outside it.

## Decisions

- Derive wire records from the committed OpenAPI document. Give the client typed arguments and base values and keep unknown changes and error detail intact.
- Use the shared Unicode data and spelling tables for matching. Check result order, display groups, links and fallback order against the web fixtures.
- Generate identifiers on the client and compare manual positions by their ASCII bytes. Check generated values with property tests.
- Keep collection operations independent of the window so phone clients can use them later.

## Risks / Trade-offs

The API can grow without a desktop release. Tests exercise unfamiliar tags and fields alongside the current contract. Rust and TypeScript use different string lengths and normalization libraries, so the shared test vectors include non-Latin text.
