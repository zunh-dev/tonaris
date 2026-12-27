// MCP write tools for folders, lists, memberships, order, and view preferences (FR-01, FR-05, FR-10.4).

import { z } from "zod";

import { containerBase, viewPrefsBase, viewSequence } from "@tonaris/db";
import {
  containerColors,
  containerIcons,
  containerKinds,
  maxBatchItems,
  maxDescriptionLength,
  maxNameLength,
  maxOrderItems,
  planMoves,
  viewChoices,
  viewPrefsFields,
  viewPrefsFieldsSchema,
} from "@tonaris/domain";

import { failed, idsInput as ids, tooMany, uuidInput as uuid } from "./results";
import {
  count,
  each,
  idempotencyKey,
  markdownNote,
  maxPairedChanges,
  output,
  registerSingleFieldTool,
  sharingEffects,
  viewInput,
  writes,
  type Plan,
  type WriteToolsEnv,
} from "./write-kit";
import type { PlannedItem } from "./writes";

/** Every album in every list, as membership pairs. */
const pairsOf = (albumIds: readonly string[], listIds: readonly string[]) =>
  listIds.flatMap((listId) => albumIds.map((albumId) => ({ listId, albumId })));

export function registerContainerWriteTools(env: WriteToolsEnv): void {
  const { server, db, userId, run } = env;

  server.registerTool(
    "create_container",
    {
      title: "Create a folder or list",
      description:
        "Creates a folder or a list at the top level or in a folder, optionally with a description. A name must be unique among its neighbours, ignoring case.",
      inputSchema: z.object({
        kind: z.enum(containerKinds),
        name: z.string().describe(`At most ${maxNameLength} characters.`),
        parentId: uuid
          .nullable()
          .optional()
          .describe("The folder to put it in; the top level if left out."),
        description: z
          .string()
          .optional()
          .describe(`At most ${count(maxDescriptionLength)} characters. ${markdownNote}`),
        idempotencyKey,
      }),
      outputSchema: output({ containerId: uuid, name: z.string() }),
      annotations: writes,
    },
    async (args) =>
      run("create_container", args, ({ record }) => {
        const id = record("container");
        const target = { containerId: id, name: args.name };
        const create: PlannedItem = {
          name: "container.create",
          args: { id, kind: args.kind, parentId: args.parentId ?? null, name: args.name },
        };
        if (args.description === undefined) return each([create], [target]);
        return {
          items: [
            create,
            {
              name: "container.describe",
              args: { id, description: args.description },
              base: { description: null },
              after: [0],
            },
          ],
          targets: [target, { containerId: id, name: args.name, step: "description" }],
        };
      }),
  );

  const containerChange = z.object({ containerId: uuid, idempotencyKey });

  registerSingleFieldTool(env, {
    name: "rename_container",
    title: "Rename a folder or list",
    description:
      "Renames a folder or list. Pass base, the name you read, to be told if it changed since; otherwise the name saved now is replaced.",
    inputSchema: containerChange.extend({
      name: z.string(),
      base: z.object({ name: z.string() }).optional(),
    }),
    outputTarget: { containerId: uuid },
    currentBase: async (args) => {
      const current = await containerBase(db, { userId, containerId: args.containerId });
      return { name: current?.name ?? "" };
    },
    plan: (args, base) => ({
      item: { name: "container.rename", args: { id: args.containerId, name: args.name }, base },
      target: { containerId: args.containerId },
    }),
  });

  registerSingleFieldTool(env, {
    name: "set_color",
    title: "Color a folder or list",
    description: `Sets a folder's or list's own color, one of ${containerColors.join(", ")}, or clears it with null. A folder or list without its own color shows its nearest folder's, in the app's tree, folders and the album panel. Pass base, the color you read, to be told if it changed since.`,
    inputSchema: containerChange.extend({
      color: z.enum(containerColors).nullable(),
      base: z.object({ color: z.enum(containerColors).nullable() }).optional(),
    }),
    outputTarget: { containerId: uuid },
    currentBase: async (args) => {
      const current = await containerBase(db, { userId, containerId: args.containerId });
      return { color: current?.color ?? null };
    },
    plan: (args, base) => ({
      item: { name: "container.setColor", args: { id: args.containerId, color: args.color }, base },
      target: { containerId: args.containerId },
    }),
  });

  registerSingleFieldTool(env, {
    name: "set_icon",
    title: "Give a folder or list an icon",
    description: `Sets a folder's or list's icon, shown in place of its folder or list glyph, or clears it with null. Each icon names what it draws, not a genre: skull suits death metal, saxophone jazz, mirror-ball disco, cowboy-boot country. Vary them among folders side by side, so each is easy to spot. Unlike a color, an icon shows on that folder or list only. Pass base, the icon you read, to be told if it changed since.`,
    inputSchema: containerChange.extend({
      icon: z.enum(containerIcons).nullable(),
      base: z.object({ icon: z.enum(containerIcons).nullable() }).optional(),
    }),
    outputTarget: { containerId: uuid },
    currentBase: async (args) => {
      const current = await containerBase(db, { userId, containerId: args.containerId });
      return { icon: current?.icon ?? null };
    },
    plan: (args, base) => ({
      item: { name: "container.setIcon", args: { id: args.containerId, icon: args.icon }, base },
      target: { containerId: args.containerId },
    }),
  });

  registerSingleFieldTool(env, {
    name: "set_description",
    title: "Describe a folder or list",
    description: `Sets a folder's or list's description, at most ${count(maxDescriptionLength)} characters, or clears it with null. ${markdownNote} Pass base, the description you read, to be told if it changed since.`,
    inputSchema: containerChange.extend({
      description: z.string().nullable(),
      base: z.object({ description: z.string().nullable() }).optional(),
    }),
    outputTarget: { containerId: uuid },
    currentBase: async (args) => {
      const current = await containerBase(db, { userId, containerId: args.containerId });
      return { description: current?.description ?? null };
    },
    plan: (args, base) => ({
      item: {
        name: "container.describe",
        args: { id: args.containerId, description: args.description },
        base,
      },
      target: { containerId: args.containerId },
    }),
  });

  server.registerTool(
    "move_items",
    {
      title: "Move folders and lists",
      description:
        "Moves folders and lists into a folder, or to the top level with parentId null, with everything inside them. Each moves on its own: one that can't, such as a folder into itself or a name already there, fails alone. Each reports its sharing effects: who newly sees it, who no longer does through the folders it leaves, and the shares it keeps. Inside a share the user edits, it says only whether who can see it changes, as the app does.",
      inputSchema: z.object({
        containerIds: ids(maxBatchItems),
        parentId: uuid.nullable().describe("The folder to move them into; null for the top level."),
        idempotencyKey,
      }),
      outputSchema: output({ containerId: uuid }),
      annotations: writes,
    },
    async (args) => {
      const [bases, effects] = await Promise.all([
        Promise.all(
          args.containerIds.map((containerId) => containerBase(db, { userId, containerId })),
        ),
        // As the app shows them before a move (FR-07.14), reported with each outcome.
        Promise.all(
          args.containerIds.map((id) =>
            sharingEffects(db, userId, { kind: "move", id, to: args.parentId }),
          ),
        ),
      ]);
      return run("move_items", args, () =>
        each(
          args.containerIds.map((id, index) => ({
            name: "container.move",
            args: { id, parentId: args.parentId },
            base: { parentId: bases[index]?.parentId ?? null },
          })),
          args.containerIds.map((containerId, index) => ({
            containerId,
            ...(effects[index] ? { sharing: effects[index] } : {}),
          })),
        ),
      );
    },
  );

  server.registerTool(
    "add_to_lists",
    {
      title: "Add albums to lists",
      description: `Puts each album in each list, at most ${maxBatchItems} pairs at a time. An album already in a list keeps its place there (result alreadyInList). Each pair is its own change, so one that fails doesn't stop the others.`,
      inputSchema: z.object({ albumIds: ids(maxBatchItems), listIds: ids(20), idempotencyKey }),
      outputSchema: output({ albumId: uuid, listId: uuid }),
      annotations: { ...writes, idempotentHint: true },
    },
    async (args) => {
      const pairs = pairsOf(args.albumIds, args.listIds);
      if (pairs.length > maxBatchItems) return tooMany(maxBatchItems);
      return run("add_to_lists", args, () =>
        each(
          pairs.map((pair) => ({ name: "membership.add", args: pair })),
          pairs,
        ),
      );
    },
  );

  server.registerTool(
    "remove_from_lists",
    {
      title: "Take albums out of lists",
      description: `Takes each album out of each list, at most ${maxBatchItems} pairs at a time. The albums stay in the collection, in Unsorted when they are in no list any more. Nothing is deleted.`,
      inputSchema: z.object({ albumIds: ids(maxBatchItems), listIds: ids(20), idempotencyKey }),
      outputSchema: output({ albumId: uuid, listId: uuid }),
      annotations: { ...writes, idempotentHint: true },
    },
    async (args) => {
      const pairs = pairsOf(args.albumIds, args.listIds);
      if (pairs.length > maxBatchItems) return tooMany(maxBatchItems);
      return run("remove_from_lists", args, () =>
        each(
          pairs.map((pair) => ({ name: "membership.remove", args: pair })),
          pairs,
        ),
      );
    },
  );

  server.registerTool(
    "move_albums",
    {
      title: "Move albums between lists",
      description:
        "Moves albums from one list to another: each joins the target list, then leaves the source list once it has. An album that can't join stays where it was.",
      inputSchema: z.object({
        // Each album joins, then leaves: two envelopes.
        albumIds: ids(maxPairedChanges),
        fromListId: uuid,
        toListId: uuid,
        idempotencyKey,
      }),
      outputSchema: output({ albumId: uuid }),
      annotations: writes,
    },
    async (args) =>
      run("move_albums", args, () => {
        const items: PlannedItem[] = [];
        const targets: Plan["targets"] = [];
        for (const albumId of args.albumIds) {
          items.push(
            { name: "membership.add", args: { listId: args.toListId, albumId } },
            {
              name: "membership.remove",
              args: { listId: args.fromListId, albumId },
              after: [items.length],
            },
          );
          // The move succeeded once the album left the source list.
          targets.push(undefined, { albumId });
        }
        return { items, targets };
      }),
  );

  server.registerTool(
    "set_order",
    {
      title: "Arrange a view by hand",
      description:
        "Places items in the user's manual order of a view, in the order given: at the top, at the bottom, or before or after another item. The items are folders and lists at the top level or in a folder, or albums in a list or in Unsorted. The order is the user's own and doesn't change what others see.",
      inputSchema: z.object({
        view: viewInput,
        itemIds: ids(maxBatchItems).describe("The items to place, in the order they should come."),
        place: z
          .union([z.enum(["top", "bottom"]), z.object({ before: uuid }), z.object({ after: uuid })])
          .describe("Where the items go: top, bottom, {before: itemId} or {after: itemId}."),
        idempotencyKey,
      }),
      outputSchema: output({ view: z.string() }),
      annotations: writes,
    },
    async (args) => {
      const sequence = await viewSequence(db, {
        personId: userId,
        viewKey: args.view,
        limit: maxOrderItems,
      });
      if (!sequence) return failed("not_found", "There is no such folder or list.");
      // Each item after the one before it, the first at the place: one move, written together (TS-16).
      const written = planMoves(sequence.ids, sequence.keys, args.itemIds, args.place);
      const base = Object.fromEntries(
        [...written.keys()].map((id) => [id, sequence.keys.get(id) ?? null]),
      );
      return run("set_order", args, () =>
        each(
          [
            {
              name: "order.set",
              args: { viewKey: args.view, keys: Object.fromEntries(written) },
              base,
            },
          ],
          [{ view: args.view }],
        ),
      );
    },
  );

  server.registerTool(
    "set_view_preferences",
    {
      title: "Set how a view shows",
      description:
        "Sets the user's choices for one view: its sort (mode and direction together), grouping by release type, layout (rows or grid), and Gatefold for albums. Choosing rows or grid turns Gatefold off unless explicitly enabled. Null forgets a choice, back to the account default. Folder views sort by name, created or manual, and take a layout but no grouping; lists and Unsorted sort by year, name or manual.",
      inputSchema: z.object({
        view: viewInput,
        ...viewPrefsFieldsSchema.partial().shape,
        idempotencyKey,
      }),
      outputSchema: output({ view: z.string() }),
      annotations: writes,
    },
    async ({ view, idempotencyKey: key, ...choices }) => {
      const current = await viewPrefsBase(db, { personId: userId, viewKey: view });
      const next = viewChoices(choices, current);
      const changed = viewPrefsFields.filter((field) => next[field] !== undefined);
      const chosen = Object.fromEntries(changed.map((field) => [field, next[field]]));
      const base = Object.fromEntries(changed.map((field) => [field, current[field]]));
      return run("set_view_preferences", { view, idempotencyKey: key, ...choices }, () =>
        each([{ name: "view.set", args: { viewKey: view, ...chosen }, base }], [{ view }]),
      );
    },
  );
}
