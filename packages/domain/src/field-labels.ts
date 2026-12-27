// Canonical human-readable names for every compare-and-set mutation field (DRIFT-122).
// Shared by conflict review (`apps/web`) and AI proposals (`proposals.ts`), and typed exhaustively against
// every mutation's `base` keys so adding a new field fails typecheck until it has a label.

import type { Mutation } from "./commands";

/** Every field name that can appear in any mutation's `base` (TS-21). */
export type BaseField = Mutation extends infer M
  ? M extends { base: infer B }
    ? Exclude<keyof B, number | symbol>
    : never
  : never;

export const mutationFieldLabels = {
  title: "Title",
  artistCredit: "Artist",
  releaseType: "Release type",
  isLive: "Live",
  originalYear: "Year",
  recordingYearStart: "Recorded from",
  recordingYearEnd: "Recorded until",
  artworkUrl: "Artwork",
  description: "Description",
  name: "Name",
  parentId: "Location",
  color: "Color",
  icon: "Icon",
  url: "Link",
  type: "Type",
  label: "Option name",
  value: "Value",
  sortMode: "Sort",
  sortDir: "Direction",
  grouped: "Grouping",
  layout: "Layout",
  gatefold: "Gatefold",
  headerAlbumId: "Header cover",
  headerPosition: "Header crop",
  headerQuiet: "Header color only",
  listSortMode: "Sort for lists",
  listSortDir: "Direction for lists",
  folderSortMode: "Sort for folders",
  folderSortDir: "Direction for folders",
  folderLayout: "Layout for folders",
  linkTarget: "Open links in",
  hiddenServices: "Streaming services",
  serviceOrder: "Order of streaming services",
} as const satisfies Record<BaseField, string>;
