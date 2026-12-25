import { expect, test } from "bun:test";

import { uuidv7, type Album } from "@tonaris/domain";

import { emptyAlbumIndex, updateAlbumIndex } from "./album-index";

const album: Album = {
  id: uuidv7(),
  title: "Midnight",
  artistCredit: "Sky",
  originalYear: 1991,
  releaseType: "album",
  isLive: false,
  recordingYearStart: null,
  recordingYearEnd: null,
  artworkUrl: null,
};
const other: Album = { ...album, id: uuidv7(), title: "Elsewhere" };
const first = { listId: uuidv7(), albumId: album.id, addedAt: new Date().toISOString() };
const second = { ...first, listId: uuidv7() };
const insert = <T>(value: T) => ({ type: "insert" as const, value });
const remove = <T>(value: T) => ({ type: "delete" as const, value });

test("memberships may arrive before or after their albums, including on reconnect", () => {
  const initial = emptyAlbumIndex();
  const albums = [insert(album), insert(other)];
  const entries = [insert(first), insert(second)];
  const albumsFirst = updateAlbumIndex(updateAlbumIndex(initial, albums, []), [], entries);
  const listsFirst = updateAlbumIndex(updateAlbumIndex(initial, [], entries), albums, []);
  expect(albumsFirst).toEqual(listsFirst);
  expect([...listsFirst.unsorted.values()]).toEqual([other]);
  expect(listsFirst.listsByAlbum.get(album.id)).toEqual([first.listId, second.listId]);
  expect(listsFirst.counts.get(second.listId)).toBe(1);
  expect(initial).toEqual(emptyAlbumIndex());
});

test("an optimistic removal and a rollback leave previous snapshots and unrelated lists intact", () => {
  const start = updateAlbumIndex(
    emptyAlbumIndex(),
    [insert(album)],
    [insert(first), insert(second)],
  );
  const one = updateAlbumIndex(start, [], [remove(first)]);
  expect(one.entriesByList.has(first.listId)).toBe(false);
  expect(one.entriesByList.get(second.listId)).toBe(start.entriesByList.get(second.listId));
  expect(one.unsorted.size).toBe(0);
  const left = updateAlbumIndex(one, [], [remove(second)]);
  expect(left.unsorted.get(album.id)).toBe(album);
  expect(left.counts.size).toBe(0);
  const restored = updateAlbumIndex(left, [], [insert(second)]);
  expect(restored).toEqual(one);
  expect(start.counts.get(first.listId)).toBe(1);
  expect(start.listsByAlbum.get(album.id)).toHaveLength(2);
  expect(left.unsorted.size).toBe(1);
});

test("an edit reuses every membership index, and a deletion never resurrects an album in Unsorted", () => {
  const start = updateAlbumIndex(emptyAlbumIndex(), [insert(album)], [insert(first)]);
  const edit = { ...album, title: "Morning" };
  const edited = updateAlbumIndex(start, [{ type: "update", value: edit }], []);
  expect(edited.albumsById.get(album.id)).toBe(edit);
  expect(start.albumsById.get(album.id)).toBe(album);
  expect(edited.counts).toBe(start.counts);
  expect(edited.entriesByList).toBe(start.entriesByList);
  expect(edited.listsByAlbum).toBe(start.listsByAlbum);
  expect(edited.unsorted).toBe(start.unsorted);
  const gone = updateAlbumIndex(edited, [remove(edit)], []);
  expect(updateAlbumIndex(gone, [], [remove(first)])).toEqual(emptyAlbumIndex());
});
