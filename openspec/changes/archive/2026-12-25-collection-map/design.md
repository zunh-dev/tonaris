# Collection map

## Context

The sidebar already orders the active tree, including collapsed folders. Lists and folders have routes, icons and colors. The workspace renders in the browser.

## Goals / Non-Goals

Show the shape of the collection and give each destination a direct link. Keep editing in the ordinary views. Leave other people's shares, album details and taste analysis outside the map.

## Decisions

- Divide a ring around the avatar into sectors in tree order. Give large subtrees extra space. The layout stays still when the pointer moves.
- Draw curves with SVG. Place ordinary links above them so keyboard, touch and browser navigation work together.
- Separate tree layout from projection. Zoom changes spacing while text and tap targets stay legible. Skip overlapping labels and let people find any item by name.

## Risks / Trade-offs

Long names and wide trees can crowd the overview. Give nearer levels priority, show paths on focus and offer a way to fit the whole map again. Test deep and wide trees as well as a phone screen.
