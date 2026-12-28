## Context

The shell shows a subset of a snapshot and reads demo covers. Sorting a partial list gives incorrect results.

## Goals / Non-Goals

Browse complete personal views and preserve the tree, history and inspector. Album editing and shared content management follow separately.

## Decisions

Read and order a snapshot once per revision or route. Build only visible GPUI rows. Keep image decoding off the UI thread and bound the decoded cache separately from the disk cache. Use the same key planner for pointer and keyboard moves. Project grouped targets into the full sequence. Keep header draft values and their original fields together.

## Risks / Trade-offs

A response can arrive after navigation. Key data by the view and snapshot and art by the source. Exercise the live API, headless behavior and a large collection before shipping.
