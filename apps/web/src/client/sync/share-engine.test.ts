import { afterEach, describe, expect, test } from "bun:test";

import { createShareEngine, type ShareEngine } from "./share-engine";

const engines: ShareEngine[] = [];
afterEach(() => {
  for (const engine of engines.splice(0)) engine.stop();
});

/** Keep the stream open while just the snapshot request fails. */
async function opened(...statuses: number[]) {
  const rootId = crypto.randomUUID();
  const initial = Promise.withResolvers<void>();
  const stream = Promise.withResolvers<ReadableStreamDefaultController<Uint8Array>>();
  let reads = 0;
  const engine = createShareEngine({
    apiUrl: "https://api.test",
    rootId,
    debounceMs: 1,
    backoff: { minMs: 1, maxMs: 2 },
    fetch: (url, init) => {
      if (url.endsWith("/stream")) {
        const body = new ReadableStream<Uint8Array>({
          start(controller) {
            stream.resolve(controller);
            init?.signal?.addEventListener("abort", () => controller.close(), { once: true });
          },
        });
        return Promise.resolve(new Response(body));
      }
      reads += 1;
      const status = reads === 1 ? 200 : (statuses.shift() ?? 200);
      if (status !== 200) return Promise.resolve(new Response(null, { status }));
      return Promise.resolve(
        Response.json({
          rootId,
          seq: reads === 1 ? 1 : 2,
          role: "edit",
          owner: { displayName: null, avatarHue: null },
          containers: [],
          albums: [],
          memberships: [],
          fields: [],
          fieldValues: [],
          links: [],
        }),
      );
    },
  });
  engines.push(engine);
  const states: string[] = [];
  engine.onStatus((status) => {
    states.push(status);
    if (status === "live") initial.resolve();
  });
  engine.start();
  await initial.promise;
  const controller = await stream.promise;
  return {
    engine,
    states,
    reads: () => reads,
    notify: () =>
      controller.enqueue(new TextEncoder().encode("event: shared-invalidate\ndata: {}\n\n")),
  };
}

describe("editable share refresh", () => {
  test("a failed refresh retries until a waiting write settles without another notice", async () => {
    const { engine, states, reads } = await opened(503, 503);
    const recovered = Promise.withResolvers<void>();
    engine.onStatus((state) => {
      if (state === "live") recovered.resolve();
    });
    await Promise.all([engine.awaitSeq(2), recovered.promise]);
    expect(states).toEqual(["connecting", "live", "reconnecting", "live"]);
    expect(reads()).toBe(4);
  });
  for (const refused of [401, 404]) {
    test(`stops on a ${refused} during refresh`, async () => {
      const { engine, notify, reads } = await opened(refused);
      const ended = Promise.withResolvers<string>();
      engine.onStatus((state) => ended.resolve(state));
      let unavailable = false;
      engine.onUnavailable(() => {
        unavailable = true;
      });
      notify();
      expect(await ended.promise).toBe(refused === 401 ? "signed_out" : "stopped");
      expect(unavailable).toBe(refused === 404);
      expect(reads()).toBe(2);
    });
  }
  test("stopping cancels further attempts", async () => {
    const { engine, notify, reads } = await opened(503);
    const stopped = Promise.withResolvers<void>();
    engine.onStatus((state) => {
      if (state === "reconnecting") {
        engine.stop();
        stopped.resolve();
      }
    });
    notify();
    await stopped.promise;
    await Bun.sleep(20);
    expect(reads()).toBe(2);
    expect(engine.status).toBe("stopped");
  });
});
