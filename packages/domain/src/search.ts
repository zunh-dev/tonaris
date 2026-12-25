// Search results as the app and the server order them (FR-12.4, FR-12.5, X-02; TS-50), and the API's answer. One
// ranking for both, so the same query lists the same things in the same order wherever it runs: names that start
// with the query, then those with a word that does, then any other match, each tier by search key, then ID (decided
// with the creator, 28 October 2026). An album ranks by the better of its title and its artist, ties going by
// title, then artist. Names match in any of their Latin spellings (TON-201) and tie by their `latinKey`.

import { albumFieldsSchema } from "./albums";
import { containerKinds } from "./containers";
import { searchTier, type SearchText, type SearchTier } from "./normalize";
import { byBytes } from "./order";
import { z } from "./zod";

type Match<T> = { entry: T; tier: SearchTier; key: string; artist: string; id: string };

function compare<T>(a: Match<T>, b: Match<T>) {
  return (
    a.tier - b.tier || byBytes(a.key, b.key) || byBytes(a.artist, b.artist) || byBytes(a.id, b.id)
  );
}

/** Count every match. For a short page, only keep records that can still appear
 * on it. Expanded groups sort once instead of maintaining a large sorted array. */
function ranking<T>(limit: number) {
  const kept: Match<T>[] = [];
  let total = 0;
  const bounded = limit <= maxSearchLimit;
  return {
    add(match: Match<T>) {
      total++;
      if (!bounded) {
        kept.push(match);
        return;
      }
      if (limit === 0) return;
      const last = kept.at(-1);
      if (last && kept.length === limit && compare(match, last) >= 0) return;
      let at = kept.length;
      while (at > 0) {
        const prev = kept[at - 1];
        if (!prev || compare(match, prev) >= 0) break;
        at--;
      }
      kept.splice(at, 0, match);
      if (kept.length > limit) kept.pop();
    },
    page() {
      if (!bounded) kept.sort(compare);
      return { total, items: kept.slice(0, limit).map((match) => match.entry) };
    },
  };
}

/** The entries whose name matches a query's Latin key, best first. */
export function rankNames<T>(
  entries: Iterable<T>,
  queryKey: string,
  textOf: (entry: T) => SearchText,
  idOf: (entry: T) => string,
  limit = Infinity,
) {
  const matches = ranking<T>(limit);
  for (const entry of entries) {
    const text = textOf(entry);
    const tier = searchTier(queryKey, text);
    if (tier !== undefined)
      matches.add({ entry, key: text.key, artist: "", id: idOf(entry), tier });
  }
  return matches.page();
}

/** The albums whose title or artist matches a query's Latin key, best first. */
export function rankAlbums<T>(
  entries: Iterable<T>,
  queryKey: string,
  textsOf: (entry: T) => { title: SearchText; artist: SearchText },
  idOf: (entry: T) => string,
  limit = Infinity,
) {
  const matches = ranking<T>(limit);
  for (const entry of entries) {
    const { title, artist } = textsOf(entry);
    const byTitle = searchTier(queryKey, title);
    const byArtist = byTitle === 0 ? undefined : searchTier(queryKey, artist);
    const tier =
      byTitle === undefined || (byArtist !== undefined && byArtist < byTitle) ? byArtist : byTitle;
    if (tier !== undefined)
      matches.add({ entry, key: title.key, artist: artist.key, id: idOf(entry), tier });
  }
  return matches.page();
}

// One bit per Latin letter. The filter can rule out a missing letter without
// touching the album. Order, repeats and non-Latin characters still go through
// the ordinary matcher. Every alternate spelling contributes its letters.
function mask(key: string) {
  let bits = 0;
  for (let i = 0; i < key.length; i++) {
    const bit = key.charCodeAt(i) - 97;
    if (bit >= 0 && bit < 26) bits |= 1 << bit;
  }
  return bits;
}
function letters(text: SearchText) {
  if (!text.letters) return mask(text.key);
  let bits = 0;
  for (const choices of text.letters) for (const choice of choices) bits |= mask(choice);
  return bits;
}

type IndexedAlbum = { title: SearchText; artist: SearchText };

/** Reuse the same filter while typing. A single Latin letter is special:
 * its bit gives the exact count. When enough titles or artists start with
 * it, no word or substring match can appear on the first page. */
