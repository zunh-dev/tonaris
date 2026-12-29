## Context

DS-139 uses the existing sidebar and inspector. The sync engine already understands these commands.

## Goals / Non-Goals

Keep the web hierarchy and reuse its sharing and recovery contracts. Leave changes to permissions and retention out of scope.

## Decisions

Use the Rust tree, icon guide and generated envelopes. Keep recovery choices explicit and refetch sharing for the selected location. Use one unit ID per deletion and keep it through recovery.

## Risks / Trade-offs

Other sessions can rename a sibling or remove a parent after a local check. Let the server ask again. Preserve unresolved prompts and report partial results.
