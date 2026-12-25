## Context

The inspector currently changes the available width on every open and close.

## Goals / Non-Goals

Keep editable lists stable. Retain the current phone sheet, narrow overlay and browsing layouts.

## Decisions

Use the existing resizable inspector slot. Share the list's current data, artwork editor and current ordering. Keep the metadata controls above the optional chart. Reuse the album editors and command checks.

## Risks / Trade-offs

The grid has fewer columns in Edit mode. Test the first and later rows and confirm that browsing regains the width.
