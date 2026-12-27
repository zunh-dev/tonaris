// Shared plan and handler types for resubmitting failed or conflicting writes (DS-80, DS-84, DRIFT-133).

import {
  containerOfView,
  type AccountDefaults,
  type Album,
  type AlbumImportArgs,
  type CaptureArgs,
  type Container,
  type CustomField,
  type FieldValue,
  type Membership,
  type ResubmittableMutation,
  type ServiceLink,
  type ViewPrefs,
} from "@tonaris/domain";

import type { SyncClient } from "./client";

/**
 * `sent`: the change went out as a new write. `unchanged`: the records already hold it, so nothing was sent.
 * `gone`: the record it changes no longer exists.
 */
export type Resubmitted = "sent" | "unchanged" | "gone";

export type Collections = Pick<
  SyncClient,
  | "albums"
  | "containers"
  | "memberships"
  | "links"
  | "fields"
  | "fieldValues"
  | "views"
  | "defaults"
  | "positions"
  | "arrange"
  | "captures"
  | "imports"
  | "trash"
  | "trashUnits"
>;

export type Call =
  | "album.insert"
  | "album.update"
  | "container.insert"
  | "container.update"
  | "entry.insert"
  | "entry.delete"
  | "link.insert"
  | "link.update"
  | "link.delete"
  | "field.insert"
  | "field.update"
  | "field.delete"
  | "value.insert"
  | "value.update"
  | "value.delete"
  | "view.insert"
  | "view.update"
  | "view.delete"
  | "defaults.update"
  | "order"
  | "capture"
  | "import"
  | "trash.delete"
  | "album.delete"
  | "trash.purge"
  | "trash.recover";

/** The collection calls that make the changes again, in the order of each call's first change. */
export function createPlan() {
  const order: Call[] = [];
  return {
    order,
    /** New albums, each with the list a share's new album is made for (DRIFT-045). */
    albumInserts: [] as { album: Album; listId: string | undefined }[],
    albumUpdates: new Map<string, Partial<Album>>(),
    containerInserts: [] as Container[],
    containerUpdates: new Map<string, Partial<Container>>(),
    entryInserts: [] as Membership[],
    entryDeletes: [] as string[],
    linkInserts: [] as ServiceLink[],
    linkUpdates: new Map<string, Partial<ServiceLink>>(),
    linkDeletes: [] as string[],
    fieldInserts: [] as CustomField[],
    fieldUpdates: new Map<string, Partial<CustomField>>(),
    /** Each removed option's confirmed scope hash (FR-03.17). */
    fieldConfirmed: {} as Record<string, string>,
    /** Fields to delete, each with its confirmed scope hash (FR-03.18). */
    fieldDeletes: {} as Record<string, string>,
    valueInserts: [] as FieldValue[],
    valueUpdates: new Map<string, Partial<FieldValue>>(),
    valueDeletes: [] as string[],
    viewInserts: [] as ViewPrefs[],
    viewUpdates: new Map<string, Partial<ViewPrefs>>(),
    viewDeletes: [] as string[],
    /** Each move made again: one transaction each, as each was one move. */
    orders: [] as { viewKey: string; keys: Map<string, string | null> }[],
    defaultsUpdate: {} as Partial<AccountDefaults>,
    /** Folders and lists to move to Trash again, and units to recover again (TON-55). */
    trashDeletes: [] as string[],
    albumDeletes: [] as string[],
    purges: [] as string[],
    trashRecoveries: [] as { unitId: string; parentId?: string | null; name?: string }[],
    /** Captures sent again: one request each, as they were (TON-45). */
    captures: [] as CaptureArgs[],
    /** Imports sent again, as they were: together in one request (FR-02.13). */
    imports: [] as AlbumImportArgs[],
    /** Notes that `call` is needed; answers `sent`. */
    needs(call: Call): "sent" {
      if (!order.includes(call)) order.push(call);
      return "sent";
    },
  };
}

export type Plan = ReturnType<typeof createPlan>;

export type { ResubmittableMutation };

/** Whether a view's record is gone: the root and Unsorted always exist. */
export function viewGone(containers: Collections["containers"], viewKey: string): boolean {
  const container = containerOfView(viewKey);
  return container !== undefined && !containers.has(container);
}
