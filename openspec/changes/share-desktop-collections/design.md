## Context

The desktop already has a personal sidebar, a single authorized share session and separate save queues.

## Goals / Non-Goals

Reuse list, folder and album controls. Keep administration and personal settings with their owners. No new sharing policy or endpoints.

## Decisions

Read sharing details online. Reuse the mutation ID after an uncertain answer. Keep personal order in the account store and direct edits to the active share. Recheck access after every change.

## Risks / Trade-offs

Losing access can leave stale data on screen. Clear active content, close related dialogs and retain only the user’s input under the existing sync rules.
