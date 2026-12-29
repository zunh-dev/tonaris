## Context

Settings currently contains an account shortcut and custom fields. The sidebar has approval counts and a role check for Admin.

## Goals / Non-Goals

Keep Settings in the workspace with one scrolling section. Use existing authorization and account rules. Browser passkey registration keeps the correct origin.

## Decisions

Keep sync writes separate from online account operations. Show explicit review before irreversible actions. Save the export beside the destination and replace it only when complete.

## Risks / Trade-offs

Deletion ends the current session. Follow progress with the returned token independently of the collection stream. Avoid replaying an uncertain administrative action.
