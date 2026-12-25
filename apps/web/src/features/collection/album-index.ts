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

/** Copy a group at most once in a delivery. Untouched lists keep their
 * identities, and readers of the previous snapshot never see partial updates. */
function writable<T>(previous: Map<string, T[]>, next: Map<string, T[]>, id: string) {
  const group = next.get(id);
  if (group && group !== previous.get(id)) return group;
  const copy = group ? [...group] : [];
  next.set(id, copy);
  return copy;
}

export function updateAlbumIndex(
  before: Index,
  albums: readonly RowChange<Album>[],
  memberships: readonly RowChange<Membership>[],
) {
  const albumsById = albums.length ? new Map(before.albumsById) : before.albumsById;
  const entriesByList = memberships.length ? new Map(before.entriesByList) : before.entriesByList;
  const listsByAlbum = memberships.length ? new Map(before.listsByAlbum) : before.listsByAlbum;
  const counts = memberships.length ? new Map(before.counts) : before.counts;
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
  for (const { type, value } of memberships) {
    const { albumId, listId } = value;
    const entries = writable(before.entriesByList, entriesByList, listId);
    const lists = writable(before.listsByAlbum, listsByAlbum, albumId);
    // A membership's key is the pair. Initial deliveries consist entirely
    // of inserts, so building a wide list never searches earlier siblings.
    if (type === "insert") {
      entries.push(value);
      lists.push(listId);
    } else {
      const pos = entries.findIndex((entry) => entry.albumId === albumId);
      if (type === "delete") {
        if (pos >= 0) entries.splice(pos, 1);
        const at = lists.indexOf(listId);
        if (at >= 0) lists.splice(at, 1);
      } else if (pos >= 0) entries[pos] = value;
    }
    if (entries.length) counts.set(listId, entries.length);
    else {
      entriesByList.delete(listId);
      counts.delete(listId);
    }
    if (!lists.length) listsByAlbum.delete(albumId);
    syncUnsorted(albumId);
  }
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
