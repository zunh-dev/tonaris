// MCP write tools for Trash recovery and Shared with me references (FR-07.13, FR-10.4, FR-10.7).

import { z } from "zod";

import { maxLinkLength, shareTokenSchema } from "@tonaris/domain";

import { failed, uuidInput as uuid } from "./results";
import {
  each,
  idempotencyKey,
  output,
  sharingEffects,
  writes,
  type WriteToolsEnv,
} from "./write-kit";

/**
 * The share link's token in `url` (TS-32): `url` itself, or what precedes its first `/`, `?` or `#`, if that is a
 * bare token; otherwise the first path segment after an `/s/` that is one.
 */
export function shareTokenOf(url: string): string | undefined {
  const trimmed = url.trim();
  const candidates = [trimmed.split(/[/?#]/, 1)[0], ...(trimmed.match(/(?<=\/s\/)[^/?#]*/g) ?? [])];
  return candidates.find((candidate) => shareTokenSchema.safeParse(candidate).success);
}

export function registerTrashAndShareWriteTools(env: WriteToolsEnv): void {
  const { server, db, userId, run } = env;

  server.registerTool(
    "recover_from_trash",
    {
      title: "Recover from Trash",
      description:
        "Recovers what was deleted to Trash, unit by unit (list_trash gives the unitIds): a folder with what was inside it, a list, or an album, back where it was. Each recovers on its own. One whose folder is gone or in Trash answers needs_input with need destination: send it again with parentId, a folder or null for the top level. One whose name is taken there answers need name: send it again with another name. A recovered list's albums that are in Trash or gone are reported as skipped. An album comes back to its lists. Each reports who sees it again. A unit past its 30 days is no longer recoverable. Deleting from Trash for good stays in the app.",
      inputSchema: z.object({
        items: z
          .array(
            z.object({
              unitId: uuid,
              parentId: uuid
                .nullable()
                .optional()
                .describe(
                  "Where to put a folder or list instead: a folder, or null for the top level.",
                ),
              name: z.string().optional().describe("Another name, when its own is taken there."),
            }),
          )
          .min(1)
          .max(50),
        idempotencyKey,
      }),
      outputSchema: output({ unitId: uuid }),
      annotations: writes,
    },
    async (args) => {
      // As the app previews them (FR-07.14), reported with each outcome.
      const effects = await Promise.all(
        args.items.map(({ unitId, parentId }) =>
          sharingEffects(db, userId, {
            kind: "recover",
            unitId,
            ...(parentId === undefined ? {} : { to: parentId }),
          }),
        ),
      );
      return run("recover_from_trash", args, () =>
        each(
          args.items.map(({ unitId, parentId, name }) => ({
            name: "trash.recover",
            args: {
              unitId,
              ...(parentId === undefined ? {} : { parentId }),
              ...(name === undefined ? {} : { name }),
            },
          })),
          args.items.map(({ unitId }, index) => ({
            unitId,
            ...(effects[index] ? { sharing: effects[index] } : {}),
          })),
        ),
      );
    },
  );

  server.registerTool(
    "save_shared_reference",
    {
      title: "Keep a shared link in Shared with me",
      description:
        "Saves the folder or list a Tonaris share link opens to the user's Shared with me, from the link the user gives (https://…/s/…). It reads nothing more than the link allows.",
      inputSchema: z.object({ url: z.string().max(maxLinkLength), idempotencyKey }),
      outputSchema: output({ url: z.string() }),
      annotations: { ...writes, idempotentHint: true },
    },
    async (args) => {
      const token = shareTokenOf(args.url);
      if (!token) {
        return failed(
          "validation_failed",
          "This isn't a Tonaris share link. Ask the user for the link they were given.",
        );
      }
      return run("save_shared_reference", args, () =>
        each([{ name: "share.saveLink", args: { token } }], [{ url: args.url }]),
      );
    },
  );

  server.registerTool(
    "remove_shared_reference",
    {
      title: "Drop from Shared with me",
      description:
        "Drops a folder or list from the user's Shared with me. It doesn't decline or leave an invitation, which only the user can do in the app.",
      inputSchema: z.object({ containerId: uuid, idempotencyKey }),
      outputSchema: output({ containerId: uuid }),
      annotations: { ...writes, idempotentHint: true },
    },
    async (args) =>
      run("remove_shared_reference", args, () =>
        each(
          [{ name: "share.removeReference", args: { containerId: args.containerId } }],
          [{ containerId: args.containerId }],
        ),
      ),
  );
}
