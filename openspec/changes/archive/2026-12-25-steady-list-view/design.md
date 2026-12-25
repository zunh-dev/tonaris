## Context

The shell currently looks up a wide list only while editing. As a result, opening an album in View takes space from the grid.

## Goals / Non-Goals

Keep Grid, Rows and Gatefold in place on wide lists. Preserve the existing overlay and phone sheet below 1100 px and the layout of other pages.

## Decisions

Resolve the wide list independent of mode. Use the same column, stored width and display order for both modes. Keep list fields, review actions and personal artwork choices in Edit. Show the list summary when leaving review. Use an edge highlight on Gatefold hover and retain keyboard focus and the existing ambient color.

## Risks / Trade-offs

Wide lists fit fewer albums per row before a selection. Check the rightmost card, a long list, the minimum width and resizing. Make sure a hidden editor still blocks leaving Edit when its value is invalid.
