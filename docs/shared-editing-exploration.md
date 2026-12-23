# Shared editing: exploration

Migrated from Linear document `Shared editing: exploration` (historical exploration notes from 10 November 2026; shared editing shipped in milestone [Shared editing](https://github.com/zunh-dev/tonaris/milestone/14)).

Notes from the creator's exploration session on 10 November 2026. They explain the decisions in the project description and what the code looks like today. The issues hold the work.

## Why

The creator shared a genre list with a family member and found that the family member had no way to add to it. Sharing is read-only by design: the PRD lists "Collaborative editing by other users" as a first-version exclusion (section 2.6, FR-07.1). Notion, the PRD's model for sharing, has Can view and Can edit, and this project follows that.

## The model

```
 The owner's collection
 +-----------------------------------------------+
 |  Metal/          <-- invited: Anna, Can edit;  Ben, Can view
 |    Doom          <-- inherits: Anna edits, Ben views
 |    Thrash        <-- inherits
 |  Private/        <-- neither sees anything here
 +-----------------------------------------------+
        ^
        |  Anna's changes land HERE, in the owner's collection:
        |  the owner's limits, Trash, album records and export
        |
 Anna's app: Shared with me > Metal (editable)
```

* A role per invitation: one person on one folder or list. The same share can have editors and viewers.
* Through folders, the higher role wins.
* Links are view-only. Only invitations, tied to an account and revocable, give edit rights.
* Only the owner shares.

## What belongs to the whole account

These were the tricky parts, and each got a decision:

| What | Why it's tricky | Decision |
| -- | -- | -- |
| Album records | One record per album, used by every list it's in (FR-01.6). An editor's change shows in the owner's private lists too. | Editors change everything on an album. Delete takes it out of the share only, and it goes to Trash only if no list outside the share holds it. |
| Custom fields | Account-wide. Viewers see only used fields (FR-07.12). An editor can't rate an album if "Rating" is hidden. | Editors see all fields and set values. Managing fields stays with the owner. |
| Trash | One per account, holding private deletions too. | Editors get the immediate Undo, then only the owner restores. |
| Manual order | A viewer's arrangement is their own (FR-05.2). | It stays their own for editors too. |
| Move previews | They name who gains or loses access (DS-69). | Editors' previews name no people. |
| The top of the share | Moving or deleting it ends the share. | Editors rename, describe and color it only. |
| Limits | Per account (FR-15). | The owner's, except the hourly limit on adding albums by link, which counts against the editor. |

## The code today

* **Authorization is in one place.** `authorizeWrite` (`packages/domain/src/policies.ts`) allows a write only when the actor is the owner. `actingOwner` (`packages/domain/src/command-kit.ts`) returns the principal's own user ID. Editors break the assumption that the account acted for is the account owning the data. The owner has to come from the target instead.
* **Read access through sharing** is resolved by recursive CTEs in `packages/db/src/access.ts` (`readableContainers`, `canReadContainer`). A domain mirror, held equal by property tests, lives in `packages/domain/src/sharing.ts`. The effective edit role follows the same pattern.
* **Grants** (`share_grants` in `packages/db/src/schema/sharing.ts`) have a container, a grantee and a status, but no role.
* **Sync:** `packages/db/src/sync.ts` runs each mutation under `lockAccount` for the acting account and appends to that account's `change_log`. Editors' writes must lock and log the owner's account. Then the owner's devices update as they already do, and the share's viewers get `shared-invalidate` (TS-23).
* **The shared view** (`apps/web/src/features/sharing/shared-view.tsx`) is a read-only snapshot from `GET /v1/shared/{id}`, read again after each invalidation. The owner's editing tools are built on the person's own synced store, which 39 files read through `useCollectionData`. This is the largest part of the work, so the spike ([#471 (TON-187)](https://github.com/zunh-dev/tonaris/issues/471)) decides the approach first.
* **MCP write tools** (`apps/api/src/mcp/write-tools.ts`) wrap the app's commands as batches, so they get editor rules from the commands. A batch must act on one owner's collection.

## Risks

* **Privilege escalation.** This is the first time one person writes to another's collection. A command that misses its "inside the share" check lets an editor change private content. Every command gets editor tests, and [#477 (TON-193)](https://github.com/zunh-dev/tonaris/issues/477) reviews all paths.
* **Leaks to editors.** Refusals, move previews and capture's "already in" hints could reveal private lists or other people. They answer as if nothing exists outside the share.
* **Restores.** A backup restored after a role was lowered could bring edit rights back. A lowered role goes into the revocation ledger (TS-113).
* **Sync scope.** If the editor's view becomes a synced store, content moving into or out of the share needs care. The spike weighs a simple reset (reading the share again) against per-entity changes.

## Later

* "Added by …" on what editors add.
* A Trash for the share.
* Adding albums from an editor's own collection into a share.
