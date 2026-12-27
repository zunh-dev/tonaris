// MCP write tools for albums, artwork, streaming links, and album field values (FR-02, FR-03, FR-10.4, FR-10.5).

import { z } from "zod";

import { albumBase, fieldValueBase, linkBase } from "@tonaris/db";
import {
  albumFields,
  maxDescriptionLength,
  streamingServices,
  type AlbumFields,
} from "@tonaris/domain";

import { uuidInput as uuid } from "./results";
import {
  albumValues,
  count,
  each,
  emptyAlbum,
  idempotencyKey,
  markdownNote,
  maxPairedChanges,
  output,
  registerSingleFieldTool,
  writes,
  type Plan,
  type WriteToolsEnv,
} from "./write-kit";
import type { PlannedItem } from "./writes";

export function registerAlbumWriteTools(env: WriteToolsEnv): void {
  const { server, db, userId, run } = env;

  server.registerTool(
    "add_albums",
    {
      title: "Add albums",
      description:
        "Adds albums from links you found (Spotify, Apple Music, Qobuz, Tidal or YouTube Music album links) or from their details, optionally into a list; otherwise they go to Unsorted. Tonaris never looks for links itself. A link may come back needs_input: need details, when Tonaris can't tell the album (send the item again with details, with what the user knows), or need match, when it fits more than one album: the user confirms which one, through confirm_match. An album the user already has is reused, not added twice.",
      inputSchema: z.object({
        items: z
          .array(
            z.union([
              z.object({
                link: z.string().describe("A streaming service's link to the album."),
                details: albumValues
                  .required({ title: true, artistCredit: true })
                  .optional()
                  .describe("The album's details after need details."),
              }),
              albumValues
                .required({ title: true, artistCredit: true })
                .describe(
                  "An album entered by hand: title, artist, and the original year or the recording year, are required.",
                ),
            ]),
          )
          .min(1)
          .max(50),
        listId: uuid
          .nullable()
          .optional()
          .describe("The list to put them in; Unsorted if left out."),
        idempotencyKey,
      }),
      outputSchema: output({ item: z.number(), albumId: uuid }),
      annotations: { ...writes, openWorldHint: true },
    },
    async (args) =>
      run("add_albums", args, ({ record }) => {
        const items: PlannedItem[] = [];
        const targets: Plan["targets"] = [];
        const listId = args.listId ?? null;
        for (const [index, item] of args.items.entries()) {
          const albumId = record(`album:${index}`);
          if ("link" in item) {
            items.push({
              name: "album.capture",
              args: {
                albumId,
                link: item.link,
                listId,
                ...(item.details ? { details: { ...emptyAlbum, ...item.details } } : {}),
              },
            });
            targets.push({ item: index, albumId });
            continue;
          }
          // Into the list as it's made, as the app does, so a share's list keeps it in its owner's collection
          // (FR-07.19; TON-200).
          items.push({
            name: "album.create",
            args: {
              id: albumId,
              ...emptyAlbum,
              ...item,
              ...(listId === null ? {} : { listId }),
            },
          });
          targets.push({ item: index, albumId });
        }
        return { items, targets };
      }),
  );

  server.registerTool(
    "update_album",
    {
      title: "Edit an album",
      description:
        "Changes an album's information: title, artist, release type, live, and years. Pass base, the values you read for the fields you change, to be told if they changed since (a conflict, with the current values); otherwise the values saved now are replaced.",
      inputSchema: z.object({
        albumId: uuid,
        values: albumValues,
        base: albumValues.optional(),
        idempotencyKey,
      }),
      outputSchema: output({ albumId: uuid }),
      annotations: writes,
    },
    async (args) => {
      const current = await albumBase(db, { userId, albumId: args.albumId });
      const changed = albumFields.filter((field) => args.values[field] !== undefined);
      const base: Partial<AlbumFields> = {};
      for (const field of changed) {
        const given = args.base?.[field];
        // An album the person can't change has no values to read: the command answers it as missing, before any
        // compare-and-set, whatever the base says (FR-07.20).
        const now = current ? current[field] : args.values[field];
        Object.assign(base, { [field]: given === undefined ? (now ?? null) : given });
      }
      return run("update_album", args, () =>
        each(
          [{ name: "album.update", args: { id: args.albumId, ...args.values }, base }],
          [{ albumId: args.albumId }],
        ),
      );
    },
  );

  registerSingleFieldTool(env, {
    name: "describe_album",
    title: "Describe an album",
    description: `Sets a description shared by everyone who can view the album in any list. Use up to ${count(maxDescriptionLength)} characters, or null to clear it. ${markdownNote} Pass base to check for changes since your read.`,
    inputSchema: z.object({
      albumId: uuid,
      description: z.string().nullable(),
      base: z.object({ description: z.string().nullable() }).optional(),
      idempotencyKey,
    }),
    outputTarget: { albumId: uuid },
    currentBase: async (args) => {
      const current = await albumBase(db, { userId, albumId: args.albumId });
      return { description: current?.description ?? null };
    },
    plan: (args, base) => ({
      item: {
        name: "album.describe",
        args: { id: args.albumId, description: args.description },
        base,
      },
      target: { albumId: args.albumId },
    }),
  });

  registerSingleFieldTool(env, {
    name: "set_artwork",
    title: "Set an album's artwork",
    description: "Sets an album's artwork to an https image link, or clears it with null.",
    inputSchema: z.object({
      albumId: uuid,
      artworkUrl: z.string().nullable(),
      base: z.object({ artworkUrl: z.string().nullable() }).optional(),
      idempotencyKey,
    }),
    outputTarget: { albumId: uuid },
    currentBase: async (args) => {
      const current = await albumBase(db, { userId, albumId: args.albumId });
      return { artworkUrl: current?.artworkUrl ?? null };
    },
    plan: (args, base) => ({
      item: {
        name: "album.setArtwork",
        args: { id: args.albumId, artworkUrl: args.artworkUrl },
        base,
      },
      target: { albumId: args.albumId },
    }),
  });

  server.registerTool(
    "set_link",
    {
      title: "Set an album's streaming link",
      description:
        "Adds or replaces an album's link for one streaming service, from a link you found. It must be that service's link to the album, or to a playlist that stands for it when the service has the album only in pieces.",
      inputSchema: z.object({
        albumId: uuid,
        service: z.enum(streamingServices),
        url: z.string(),
        idempotencyKey,
      }),
      outputSchema: output({ albumId: uuid, service: z.string() }),
      annotations: { ...writes, openWorldHint: true },
    },
    async (args) => {
      const url = await linkBase(db, {
        userId,
        albumId: args.albumId,
        service: args.service,
      });
      return run("set_link", args, () =>
        each(
          [
            {
              name: "link.set",
              args: { albumId: args.albumId, service: args.service, url: args.url },
              base: { url },
            },
          ],
          [{ albumId: args.albumId, service: args.service }],
        ),
      );
    },
  );

  server.registerTool(
    "remove_link",
    {
      title: "Remove an album's streaming link",
      description: "Removes an album's link for one streaming service. The album stays.",
      inputSchema: z.object({
        albumId: uuid,
        service: z.enum(streamingServices),
        idempotencyKey,
      }),
      outputSchema: output({ albumId: uuid, service: z.string() }),
      annotations: writes,
    },
    async (args) => {
      const url = await linkBase(db, {
        userId,
        albumId: args.albumId,
        service: args.service,
      });
      return run("remove_link", args, () =>
        each(
          [
            {
              name: "link.remove",
              args: { albumId: args.albumId, service: args.service },
              base: { url: url ?? "" },
            },
          ],
          [{ albumId: args.albumId, service: args.service }],
        ),
      );
    },
  );

  server.registerTool(
    "set_album_fields",
    {
      title: "Set albums' custom fields",
      description: `Changes custom fields on albums, at most ${maxPairedChanges} changes: apply a field (empty), set its value (applying it first if needed), clear its value (it stays applied), or remove it with its value. A value is text, a number or a date as text (YYYY-MM-DD), true or false, or a choice field's option ID (an array of IDs for multiple choice); list_fields gives the IDs.`,
      inputSchema: z.object({
        changes: z
          .array(
            z.object({
              albumId: uuid,
              fieldId: uuid,
              action: z.enum(["apply", "set", "clear", "remove"]),
              value: z
                .union([z.string(), z.boolean(), z.array(uuid)])
                .optional()
                .describe("For set."),
            }),
          )
          .min(1)
          // A set applies the field first: two envelopes.
          .max(maxPairedChanges),
        idempotencyKey,
      }),
      outputSchema: output({ change: z.number(), albumId: uuid, fieldId: uuid }),
      annotations: writes,
    },
    async (args) => {
      const current = await Promise.all(
        args.changes.map((change) =>
          change.action === "set" || change.action === "clear"
            ? fieldValueBase(db, {
                userId,
                albumId: change.albumId,
                fieldId: change.fieldId,
              })
            : Promise.resolve(undefined),
        ),
      );
      return run("set_album_fields", args, () => {
        const items: PlannedItem[] = [];
        const targets: Plan["targets"] = [];
        for (const [index, { albumId, fieldId, action, value }] of args.changes.entries()) {
          const target = { change: index, albumId, fieldId };
          const pair = { albumId, fieldId };
          if (action === "apply" || action === "remove") {
            items.push({
              name: action === "apply" ? "fieldValue.apply" : "fieldValue.remove",
              args: pair,
            });
            targets.push(target);
            continue;
          }
          const base = { value: current[index] ?? null };
          if (action === "clear") {
            items.push({ name: "fieldValue.set", args: { ...pair, value: null }, base });
            targets.push(target);
            continue;
          }
          // Applying an applied field changes nothing, so setting always applies first.
          items.push(
            { name: "fieldValue.apply", args: pair },
            {
              name: "fieldValue.set",
              args: { ...pair, value: value ?? null },
              base,
              after: [items.length],
            },
          );
          targets.push(undefined, target);
        }
        return { items, targets };
      });
    },
  );
}
