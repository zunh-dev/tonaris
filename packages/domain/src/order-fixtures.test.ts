// These files are also read without TypeScript by native clients. Keep the expected
// IDs in the files and run every web sort against them, including both manual directions.
import { expect, test } from "bun:test";

import fixture from "../fixtures/order.json";
import destinations from "../fixtures/service-links.json";
import { releaseTypes } from "./albums";
import { containerKinds } from "./containers";
import { streamingServices } from "./links";
import { releaseGroups, sections, sortAlbums, sortContainers, unsortedOrder } from "./order";
import { folderSortModes, listSortModes, servicesInOrder, sortDirections } from "./views";
import { z } from "./zod";

const albums = z
  .array(
    z.object({
      id: z.string(),
      title: z.string(),
      artistCredit: z.string(),
      originalYear: z.number().nullable(),
      recordingYearStart: z.number().nullable(),
      recordingYearEnd: z.number().nullable(),
      isLive: z.boolean().nullable(),
      releaseType: z.enum(releaseTypes).nullable(),
    }),
  )
  .parse(fixture.albums);
const containers = z
  .array(z.object({ id: z.string(), name: z.string(), kind: z.enum(containerKinds) }))
  .parse(fixture.containers);
const groups = z.array(z.object({ group: z.enum(releaseGroups), ids: z.array(z.string()) }));
const serviceOrder = z.array(z.enum(streamingServices));
const ids = (items: readonly { id: string }[]) => items.map((item) => item.id);

test("Unsorted starts with the newest album", () => {
  expect(ids(albums.toSorted(unsortedOrder))).toEqual(fixture.unsorted);
});

for (const dir of sortDirections) {
  for (const mode of listSortModes) {
    test(`album order and release groups, ${mode} ${dir}`, () => {
      const expected = fixture.albumSorts[mode][dir];
      const sorted = sortAlbums(albums, { mode, dir }, new Map(Object.entries(fixture.albumKeys)));
      expect(sections(sorted, false).map((s) => ids(s.albums))).toEqual([expected.combined]);
      expect(sections(sorted, true).map((s) => ({ group: s.group, ids: ids(s.albums) }))).toEqual(
        groups.parse(expected.sections),
      );
    });
  }
  for (const mode of folderSortModes) {
    test(`folder and list order, ${mode} ${dir}`, () => {
      const sorted = sortContainers(
        containers,
        { mode, dir },
        new Map(Object.entries(fixture.containerKeys)),
      );
      expect(ids(sorted)).toEqual(fixture.containerSorts[mode][dir]);
    });
  }
}

test("service order includes only services with links", () => {
  for (const { order, links, services } of destinations.albums) {
    const saved = new Set(links.map((link) => link.service));
    const ordered = servicesInOrder(serviceOrder.parse(order));
    expect(ordered.filter((service) => saved.has(service))).toEqual(serviceOrder.parse(services));
  }
});
