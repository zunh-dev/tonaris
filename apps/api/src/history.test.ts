import { afterEach, beforeEach, expect, test } from "bun:test";

import { changeLog } from "@tonaris/db";
import {
  batchResultSchema,
  bootstrapSchema,
  historyPageSchema,
  undoResultsSchema,
  uuidv7,
  yesterdaySchema,
  type HistoryPage,
} from "@tonaris/domain";

import { createTestApp } from "./testing";

let t: Awaited<ReturnType<typeof createTestApp>>;
let cookie: string;
const list = uuidv7(),
  folder = uuidv7(),
  album = uuidv7();
const membership = { name: "membership.add", args: { listId: list, albumId: album } };
const rename = (name: string, from: string) => ({
  name: "container.rename",
  args: { id: list, name },
  base: { name: from },
});
const title = (name: string, from: string) => ({
  name: "album.update",
  args: { id: album, title: name },
  base: { title: from },
});

async function batch(...edits: object[]) {
  const batchId = uuidv7();
  const response = await t.call("/v1/batches", {
    headers: { cookie },
    json: { batchId, items: edits.map((edit) => ({ ...edit, mutationId: uuidv7() })) },
  });
  const body = batchResultSchema.parse(await response.json());
  expect(body.items.map((i) => i.outcome.status)).toEqual(edits.map(() => "confirmed"));
  return batchId;
}
const recent = async (session = cookie) =>
  historyPageSchema.parse(
    await (await t.call("/v1/history", { headers: { cookie: session } })).json(),
  ).items;
const undo = async (rows: HistoryPage["items"], session = cookie, mutationId = uuidv7()) =>
  undoResultsSchema.parse(
    await (
      await t.call("/v1/history/undo", {
        headers: { cookie: session },
        json: {
          mutationId,
          batch: rows[0]?.batch,
          selected: rows.map(({ seq, target }) => ({ seq, target })),
        },
      })
    ).json(),
  );
const yesterday = async () =>
  yesterdaySchema.parse(
    await (await t.call("/v1/history/organization", { headers: { cookie } })).json(),
  );
const snapshot = async () =>
  bootstrapSchema.parse(await (await t.call("/v1/sync/bootstrap", { headers: { cookie } })).json());

beforeEach(async () => {
  t = await createTestApp();
  ({ cookie } = await t.signIn("anna@example.com"));
  await batch(
    {
      name: "container.create",
      args: { id: folder, kind: "folder", name: "Records", parentId: null },
    },
    { name: "container.create", args: { id: list, kind: "list", name: "Jazz", parentId: folder } },
    {
      name: "album.create",
      args: {
        id: album,
        title: "Old",
        artistCredit: "Band",
        releaseType: "album",
        isLive: false,
        originalYear: 2000,
        recordingYearStart: null,
        recordingYearEnd: null,
      },
    },
  );
});
afterEach(async () => {
  await t.drop();
});
test("reverse only selected changes, once, preserving later edits", async () => {
  const id = await batch(rename("  New  ", "Jazz"), title("LP", "Old"), membership);
  const items = (await recent()).filter((i) => i.batch === id);
  expect(items).toHaveLength(3);
  expect(items.every((i) => i.reason === null)).toBe(true);
  await batch(title("Later", "LP"));
  const chosen = items.slice(1);
  const receipt = uuidv7();
  const results = await undo(chosen, cookie, receipt);
  expect(await undo(chosen, cookie, receipt)).toEqual(results);
  expect(results.map((r) => r.saved)).toEqual([false, true]);
  expect(results[0]?.message).toContain("changed again");
  const current = await snapshot();
  expect(current.containers.find((i) => i.id === list)?.name).toBe("Jazz");
  expect(current.albums[0]?.title).toBe("Later");
  expect(current.memberships).toHaveLength(1);
  expect((await undo(chosen)).every((r) => !r.saved)).toBe(true);
});
test("a private move and membership can be reversed together", async () => {
  const id = await batch(membership, {
    name: "container.move",
    args: { id: list, parentId: null },
    base: { parentId: folder },
  });
  const items = (await recent()).filter((i) => i.batch === id);
  expect((await undo(items)).map((r) => r.saved)).toEqual([true, true]);
  const current = await snapshot();
  expect(current.memberships).toHaveLength(0);
  expect(current.containers.find((i) => i.id === list)?.parentId).toBe(folder);
});
test("yesterday includes a moved, renamed and subsequently trashed list and its old size", async () => {
  await batch(membership);
  await t.db.update(changeLog).set({ createdAt: new Date(Date.now() - 90_000_000) });
  await batch(
    rename("Today", "Jazz"),
    { name: "container.move", args: { id: list, parentId: null }, base: { parentId: folder } },
    { name: "membership.remove", args: membership.args },
    { name: "container.delete", args: { id: list, unitId: uuidv7() } },
  );
  const old = await yesterday();
  expect(old.partial).toBe(false);
  expect(old.items).toContainEqual({ id: list, path: "Records › Jazz", count: 1 });
  expect((await recent()).filter((i) => !i.reason)).toHaveLength(0);
});
test("history needs the owner, current access and unexpired records", async () => {
  expect((await t.call("/v1/history")).status).toBe(401);
  const id = await batch(membership);
  const rows = (await recent()).filter((i) => i.batch === id);
  const other = await t.signIn("beth@example.com");
  expect(await recent(other.cookie)).toEqual([]);
  expect((await undo(rows, other.cookie))[0]?.saved).toBe(false);
  await batch(
    { name: "account.setDisplayName", args: { displayName: "Anna" } },
    { name: "share.setLink", args: { containerId: folder, linkId: uuidv7(), enabled: true } },
  );
  expect((await undo(rows))[0]?.message).toContain("access");
  expect((await snapshot()).memberships).toHaveLength(1);
  await t.db.update(changeLog).set({ createdAt: new Date(Date.now() - 31 * 86_400_000) });
  expect(await recent()).toEqual([]);
  expect((await undo(rows))[0]?.saved).toBe(false);
});

