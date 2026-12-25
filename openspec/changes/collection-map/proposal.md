# Collection map

## Why

A deep folder can disappear inside a collapsed branch. A map gives people a way to see how their folders and lists fit together and open one directly (#685, FR-04.5).

## What Changes

- Open a radial map from the sidebar and the phone's Collection view.
- Trace a branch, zoom into a crowded area or find a name. Follow links to the existing views.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `views-and-ordering` gains a map of the owned collection.

## Impact

The web app uses its existing collection data. The API, database and sync protocol stay the same. Update Help in organize/folders-and-lists and phone/on-your-phone, add a map picture and refresh pictures of the sidebar's Collection row.
