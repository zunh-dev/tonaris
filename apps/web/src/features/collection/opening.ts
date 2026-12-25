// A read-only view of the first snapshot while the client installs its stores.
// Never put a slice in the collections, outbox, search index or saved copy.
import {
  entryOrder,
  presentationOf,
  sections,
  sortAlbums,
  sortContainers,
  unsortedOrder,
  type Bootstrap,
  type Album,
} from "@tonaris/domain";

type Row = {
  album?: Album;
  id: string;
  title: string;
  subtitle: string;
  kind: "folder" | "list" | "album";
};
export type Opening = { path: string; title: string; rows: Row[] };
const limit = 32;

function row(album: Album): Row {
  return {
    kind: "album",
    id: album.id,
    title: album.title,
    subtitle: album.artistCredit,
    album,
  };
}

export function openingFrom(
  snapshot: Bootstrap,
  path: string,
  collapsed?: (viewKey: string) => ReadonlySet<string>,
): Opening | undefined {
  const { containers, albums, memberships, views, positions, defaults } = snapshot;
  const [prefix, id, tail] = path.split("/").slice(1);
  if (tail) return undefined;
  if (prefix === "a") {
    const album = albums.find((item) => item.id === id);
    return album ? { path, title: album.title, rows: [row(album)] } : undefined;
  }
  const root = path === "/c";
  const unsorted = path === "/unsorted";
  const group = prefix === "l" || prefix === "f" ? containers.find((c) => c.id === id) : undefined;
  if (!root && !unsorted && !group) return undefined;
  const key = group?.id ?? (root ? "root" : "unsorted");
  const prefs = views.find((item) => item.viewKey === key);
  const keys = new Map(positions.filter((p) => p.viewKey === key).map((p) => [p.itemId, p.key]));
  if (root || group?.kind === "folder") {
    const children = containers.filter((c) => c.parentId === (group?.id ?? null));
    const view = presentationOf("containers", prefs, defaults);
    const sorted = sortContainers(children, { mode: view.sortMode, dir: view.sortDir }, keys);
    return {
      path,
      title: group?.name ?? "Collection",
      rows: sorted.slice(0, limit).map((c) => ({
        id: c.id,
        title: c.name,
        subtitle: c.kind === "folder" ? "Folder" : "List",
        kind: c.kind,
      })),
    };
  }
  const entries = unsorted ? memberships : memberships.filter((m) => m.listId === id);
  const included = new Set(entries.map((m) => m.albumId));
  const selected = albums.filter((a) => included.has(a.id) !== unsorted);
  const byId = new Map(selected.map((a) => [a.id, a]));
  const fallback = unsorted
    ? selected.toSorted(unsortedOrder)
    : entries.toSorted(entryOrder).flatMap((m) => byId.get(m.albumId) ?? []);
  const view = presentationOf("albums", prefs, defaults);
  const sorted = sortAlbums(fallback, { mode: view.sortMode, dir: view.sortDir }, keys);
  const hidden = collapsed?.(key);
  const first = sections(sorted, view.grouped)
    .filter((section) => !section.group || !hidden?.has(section.group))
    .flatMap((section) => section.albums.slice(0, limit))
    .slice(0, limit);
  return { path, title: group?.name ?? "Unsorted", rows: first.map(row) };
}
