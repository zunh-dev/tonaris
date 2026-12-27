// Web adapter for `@tonaris/domain`'s album-list import format (FR-02.13, TS-137, DRIFT-126).
// Binds `@tonaris/providers/links`'s `parseLink` so all schema and validation rules live in `packages/domain`.

import {
  albumCategories,
  albumListSchema,
  isAlbumListText,
  readAlbumList as parseAlbumList,
  type AlbumListRead,
  type ImportAlbum,
} from "@tonaris/domain";
import { parseLink } from "@tonaris/providers/links";

export { albumCategories, albumListSchema, isAlbumListText, type AlbumListRead, type ImportAlbum };

export function readAlbumList(text: string): AlbumListRead {
  return parseAlbumList(text, parseLink);
}
