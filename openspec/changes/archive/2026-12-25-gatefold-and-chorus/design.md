# Design

## Context

The web app already shares ordering with export, persists choices through the sync client and draws public pages on the server. An inspector resize must not change the grid card width.

## Goals / Non-Goals

Keep those paths. Make a list recognizable and give a single album room to breathe. Tonaris opens streaming services. It has no player or track catalogue.

## Decisions

Keep the existing layout as a fallback and add an optional Gatefold preference. Older clients can still read their two layout values. Keep the original snapshot and event shapes. The web app opts into the extra fields through `/v1/sync/full/bootstrap` and `/v1/sync/full/stream` with the same cursor. Use the same ordered album data and open actions as the collection. Use a bounded selector for large lists. Pick list artwork independently of the open album. Keep the public catalogue static and ship pre-rendered artwork so a first visit needs no external provider or account.

## Risks / Trade-offs

Covers may fail or lack readable colors. Retain the letter tile, dark scrims and neutral fallback. Check small phones, touch, arrow keys and reduced motion. Keep sorting and bulk editing available.
