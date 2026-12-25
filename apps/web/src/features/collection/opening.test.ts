import { test, expect } from "bun:test";

import { createSyncEngine } from "@/client/sync/engine";
import { memoryStoredCopy } from "@/client/sync/stored-copy";
import { memoryBrowser } from "@/client/sync/tabs";

import { uuidv7, bootstrapSchema } from "@tonaris/domain";
import trace from "@tonaris/domain/fixtures/sync.json";

import { openingFrom } from "./opening";
const snapshot = bootstrapSchema.parse(trace.snapshots[0]);
const list = uuidv7();
const album = snapshot.albums[0];
if (!album) throw new Error("Missing example album");
const others = Array.from({ length: 50 }, (_, i) => ({
  ...album,
  id: uuidv7(),
  title: "Album " + i,
  originalYear: 2000 - i,
}));
const data = {
  ...snapshot,
  albums: [album, ...others],
  containers: [
    {
      id: list,
      kind: "list" as const,
      parentId: null,
      name: "Selected",
      description: null,
      icon: null,
      color: null,
    },
  ],
  memberships: others.map((a) => ({
    listId: list,
    albumId: a.id,
    addedAt: new Date(0).toISOString(),
  })),
};

test("the opening viewport follows the requested list and its presentation", () => {
  const opening = openingFrom(data, "/l/" + list);
  expect(opening?.rows).toHaveLength(32);
  expect(opening?.rows[0]?.title).toBe("Album 49");
  expect(openingFrom(data, "/c")?.rows[0]?.id).toBe(list);
  expect(openingFrom(data, "/unsorted")?.rows.map((r) => r.id)).toEqual([album.id]);
  expect(openingFrom(data, "/a/" + album.id)?.rows[0]?.title).toBe(album.title);
  expect(openingFrom(data, "/l/" + uuidv7())).toBeUndefined();
  expect(openingFrom(data, "/shared/" + list)).toBeUndefined();
});

for (const cached of [false, true])
  test("a first paint cannot advance a partial cursor, cached=" + cached, async () => {
    const stored = memoryStoredCopy();
    if (cached) stored.replace(data.seq, JSON.stringify(data));
    const pause = Promise.withResolvers<void>();
    const shown = Promise.withResolvers<void>();
    let resets = 0,
      closed = false,
      requests = 0;
    const engine = createSyncEngine({
      apiUrl: "https://test.invalid",
      stored,
      preview: () => {
        shown.resolve();
        return () => {
          closed = true;
        };
      },
      paint: () => pause.promise,
      fetch: (url) => {
        requests++;
        return Promise.resolve(
          url.endsWith("/bootstrap")
            ? Response.json(data)
            : new Response('event: live\ndata: {"seq":5}\n\n'),
        );
      },
    });
    engine.register({
      reset: () => {
        resets++;
      },
      apply: () => {},
    });
    try {
      engine.start();
      await shown.promise;
      expect(engine.seq).toBeUndefined();
      expect(engine.status).not.toBe("live");
      expect(resets).toBe(0);
      expect(requests).toBe(cached ? 0 : 1);
      pause.resolve();
      await engine.awaitSeq(data.seq);
      expect(engine.seq).toBe(data.seq);
      expect(resets).toBe(1);
      expect(closed).toBe(true);
    } finally {
      engine.stop();
    }
  });

test("a stopped engine cannot publish a snapshot while the preview is visible", async () => {
  const pause = Promise.withResolvers<void>();
  const shown = Promise.withResolvers<void>();
  const closed = Promise.withResolvers<void>();
  let resets = 0;
  const engine = createSyncEngine({
    apiUrl: "https://test.invalid",
    fetch: () => Promise.resolve(Response.json(data)),
    preview: () => {
      shown.resolve();
      return () => closed.resolve();
    },
    paint: () => pause.promise,
  });
  engine.register({
    reset: () => {
      resets++;
    },
    apply: () => {},
  });
  engine.start();
  await shown.promise;
  engine.stop();
  pause.resolve();
  await closed.promise;
  expect(engine.seq).toBeUndefined();
  expect(resets).toBe(0);
});

test("a leader signing out while the preview is painted cancels the installation", async () => {
  const browser = memoryBrowser();
  const peer = browser.tab("a"),
    tabs = browser.tab("a");
  const pause = Promise.withResolvers<void>();
  const shown = Promise.withResolvers<void>();
  const closed = Promise.withResolvers<void>();
  const stored = memoryStoredCopy();
  const signedOut = Promise.withResolvers<void>();
  let resets = 0;
  const engine = createSyncEngine({
    tabs,
    stored,
    apiUrl: "https://test.invalid",
    fetch: () => Promise.resolve(Response.json(data)),
    preview: () => {
      shown.resolve();
      return () => closed.resolve();
    },
    paint: () => pause.promise,
  });
  engine.register({
    reset: () => {
      resets++;
    },
    apply: () => {},
  });
  engine.onStatus((status) => {
    if (status === "signed_out") signedOut.resolve();
  });
  try {
    engine.start();
    await shown.promise;
    peer.post({ type: "status", status: "signed_out", seq: undefined });
    await signedOut.promise;
    pause.resolve();
    await closed.promise;
    expect(engine.seq).toBeUndefined();
    expect(stored.seq).toBeUndefined();
    expect(resets).toBe(0);
  } finally {
    pause.resolve();
    engine.stop();
    peer.close();
    tabs.close();
  }
});
