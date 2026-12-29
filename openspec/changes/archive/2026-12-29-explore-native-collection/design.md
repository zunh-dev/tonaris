## Context

DS-137 uses the same tree, shared lookup and search ranking as the web client.

## Goals / Non-Goals

Keep panning and search responsive at 10,000 containers and 50,000 albums. Exclude guest links without saved access.

## Decisions

Use the existing incremental name index. Draw sampled branch curves on a GPUI canvas with separate interactive labels. Keep folder focus and the camera with each navigation entry.

## Risks / Trade-offs

Late network responses can be stale. Discard them on query or access changes. Sampling can hide labels, so searching a subtree includes every visible branch.
