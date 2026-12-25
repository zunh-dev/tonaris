# Design

## Context

The export builder filters provider data and omits account and sharing data before rendering files.

## Goals / Non-Goals

Browse the saved collection offline. Editing and importing stay outside the viewer.

## Decisions

Embed the filtered data in one HTML document. A local script builds text nodes and lists results in pages. Separate files would require local file access between documents.

## Risks / Trade-offs

The archive grows. Use compact JSON in the viewer. Escape HTML delimiters, disallow external resources and test hostile titles and offline navigation in a real browser.
