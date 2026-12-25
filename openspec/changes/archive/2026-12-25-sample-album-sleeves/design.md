# Design

## Context

The three overlapping sleeves used the same 320 px thumbnails as the grid. A single cover in that stack can occupy more than 430 physical pixels. The old artwork also added heavy grain.

## Goals / Non-Goals

Keep the sample collection fictional and varied. Keep artist metadata and account data separate. Leave member artwork unchanged.

## Decisions

- Use original illustrations and photographs inspired by different eras. Use the same sleeve for an album across lists.
- Export both sizes directly from the source. Keep a compact thumbnail for quick browsing and a larger WebP for the stack, Gatefold and sign-in. Use separate wide crops for panoramic headers.
- Give the new collection its own asset paths so returning browsers can distinguish it from the previous set.

## Risks / Trade-offs

High-density images cost more to transfer. Warm only thumbnails and panoramas when the demo loads. Check decoded images and requests in a high-density browser.
