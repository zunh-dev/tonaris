import { expect, test } from "bun:test";

import { uuidv7 } from "@tonaris/domain";

import { createSyncEngine, type Fetch } from "./engine";
import { receive } from "./received";
import { memoryBrowser } from "./tabs";

const known = { seq: 6, id: uuidv7(), entity: "album", op: "delete", data: null, mutationId: null };
const future = {
  ...known,
  seq: 7,
  entity: "another_entity",
  op: "upsert",
  data: { title: "Example" },
};

function stream(changes: unknown[]): Fetch {
  const events =
    changes.map((change) => "event: change\ndata: " + JSON.stringify(change) + "\n\n").join("") +
    'event: live\ndata: {"seq":8}\n\n';
  return (_url, init) =>
    Promise.resolve(
      new Response(
        new ReadableStream({
          start(controller) {
            controller.enqueue(new TextEncoder().encode(events));
            init?.signal?.addEventListener("abort", () => controller.close());
          },
        }),
      ),
    );
}

test("two tabs follow the same stream across an unfamiliar entity (TS-09)", async () => {
  const browser = memoryBrowser();
  const tabs = [browser.tab("a"), browser.tab("a")];
  const read = stream([known, future, { ...known, seq: 8 }]);
  let requests = 0;
  const clients = tabs.map((tab) => {
    const seen: number[] = [];
    const engine = createSyncEngine({
      apiUrl: "http://api",
      cursor: 5,
      tabs: tab,
      fetch: (url, init) => {
        requests++;
        return read(url, init);
      },
    });
    engine.register({
      reset: () => {},
      apply: (rows) => {
        for (const row of rows) seen.push(row.seq);
      },
    });
    return { engine, seen };
  });
  try {
    for (const { engine } of clients) engine.start();
    await Promise.all(clients.map(({ engine }) => engine.awaitSeq(8)));
    for (const { engine, seen } of clients) {
      expect(engine.seq).toBe(8);
      expect(seen).toEqual([6, 8]);
    }
    expect(requests).toBe(1);
  } finally {
    for (const { engine } of clients) engine.stop();
    for (const tab of tabs) tab.close();
  }
});

test("a gap before a future entity still reconnects without advancing", async () => {
  const engine = createSyncEngine({ apiUrl: "http://api", cursor: 5, fetch: stream([future]) });
  try {
    const reconnecting = new Promise<void>((resolve) =>
      engine.onStatus((status) => {
        if (status === "reconnecting") resolve();
      }),
    );
    engine.start();
    await reconnecting;
    expect(engine.seq).toBe(5);
  } finally {
    engine.stop();
  }
});

test("an invalid known row, an incomplete envelope and a local sequence marker are rejected", () => {
  for (const bad of [
    { ...known, id: "bad" },
    { ...known, op: "upsert" },
    { ...future, op: " " },
    { ...future, entity: " " },
    { ...future, mutationId: 1 },
    { ...future, seq: 0 },
    { ...future, data: undefined },
    { seq: 7, ignored: true },
  ]) {
    expect(() => receive(bad)).toThrow();
  }
});