test("trashing an album and then the list counts the album only once yesterday", async () => {
  await batch(membership);
  await t.db.update(changeLog).set({ createdAt: new Date(Date.now() - 90_000_000) });
  await batch(
    { name: "album.delete", args: { id: album, unitId: uuidv7() } },
    { name: "container.delete", args: { id: list, unitId: uuidv7() } },
  );
  expect((await yesterday()).items.find((i) => i.id === list)?.count).toBe(1);
});

test("permanent removal drops prior values and does not reconnect a reused ID", async () => {
  const unitId = uuidv7();
  await batch(membership, title("Private", "Old"));
  const id = await batch({ name: "membership.remove", args: membership.args });
  const old = (await recent()).filter((i) => i.batch === id);
  await batch(
    { name: "album.delete", args: { id: album, unitId } },
    { name: "trash.purge", args: { unitIds: [unitId] } },
  );
  await batch({
    name: "album.create",
    args: {
      id: album,
      title: "Private",
      artistCredit: "Band",
      releaseType: "album",
      isLive: false,
      originalYear: 2000,
      recordingYearStart: null,
      recordingYearEnd: null,
    },
  });
  expect((await undo(old))[0]?.saved).toBe(false);
  expect(JSON.stringify(await recent())).not.toContain("Old");
  expect((await yesterday()).partial).toBe(true);
});

test("later entries count even if the earlier writer spelled UUIDs differently", async () => {
  await batch(membership);
  const remove = { name: "membership.remove", args: membership.args };
  const id = await batch(remove);
  const original = (await recent()).filter((r) => r.batch === id);
  const args = { listId: list, albumId: album.toUpperCase() };
  await batch({ ...membership, args }, { ...remove, args });
  expect((await undo(original))[0]?.saved).toBe(false);
  expect((await snapshot()).memberships).toHaveLength(0);
});

test("undo leaves a newer manual arrangement and a reused name alone", async () => {
  await batch(membership);
  const id = await batch(
    { name: "membership.remove", args: membership.args },
    rename("New", "Jazz"),
  );
  const old = (await recent()).filter((r) => r.batch === id);
  await batch(
    {
      name: "order.set",
      args: { viewKey: "unsorted", keys: { [album]: "a1" } },
      base: { [album]: "a0" },
    },
    {
      name: "container.create",
      args: { id: uuidv7(), kind: "list", name: "Jazz", parentId: folder },
    },
  );
  expect((await recent()).filter((r) => r.batch === id && r.reason === null)).toHaveLength(0);
  expect((await undo(old)).every((r) => !r.saved)).toBe(true);
});

test("yesterday excludes known later inserts even before history was enabled", async () => {
  await t.db.update(changeLog).set({ history: null });
  expect((await yesterday()).items).toEqual([]);
});

test("replaying a concurrent undo returns one receipt and creates only one compensation", async () => {
  const id = await batch(rename("Rock", "Jazz"));
  const rows = (await recent()).filter((r) => r.batch === id);
  const requestId = uuidv7();
  const [left, right] = await Promise.all([
    undo(rows, cookie, requestId),
    undo(rows, cookie, requestId),
  ]);
  expect(left).toEqual(right);
  expect(left[0]?.saved).toBe(true);
  expect((await recent()).filter((r) => r.batch === requestId)).toHaveLength(1);
});
