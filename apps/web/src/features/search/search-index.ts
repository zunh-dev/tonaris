// Search over the owned collection on this device (FR-12.1, FR-12.4, FR-12.5; TS-50): folder and list names, album
// titles and artist credits, matched as `searchText` matches, in any Latin spelling (TON-201). The client holds only active content, so
// Trash is never searched, and Unsorted is. Results come in DS-75's groups, in the order the server gives too
// (`rankNames` and `rankAlbums`, X-02). Locations are worked out only for the results shown. Pure, so the rules are
// tested without a DOM; the shared parity fixture runs against it (TON-62).

import {
  defaultSearchLimit,
  latinKey,
  prepareAlbumSearch,
  rankNames,
  searchKey,
  searchText,
  type Album,
  type Container,
  type SearchText,
} from "@tonaris/domain";

import type { CollectionData } from "../collection/data";
import { ancestorsOf, type Tree } from "../collection/tree";

type ContainerEntry = { container: Container; text: SearchText };
type AlbumEntry = { album: Album; title: SearchText; artist: SearchText };

export type SearchIndex = {
  folders: ContainerEntry[];
  lists: ContainerEntry[];
  albums: ReturnType<typeof prepareAlbumSearch<AlbumEntry>>;
  tree: Tree;
  /** The lists each album is in, by ID; one no longer in the tree is skipped where it's read. */
  listsByAlbum: ReadonlyMap<string, readonly string[]>;
};

type AlbumTexts = { from: [string, string]; title: SearchText; artist: SearchText };

/** Album texts by row, with the text they came from, so a rebuild recomputes only the albums whose text changed. */
const albumTexts = new WeakMap<Album, AlbumTexts>();

function textsOf(album: Album): { title: SearchText; artist: SearchText } {
  let texts = albumTexts.get(album);
  if (texts?.from[0] !== album.title || texts.from[1] !== album.artistCredit) {
    texts = {
      from: [album.title, album.artistCredit],
      title: searchText(album.title),
      artist: searchText(album.artistCredit),
    };
    albumTexts.set(album, texts);
  }
  return { title: texts.title, artist: texts.artist };
}

export function buildSearchIndex({
  tree,
  albumsById,
  listsByAlbum,
}: Pick<CollectionData, "tree" | "albumsById" | "listsByAlbum">): SearchIndex {
  const folders: ContainerEntry[] = [];
  const lists: ContainerEntry[] = [];
  for (const container of tree.byId.values()) {
    (container.kind === "folder" ? folders : lists).push({
      container,
      text: searchText(container.name),
    });
  }
  const albums: AlbumEntry[] = [];
  for (const album of albumsById.values()) {
    const { title, artist } = textsOf(album);
    albums.push({ album, title, artist });
  }
  return {
    folders,
    lists,
    albums: prepareAlbumSearch(albums, (entry) => entry.album.id),
    tree,
    listsByAlbum,
  };
}

type Groups = { folders: Container[]; lists: Container[]; albums: Album[] };
type SearchResults = Groups & { totals: Record<keyof Groups, number> };
export const noResults: SearchResults = {
  folders: [],
  lists: [],
  albums: [],
  totals: { folders: 0, lists: 0, albums: 0 },
};

/** Pass the expanded groups to keep only the visible page of the others (DS-75). */
export function search(
  index: SearchIndex,
  query: string,
  expanded?: ReadonlySet<string>,
): SearchResults {
  const key = latinKey(query);
  if (!key) return noResults;
  const limit = (group: keyof Groups) =>
    expanded && !expanded.has(group) ? defaultSearchLimit : Infinity;
  const containers = (group: "folders" | "lists") =>
    rankNames(
      index[group],
      key,
      (e) => e.text,
      (e) => e.container.id,
      limit(group),
    );
  const folders = containers("folders"),
    lists = containers("lists");
  const albums = index.albums(key, limit("albums"));
  return {
    folders: folders.items.map((e) => e.container),
    lists: lists.items.map((e) => e.container),
    albums: albums.items.map((e) => e.album),
    totals: { folders: folders.total, lists: lists.total, albums: albums.total },
  };
}

const separator = " › ";

/** Bytewise, as search keys are compared everywhere (TS-12). */
const byKey = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

const pathOf = (tree: Tree, container: Container) =>
  [...ancestorsOf(tree, container.id), container].map(({ name }) => name).join(separator);

/** Where a folder or list is (DS-75): the folders above it, or "Collection" at the top. */
export function containerLocation(tree: Tree, container: Container): string {
  return (
    ancestorsOf(tree, container.id)
      .map(({ name }) => name)
      .join(separator) || "Collection"
  );
}

/**
 * Where an album is, and where it opens (decided with the creator, 28 October 2026): the alphabetically first path
 * of its lists, with how many others it is in, or Unsorted when it is in none.
 */
export type AlbumPlace = { listId: string | undefined; path: string; others: number };

export function albumPlace(index: SearchIndex, albumId: string): AlbumPlace {
  const paths: { listId: string; path: string; key: string }[] = [];
  for (const listId of index.listsByAlbum.get(albumId) ?? []) {
    const list = index.tree.byId.get(listId);
    if (!list) continue;
    const path = pathOf(index.tree, list);
    paths.push({ listId, path, key: searchKey(path) });
  }
  paths.sort((a, b) => byKey(a.key, b.key) || byKey(a.listId, b.listId));
  const [first] = paths;
  if (!first) return { listId: undefined, path: "Unsorted", others: 0 };
  return { listId: first.listId, path: first.path, others: paths.length - 1 };
}
