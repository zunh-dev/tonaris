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
