// The workspace reads albums and list membership together. TanStack DB sends
// only the rows that changed, including optimistic writes and rollbacks (#573).
import type { SyncClient } from "@/client/sync/client";

import type { Album, Membership } from "@tonaris/domain";

type RowChange<T> = { type: "insert" | "update" | "delete"; value: T };
export function emptyAlbumIndex() {
  return {
    albumsById: new Map<string, Album>(),
    entriesByList: new Map<string, Membership[]>(),
    listsByAlbum: new Map<string, string[]>(),
    counts: new Map<string, number>(),
    unsorted: new Map<string, Album>(),
  };
}
type Index = ReturnType<typeof emptyAlbumIndex>;

/** Rebuild each changed group once, even when a share refresh replaces
 * every row. The previous snapshot and unrelated lists stay untouched. */
function updateGroups<T>(
  before: Map<string, T[]>,
  changes: readonly RowChange<Membership>[],
  groupOf: (m: Membership) => string,
  valueOf: (m: Membership) => T,
  keyOf: (value: T) => string,
  changed: (id: string, size: number) => void,
) {
  if (!changes.length) return before;
  const next = new Map(before);
  const groups = new Map<string, Map<string, T>>();
  for (const { type, value } of changes) {
    const id = groupOf(value);
    let group = groups.get(id);
    if (!group) {
      group = new Map(before.get(id)?.map((row) => [keyOf(row), row]));
      groups.set(id, group);
    }
    const row = valueOf(value);
    if (type === "delete") group.delete(keyOf(row));
    else group.set(keyOf(row), row);
  }
  for (const [id, group] of groups) {
    if (group.size) next.set(id, [...group.values()]);
    else next.delete(id);
    changed(id, group.size);
  }
  return next;
}

export function unsortedAlbumsInOrder(unsorted: ReadonlyMap<string, Album>) {
  // Reinserting a membership on rollback must keep the same default cover.
  return [...unsorted.values()].toSorted((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
}

export function updateAlbumIndex(
  before: Index,
  albums: readonly RowChange<Album>[],
  memberships: readonly RowChange<Membership>[],
) {
  const albumsById = albums.length ? new Map(before.albumsById) : before.albumsById;
  const counts = memberships.length ? new Map(before.counts) : before.counts;
  const entriesByList = updateGroups(
    before.entriesByList,
    memberships,
    (m) => m.listId,
    (m) => m,
    (m) => m.albumId,
    (id, count) => {
      if (count) counts.set(id, count);
      else counts.delete(id);
    },
  );
  const changedAlbums: string[] = [];
  const listsByAlbum = updateGroups(
    before.listsByAlbum,
    memberships,
    (m) => m.albumId,
    (m) => m.listId,
    (id) => id,
    (id) => changedAlbums.push(id),
  );
  let unsorted = before.unsorted;
  function syncUnsorted(id: string) {
    const album = listsByAlbum.has(id) ? undefined : albumsById.get(id);
    if (unsorted.get(id) === album) return;
    if (unsorted === before.unsorted) unsorted = new Map(unsorted);
    if (album) unsorted.set(id, album);
    else unsorted.delete(id);
  }
  for (const { type, value } of albums) {
    if (type === "delete") albumsById.delete(value.id);
    else albumsById.set(value.id, value);
    syncUnsorted(value.id);
  }
  for (const albumId of changedAlbums) syncUnsorted(albumId);
  return { albumsById, entriesByList, listsByAlbum, counts, unsorted };
}

/** One store per mounted client. Rebuild on resubscription, including after
 * Strict Mode has detached it. Each source may finish loading first. */
export function albumIndexStore(client: SyncClient | undefined) {
  let snapshot = { ...emptyAlbumIndex(), ready: false };
  return {
    getSnapshot: () => snapshot,
    subscribe: (notify: () => void) => {
      if (!client) return () => undefined;
      let starting = true;
      let index = emptyAlbumIndex();
      function publish() {
        if (!client || starting) return;
        snapshot = { ...index, ready: client.albums.isReady() && client.memberships.isReady() };
        notify();
      }
      const memberships = client.memberships.subscribeChanges(
        (rows) => {
          index = updateAlbumIndex(index, [], rows);
          publish();
        },
        { includeInitialState: true },
      );
      const albums = client.albums.subscribeChanges(
        (rows) => {
          index = updateAlbumIndex(index, rows, []);
          publish();
        },
        { includeInitialState: true },
      );
      const stopAlbums = client.albums.onFirstReady(publish);
      const stopMemberships = client.memberships.onFirstReady(publish);
      starting = false;
      publish();
      return () => {
        stopAlbums();
        stopMemberships();
        albums.unsubscribe();
        memberships.unsubscribe();
      };
    },
  };
}
