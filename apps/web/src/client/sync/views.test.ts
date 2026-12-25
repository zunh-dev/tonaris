// The writes a change of the account defaults becomes (FR-11.7, FR-06.6): the view options as one `defaults.set`, the
// link setting as its own `defaults.setLinkTarget` (TON-104), the services turned off as `defaults.setHiddenServices`
// (TON-138), and their order as `defaults.setServiceOrder` (TON-282), each with the values it replaces as its base.

import { describe, expect, test } from "bun:test";

import {
  appAccountDefaults,
  mutationSchema,
  unsetView,
  uuidv7,
  type AccountDefaults,
  type Container,
  type Mutation,
} from "@tonaris/domain";

import { createSyncClient } from "./client";
import type { Fetch } from "./engine";
import { resubmit } from "./resubmit";
import { defaultsWrites, setViewChoice } from "./views";

/** The writes, without their mutation IDs. */
const sent = (
  next: Parameters<typeof defaultsWrites>[1],
  before: Parameters<typeof defaultsWrites>[0] = appAccountDefaults,
) =>
  defaultsWrites(before, next).map((mutation) => {
    const { mutationId: _, ...write } = mutation;
    return write;
  });

describe("defaultsWrites", () => {
  test("view options and the link setting are separate writes", () => {
    expect(sent({ layout: "grid", linkTarget: "app" })).toEqual([
      {
        name: "defaults.set",
        args: { layout: "grid", gatefold: false },
        base: { layout: "rows", gatefold: false },
      },
      {
        name: "defaults.setLinkTarget",
        args: { linkTarget: "app" },
        base: { linkTarget: "web" },
      },
    ]);
  });

  test("only what changed is sent", () => {
    expect(sent({ linkTarget: "app" }).map((write) => write.name)).toEqual([
      "defaults.setLinkTarget",
    ]);
    expect(sent({ layout: "rows", linkTarget: "web" })).toEqual([]);
  });

  test("the services turned off are their own write, sent only when the list changes (TON-138)", () => {
    expect(sent({ hiddenServices: ["qobuz"] })).toEqual([
      {
        name: "defaults.setHiddenServices",
        args: { hiddenServices: ["qobuz"] },
        base: { hiddenServices: [] },
      },
    ]);
    expect(sent({ hiddenServices: [] })).toEqual([]);
  });

  test("the same services in another order are no change, as the server compares them (TON-147)", () => {
    const before: AccountDefaults = { ...appAccountDefaults, hiddenServices: ["spotify", "qobuz"] };
    expect(sent({ hiddenServices: ["qobuz", "spotify"] }, before)).toEqual([]);
  });

  test("the services' order is its own write, sent only when the filled-out order changes (TON-282)", () => {
    expect(sent({ serviceOrder: ["tidal", "spotify"] })).toEqual([
      {
        name: "defaults.setServiceOrder",
        args: { serviceOrder: ["tidal", "spotify"] },
        base: { serviceOrder: [] },
      },
    ]);
    // The services' own order, written out, is the order an empty one stands for.
    expect(
      sent({ serviceOrder: ["spotify", "apple-music", "qobuz", "tidal", "youtube-music"] }),
    ).toEqual([]);
  });
});

