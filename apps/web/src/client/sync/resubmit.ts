// Making a write's change again (DS-80, DS-84, DRIFT-133): dispatches across per-aggregate planners with
// compile-time exhaustiveness across every resubmittable mutation, then executes one call per collection and
// operation so dependencies travel in one batch (FR-13.4).

import { canResubmit, type Mutation } from "@tonaris/domain";

import type { NewAlbumMetadata } from "./albums";
import type { SyncClient } from "./client";
import type { FieldWriteMetadata } from "./fields";
import { isAlbumResubmitMutation, remakeAlbumMutation } from "./resubmit-albums";
import {
  isContainerAndViewResubmitMutation,
  remakeContainerAndViewMutation,
} from "./resubmit-containers";
import { isFieldResubmitMutation, remakeFieldMutation } from "./resubmit-fields";
import {
  createPlan,
  type Call,
  type Collections,
  type Plan,
  type Resubmitted,
} from "./resubmit-kit";
import { remakeTrashMutation } from "./resubmit-trash";
import type { SaveState } from "./save-states";
import { defaultsKey } from "./views";
import { sent } from "./writer";

export type { Resubmitted };

/** Makes `state`'s change again through its collection, and dismisses `state` unless the record is gone. */
export function resubmit(
  client: Collections & Pick<SyncClient, "states">,
  state: SaveState,
): Resubmitted {
  return resubmitAll(client, [state])[0] ?? "unchanged";
}

/**
 * Makes the changes of `states` again, in their order, with one collection call per collection and operation; each
 * one not gone is dismissed. Answers each one's result, in order.
 */
export function resubmitAll(
  client: Collections & Pick<SyncClient, "states">,
  states: readonly SaveState[],
): Resubmitted[] {
  const planned = createPlan();
  const results = states.map((state) => remake(client, state.mutation, planned));
  for (const call of planned.order) make(client, planned, call);
  for (const [index, state] of states.entries()) {
    if (results[index] !== "gone") client.states.dismiss(state.mutation.mutationId);
  }
  return results;
}

/** Adds `mutation`'s change to `planned`, unless the records already hold it or its record is gone. */
function remake(client: Collections, mutation: Mutation, planned: Plan): Resubmitted {
  if (!canResubmit(mutation)) return "unchanged";
  if (isAlbumResubmitMutation(mutation)) return remakeAlbumMutation(client, mutation, planned);
  if (isContainerAndViewResubmitMutation(mutation)) {
    return remakeContainerAndViewMutation(client, mutation, planned);
  }
  if (isFieldResubmitMutation(mutation)) return remakeFieldMutation(client, mutation, planned);
  return remakeTrashMutation(client, mutation, planned);
}

/** Sets each row's planned changes on its draft; the drafts come in the order of the keys. */
function applyTo<Row>(rows: Map<string, Partial<Row>>) {
  return (drafts: Row[]) => {
    for (const [index, changes] of [...rows.values()].entries()) {
      const draft = drafts[index];
      if (draft) Object.assign(draft, changes);
    }
  };
}

/** Makes one call: one transaction, so one batch when it holds several changes. */
function make(
  {
    albums,
    containers,
    memberships,
    links,
    fields,
    fieldValues,
    views,
    defaults,
    arrange,
    captures,
    imports,
    trash,
    trashUnits,
  }: Collections,
  planned: Plan,
  call: Call,
): void {
  switch (call) {
    case "album.insert": {
      // One insert per list, each naming its list as the form did.
      const byList = Map.groupBy(planned.albumInserts, ({ listId }) => listId);
      for (const [listId, inserts] of byList) {
        const made = inserts.map(({ album }) => album);
        sent(
          albums.insert(
            made,
            listId === undefined ? undefined : { metadata: { listId } satisfies NewAlbumMetadata },
          ),
        );
      }
      return;
    }
    case "album.update":
      return sent(albums.update([...planned.albumUpdates.keys()], applyTo(planned.albumUpdates)));
    case "container.insert":
      return sent(containers.insert(planned.containerInserts));
    case "container.update":
      return sent(
        containers.update([...planned.containerUpdates.keys()], applyTo(planned.containerUpdates)),
      );
    case "entry.insert":
      return sent(memberships.insert(planned.entryInserts));
    case "entry.delete":
      return sent(memberships.delete(planned.entryDeletes));
    case "link.insert":
      return sent(links.insert(planned.linkInserts));
    case "link.update":
      return sent(links.update([...planned.linkUpdates.keys()], applyTo(planned.linkUpdates)));
    case "link.delete":
      return sent(links.delete(planned.linkDeletes));
    case "field.insert":
      return sent(fields.insert(planned.fieldInserts));
    case "field.update": {
      const metadata = { confirmed: planned.fieldConfirmed } satisfies FieldWriteMetadata;
      return sent(
        fields.update(
          [...planned.fieldUpdates.keys()],
          { metadata },
          applyTo(planned.fieldUpdates),
        ),
      );
    }
    case "field.delete": {
      const metadata = { confirmed: planned.fieldDeletes } satisfies FieldWriteMetadata;
      return sent(fields.delete(Object.keys(planned.fieldDeletes), { metadata }));
    }
    case "value.insert":
      return sent(fieldValues.insert(planned.valueInserts));
    case "value.update":
      return sent(
        fieldValues.update([...planned.valueUpdates.keys()], applyTo(planned.valueUpdates)),
      );
    case "value.delete":
      return sent(fieldValues.delete(planned.valueDeletes));
    case "view.insert":
      return sent(views.insert(planned.viewInserts));
    case "view.update":
      return sent(views.update([...planned.viewUpdates.keys()], applyTo(planned.viewUpdates)));
    case "view.delete":
      return sent(views.delete(planned.viewDeletes));
    case "defaults.update":
      return sent(
        defaults.update(defaultsKey, (draft) => {
          Object.assign(draft, planned.defaultsUpdate);
        }),
      );
    case "order":
      for (const { viewKey, keys } of planned.orders) sent(arrange(viewKey, keys));
      return;
    case "capture":
      captures.send(planned.captures);
      return;
    case "import":
      imports.send(planned.imports);
      return;
    case "trash.delete":
      return sent(trash.deleteContainers(planned.trashDeletes).transaction);
    case "album.delete":
      for (const id of planned.albumDeletes) sent(trash.deleteAlbum(id).transaction);
      return;
    case "trash.purge":
      return sent(trash.purge(planned.purges).transaction);
    case "trash.recover":
      for (const { unitId, ...choice } of planned.trashRecoveries) {
        const rootId = trashUnits.get(unitId)?.rootId ?? unitId;
        sent(trash.recover({ unitId, rootId }, choice).transaction);
      }
      return;
    default:
      return call satisfies never;
  }
}
