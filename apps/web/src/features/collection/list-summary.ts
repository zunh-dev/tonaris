import { sortYear, type Album, type ServiceLink } from "@tonaris/domain";

export const gapLabels = { artwork: "Artwork", link: "Link" };
export type Gap = keyof typeof gapLabels;
export const gaps = ["artwork", "link"] as const satisfies readonly Gap[];

/** Preserve display order within the queues and for the first album in each decade. */
export function listSummary<
  T extends Pick<
    Album,
    "id" | "originalYear" | "recordingYearStart" | "recordingYearEnd" | "isLive" | "artworkUrl"
  >,
>(albums: readonly T[], links: ReadonlyMap<string, readonly ServiceLink[]>) {
  const missing: Record<Gap, T[]> = { artwork: [], link: [] };
  const decades = new Map<number, { start: number; firstId: string; count: number }>();
  let live = 0;
  let first = Infinity;
  let last = -Infinity;
  for (const album of albums) {
    if (album.isLive) live++;
    if (!album.artworkUrl) missing.artwork.push(album);
    if (!links.get(album.id)?.length) missing.link.push(album);
    const year = sortYear(album);
    if (year === null) continue;
    first = Math.min(first, year);
    last = Math.max(last, year);
    const start = Math.floor(year / 10) * 10;
    const decade = decades.get(start);
    if (decade) decade.count++;
    else decades.set(start, { start, firstId: album.id, count: 1 });
  }
  const years = !decades.size ? "—" : first === last ? String(first) : `${first}–${last}`;
  return {
    total: albums.length,
    live,
    years,
    missing,
    decades: [...decades.values()].toSorted((a, b) => a.start - b.start),
  };
}
