// The albums collection: a TanStack DB collection over the snapshot and the stream (TS-24, snapshot.ts). Inserts
// and updates are optimistic, and each becomes one mutation envelope whose `base` is the record's value before the
// edit (TS-21). The artwork URL has its own mutation, `album.setArtwork` (TON-48): an album made with artwork sends
// it after `album.create`, in the same request.

import { albumFields, type Album, type Mutation } from "@tonaris/domain";

import type { SyncEngine } from "./engine";
import { snapshotCollection } from "./snapshot";
import type { Writer } from "./writer";
import { diffFields, envelope, pick } from "./writes";

/** The write that sets an album's artwork over `base`, the URL the client last saw (TON-48). */
const artworkWrite = (id: string, artworkUrl: string | null, base: string | null) =>
  envelope("album.setArtwork", { id, artworkUrl }, { artworkUrl: base });

/** The writes an edit makes: `album.update` for the fields it changed, and `album.setArtwork` for new artwork. */
function updatesOf(original: Album, changes: Partial<Album>, metadata: unknown): Mutation[] {
  // A new stream row can arrive while a person is still writing. Compare
  // against the description they began editing.
  const base =
    metadata &&
    typeof metadata === "object" &&
    "descriptionBase" in metadata &&
    (metadata.descriptionBase === null || typeof metadata.descriptionBase === "string")
      ? metadata.descriptionBase
      : (original.description ?? null);
  const update = diffFields(albumFields, original, changes);
  const description = changes.description;
  const artwork = changes.artworkUrl !== undefined && changes.artworkUrl !== original.artworkUrl;
  return [
    ...(update ? [envelope("album.update", { ...update.args, id: original.id }, update.base)] : []),
    ...(description !== undefined && description !== (original.description ?? null)
      ? [envelope("album.describe", { id: original.id, description }, { description: base })]
      : []),
    ...(artwork
      ? [artworkWrite(original.id, changes.artworkUrl ?? null, original.artworkUrl)]
      : []),
  ];
}

/**
 * An insert's metadata naming the list a new album is made for: in a share, it joins that list's owner's collection
 * (TON-191). It travels with the write, so a Retry after a reload makes it in the same collection (DRIFT-045).
 */
export type NewAlbumMetadata = { listId: string };

/** The list an insert's metadata names, if any. */
export function listOfInsert(metadata: unknown): string | undefined {
  if (typeof metadata !== "object" || metadata === null || !("listId" in metadata))
    return undefined;
  return typeof metadata.listId === "string" ? metadata.listId : undefined;
}

export function createAlbumCollection({ engine, writer }: { engine: SyncEngine; writer: Writer }) {
  return snapshotCollection({
    engine,
    id: "albums",
    entity: "album",
    rows: (snapshot) => snapshot.albums,
    getKey: (album) => album.id,
    handlers: {
      // `album.create` takes the album's own fields and ID, whatever else the draft carried.
      onInsert: ({ transaction }) =>
        writer.persistEach(transaction, ({ modified, metadata }) => {
          const listId = listOfInsert(metadata);
          return [
            envelope("album.create", {
              ...pick(modified, albumFields),
              id: modified.id,
              ...(listId === undefined ? {} : { listId }),
            }),
            ...(modified.description
              ? [
                  envelope(
                    "album.describe",
                    { id: modified.id, description: modified.description },
                    { description: null },
                  ),
                ]
              : []),
            ...(modified.artworkUrl ? [artworkWrite(modified.id, modified.artworkUrl, null)] : []),
          ];
        }),
      onUpdate: ({ transaction }) =>
        writer.persistEach(transaction, ({ original, changes, metadata }) =>
          updatesOf(original, changes, metadata),
        ),
    },
  });
}

export type AlbumCollection = ReturnType<typeof createAlbumCollection>;
