// Resubmit planners for albums, streaming links, and list memberships (DRIFT-133).

import { albumFields, membershipKey, serviceLinkKey } from "@tonaris/domain";

import type { Collections, Plan, ResubmittableMutation, Resubmitted } from "./resubmit-kit";
import { diffFields } from "./writes";

export type AlbumResubmitMutation = Extract<
  ResubmittableMutation,
  { name: `album.${string}` | `link.${string}` | `membership.${string}` }
>;

export function isAlbumResubmitMutation(
  mutation: ResubmittableMutation,
): mutation is AlbumResubmitMutation {
  return (
    mutation.name.startsWith("album.") ||
    mutation.name.startsWith("link.") ||
    mutation.name.startsWith("membership.")
  );
}

export function remakeAlbumMutation(
  { albums, links, memberships }: Collections,
  mutation: AlbumResubmitMutation,
  planned: Plan,
): Resubmitted {
  switch (mutation.name) {
    case "album.create": {
      if (albums.has(mutation.args.id)) return "unchanged";
      const { listId, ...album } = mutation.args;
      planned.albumInserts.push({ album: { ...album, artworkUrl: null }, listId });
      return planned.needs("album.insert");
    }
    case "album.describe": {
      const { id, description } = mutation.args;
      const current = albums.get(id);
      if (!current) return "gone";
      if ((current.description ?? null) === description) return "unchanged";
      planned.albumUpdates.set(id, { ...planned.albumUpdates.get(id), description });
      return planned.needs("album.update");
    }
    case "album.setArtwork": {
      const { id, artworkUrl } = mutation.args;
      const current = albums.get(id);
      if (!current) return "gone";
      if (current.artworkUrl === artworkUrl) return "unchanged";
      planned.albumUpdates.set(id, { ...planned.albumUpdates.get(id), artworkUrl });
      return planned.needs("album.update");
    }
    case "album.update": {
      const { id, ...attempted } = mutation.args;
      const current = albums.get(id);
      if (!current) return "gone";
      const changes = diffFields(albumFields, current, attempted)?.args;
      if (!changes) return "unchanged";
      planned.albumUpdates.set(id, { ...planned.albumUpdates.get(id), ...changes });
      return planned.needs("album.update");
    }
    case "album.capture": {
      if (albums.has(mutation.args.albumId)) return "unchanged";
      planned.captures.push(mutation.args);
      return planned.needs("capture");
    }
    case "album.import": {
      if (albums.has(mutation.args.albumId)) return "unchanged";
      planned.imports.push(mutation.args);
      return planned.needs("import");
    }
    case "album.delete": {
      if (!albums.has(mutation.args.id)) return "unchanged";
      planned.albumDeletes.push(mutation.args.id);
      return planned.needs("album.delete");
    }
    case "link.set": {
      const { albumId, service, url } = mutation.args;
      if (!albums.has(albumId)) return "gone";
      const key = serviceLinkKey(albumId, service);
      const current = links.get(key);
      if (current?.url === url) return "unchanged";
      if (!current) {
        planned.linkInserts.push({ albumId, service, url });
        return planned.needs("link.insert");
      }
      planned.linkUpdates.set(key, { url });
      return planned.needs("link.update");
    }
    case "link.remove": {
      const { albumId, service } = mutation.args;
      if (!albums.has(albumId)) return "gone";
      const key = serviceLinkKey(albumId, service);
      if (!links.get(key)) return "unchanged";
      planned.linkDeletes.push(key);
      return planned.needs("link.delete");
    }
    case "membership.add": {
      const { listId, albumId } = mutation.args;
      const key = membershipKey(listId, albumId);
      if (memberships.has(key)) return "unchanged";
      planned.entryInserts.push({ listId, albumId, addedAt: new Date().toISOString() });
      return planned.needs("entry.insert");
    }
    case "membership.remove": {
      const { listId, albumId } = mutation.args;
      const key = membershipKey(listId, albumId);
      if (!memberships.has(key)) return "unchanged";
      planned.entryDeletes.push(key);
      return planned.needs("entry.delete");
    }
    default:
      return mutation satisfies never;
  }
}
