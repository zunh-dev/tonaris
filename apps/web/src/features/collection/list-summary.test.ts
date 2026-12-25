import { expect, test } from "bun:test";

import { listSummary } from "./list-summary";

const release = {
  id: "release",
  originalYear: 2001,
  recordingYearStart: null,
  recordingYearEnd: null,
  isLive: false,
  artworkUrl: "https://images.example/album.jpg",
};

test("one year is enough and even a recording range counts just once", () => {
  const live = {
    ...release,
    id: "concert",
    isLive: true,
    originalYear: null,
    recordingYearStart: 1989,
  };
  const range = { ...release, id: "range", recordingYearStart: 1987, recordingYearEnd: 1992 };
  const summary = listSummary([release, live, range], new Map());
  expect(summary.total).toBe(3);
  expect(summary.live).toBe(1);
  expect(summary.years).toBe("1987–2001");
  expect(summary.decades).toEqual([
    { start: 1980, firstId: live.id, count: 2 },
    { start: 2000, firstId: release.id, count: 1 },
  ]);
  expect(summary.missing).toEqual({ artwork: [], link: [release, live, range] });
});

test("empty lists have no decades and a single year stands alone", () => {
  expect(listSummary([], new Map()).decades).toEqual([]);
  const album = { ...release, artworkUrl: null };
  const summary = listSummary([album], new Map());
  expect(summary.years).toBe("2001");
  expect(summary.missing.artwork).toEqual([album]);
});