export function prepareAlbumSearch<T extends IndexedAlbum>(
  albums: readonly T[],
  idOf: (entry: T) => string,
) {
  const titles = new Uint32Array(albums.length);
  const artists = new Uint32Array(albums.length);
  const starts = new Uint32Array(albums.length);
  albums.forEach(({ title, artist }, i) => {
    titles[i] = letters(title);
    artists[i] = letters(artist);
    // Check all ambiguous spellings with searchTier, including alternative initials.
    starts[i] =
      title.letters || artist.letters
        ? 0x3ffffff
        : mask(title.key.charAt(0)) | mask(artist.key.charAt(0));
  });
  const rank = (rows: readonly T[], key: string, limit: number) =>
    rankAlbums(rows, key, (entry) => entry, idOf, limit);
  return (key: string, limit: number) => {
    const bits = mask(key);
    if (!bits || limit > maxSearchLimit) return rank(albums, key, limit);
    const candidates: T[] = [];
    let total = 0;
    const single = key.length === 1;
    for (let i = 0; i < albums.length; i++) {
      if (((titles[i] ?? 0) & bits) !== bits && ((artists[i] ?? 0) & bits) !== bits) continue;
      total++;
      if (single && ((starts[i] ?? 0) & bits) === 0) continue;
      const entry = albums[i];
      if (entry) candidates.push(entry);
    }
    if (!single) return rank(candidates, key, limit);
    const prefixes = ranking<T>(limit);
    for (const entry of candidates) {
      if (searchTier(key, entry.title) === 0 || searchTier(key, entry.artist) === 0)
        prefixes.add({
          entry,
          key: entry.title.key,
          artist: entry.artist.key,
          id: idOf(entry),
          tier: 0,
        });
    }
    const page = prefixes.page();
    return page.total >= limit || page.total === total
      ? { total, items: page.items }
      : rank(albums, key, limit);
  };
}

/** How many results a group gives unless asked for more (DS-75). */
export const defaultSearchLimit = 8;
export const maxSearchLimit = 100;

/** Characters in a search query, in the app and through MCP (TS-50). */
export const maxSearchQueryLength = 200;

const locationSchema = z.array(z.string()).meta({
  description:
    "Where it is: the names from the top of the collection down to the folder or list holding it. Empty for the top level.",
});

export const searchContainerSchema = z.object({
  id: z.uuid(),
  kind: z.enum(containerKinds),
  name: z.string(),
  parentId: z.uuid().nullable(),
  location: locationSchema,
});
export type SearchContainer = z.infer<typeof searchContainerSchema>;

export const searchAlbumSchema = albumFieldsSchema.extend({
  id: z.uuid(),
  lists: z.array(z.object({ id: z.uuid(), location: locationSchema })).meta({
    description:
      "The active lists it is in, each located down to the list itself, ordered by that path. Empty means Unsorted.",
  }),
});
export type SearchAlbum = z.infer<typeof searchAlbumSchema>;

const groupOf = <T extends z.ZodType>(item: T) =>
  z.object({
    total: z.int().min(0).meta({ description: "How many match in all." }),
    items: z.array(item).meta({ description: "The best matches, at most `limit`." }),
  });

const ownerSchema = z
  .object({ id: z.uuid(), displayName: z.string().nullable() })
  .meta({ description: "Whose it is." });
const rootIdSchema = z.uuid().meta({
  description:
    "The shared folder or list it's reached through, where its location starts: the highest one the caller can see.",
});

export const sharedSearchContainerSchema = searchContainerSchema.extend({
  parentId: z
    .uuid()
    .nullable()
    .meta({ description: "Its folder, if the caller can see it; else null." }),
  location: locationSchema.meta({
    description:
      "Where it is, from its shared root down to the folder holding it; never a folder the caller can't see. Empty for the root.",
  }),
  rootId: rootIdSchema,
  owner: ownerSchema,
});
export type SharedSearchContainer = z.infer<typeof sharedSearchContainerSchema>;

export const sharedSearchAlbumSchema = searchAlbumSchema.extend({
  owner: ownerSchema,
  lists: z.array(z.object({ id: z.uuid(), location: locationSchema, rootId: rootIdSchema })).meta({
    description:
      "The shared lists it is in that the caller can see, each located from its shared root down to the list, ordered by that path.",
  }),
});
export type SharedSearchAlbum = z.infer<typeof sharedSearchAlbumSchema>;

export const searchResultsSchema = z
  .object({
    folders: groupOf(searchContainerSchema),
    lists: groupOf(searchContainerSchema),
    albums: groupOf(searchAlbumSchema),
    shared: z
      .object({
        folders: groupOf(sharedSearchContainerSchema),
        lists: groupOf(sharedSearchContainerSchema),
        albums: groupOf(sharedSearchAlbumSchema),
      })
      .meta({
        description:
          "What others share with the caller, through accepted invitations and links saved to Shared with me, matched and ordered the same way (FR-12.3).",
      }),
  })
  .meta({
    description:
      "The caller's active folders, lists and albums matching the query by name, title or artist, ignoring case and accents and in any common Latin spelling, best first, then what's shared with them (FR-12, TS-50).",
  });
export type SearchResults = z.infer<typeof searchResultsSchema>;
