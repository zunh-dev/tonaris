# Folders first on the map

## Context

The map already computes positions from the owned tree and projects links on the visible canvas. The workspace stores local choices by account.

## Goals / Non-Goals

Leave space for folder names while preserving the option to see every list. The sidebar, lists themselves and shared content keep their existing behavior.

## Decisions

- Use the existing switch and device storage on desktop and phone. Show folders alone on first use.
- Omit lists before dividing the circle into branches. Still count them for the totals and each folder. Use the visible hierarchy for name lookup.
- Fit the new layout after switching. Keep the existing camera when returning to the same map with Back.

## Risks / Trade-offs

A person with only lists would see an unexplained empty map. Keep the switch available and explain how to reveal the lists. Keep storage failures harmless.