describe("resubmit and reset with presentation extensions", () => {
  test("normalizes pre-deploy rows on resubmit and preserves header choices when clearing display fields", async () => {
    const preDeployList: Container = {
      id: uuidv7(),
      kind: "list",
      parentId: null,
      name: "Pre-deploy",
      description: null,
      color: null,
      icon: null,
    };
    const headerList: Container = {
      id: uuidv7(),
      kind: "list",
      parentId: null,
      name: "With header",
      description: null,
      color: null,
      icon: null,
    };
    const albumId = uuidv7();
    const { gatefold: _gatefold, ...preDeployDefaults } = appAccountDefaults;
    const sentMutations: Mutation[] = [];
    let seq = 1;
    let push: ((event: string, data: unknown) => void) | undefined;

    const fakeFetch: Fetch = async (url, init) => {
      if (url.endsWith("/v1/sync/details/bootstrap")) {
        return Response.json({
          seq,
          albums: [],
          containers: [preDeployList, headerList],
          memberships: [],
          links: [],
          fields: [],
          fieldValues: [],
          views: [
            {
              viewKey: preDeployList.id,
              sortMode: null,
              sortDir: null,
              grouped: null,
              layout: "grid",
            },
            {
              ...unsetView(headerList.id),
              sortMode: "name",
              sortDir: "asc",
              headerAlbumId: albumId,
              headerPosition: 35,
              headerQuiet: true,
            },
          ],
          positions: [],
          defaults: preDeployDefaults,
          trashUnits: [],
          references: [],
        });
      }
      if (url.includes("/v1/sync/details/stream")) {
        const encoder = new TextEncoder();
        const stream = new ReadableStream<Uint8Array>({
          start(controller) {
            push = (event, data) => {
              controller.enqueue(
                encoder.encode(`id: ${seq}\nevent: ${event}\ndata: ${JSON.stringify(data)}\n\n`),
              );
            };
            push("live", { seq });
            init?.signal?.addEventListener("abort", () => {
              try {
                controller.close();
              } catch {
                // Already closed.
              }
            });
          },
        });
        return new Response(stream, {
          headers: { "content-type": "text/event-stream" },
        });
      }
      if (url.endsWith("/v1/mutations") && typeof init?.body === "string") {
        const mutation = mutationSchema.parse(JSON.parse(init.body));
        sentMutations.push(mutation);
        seq += 1;
        if (mutation.name === "view.set") {
          const isClearPreDeploy = mutation.args.viewKey === preDeployList.id;
          push?.("change", {
            seq,
            entity: "view",
            id: mutation.args.viewKey,
            op: isClearPreDeploy ? "delete" : "update",
            data: isClearPreDeploy
              ? null
              : {
                  ...unsetView(headerList.id),
                  headerAlbumId: albumId,
                  headerPosition: 35,
                  headerQuiet: true,
                },
            mutationId: mutation.mutationId,
          });
        }
        return Response.json({
          mutationId: mutation.mutationId,
          outcome: { status: "confirmed", seq, result: null },
        });
      }
      return new Response("Not found", { status: 404 });
    };

    const client = createSyncClient({ apiUrl: "http://sync.test", fetch: fakeFetch });
    client.start();
    try {
      await Promise.all([
        client.containers.preload(),
        client.views.preload(),
        client.defaults.preload(),
      ]);
      const deadline = Date.now() + 2_000;
      while (!client.views.has(preDeployList.id) && Date.now() < deadline) {
        // oxlint-disable-next-line no-await-in-loop
        await Bun.sleep(10);
      }
      expect(client.views.has(preDeployList.id)).toBe(true);

      // Retrying a clear on a pre-deploy view deletes the view row rather than leaving it updated.
      const clearResult = resubmit(client, {
        mutation: {
          mutationId: uuidv7(),
          name: "view.set",
          args: { viewKey: preDeployList.id, layout: null },
          base: { layout: "grid" },
        },
        key: `view:${preDeployList.id}`,
        status: "conflict",
        since: Date.now(),
      });
      expect(clearResult).toBe("sent");
      expect(client.views.has(preDeployList.id)).toBe(false);

      // Retrying gatefold: false on pre-deploy defaults (where gatefold is absent) is unchanged.
      const noopDefaults = resubmit(client, {
        mutation: {
          mutationId: uuidv7(),
          name: "defaults.set",
          args: { gatefold: false },
          base: { gatefold: true },
        },
        key: "defaults",
        status: "conflict",
        since: Date.now(),
      });
      expect(noopDefaults).toBe("unchanged");

      // Clearing display fields with setViewChoice keeps header artwork choices intact.
      setViewChoice(client.views, headerList.id, {
        sortMode: null,
        sortDir: null,
        grouped: null,
        layout: null,
        gatefold: null,
      });
      expect(client.views.get(headerList.id)).toMatchObject({
        sortMode: null,
        sortDir: null,
        headerAlbumId: albumId,
        headerPosition: 35,
        headerQuiet: true,
      });

      const waitSent = Date.now() + 2_000;
      const headerMutation = () =>
        sentMutations.find(
          (mutation) => mutation.name === "view.set" && mutation.args.viewKey === headerList.id,
        );
      while (!headerMutation() && Date.now() < waitSent) {
        // oxlint-disable-next-line no-await-in-loop
        await Bun.sleep(10);
      }
      expect(headerMutation()).toMatchObject({
        name: "view.set",
        args: { viewKey: headerList.id, sortMode: null, sortDir: null },
        base: { sortMode: "name", sortDir: "asc" },
      });
    } finally {
      await client.stop();
    }
  });
});
