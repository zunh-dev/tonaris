import type { McpServer } from "@modelcontextprotocol/server";
import { z } from "zod";

import { proposeChanges } from "@tonaris/db";
import { proposalChangesSchema, uuidv7 } from "@tonaris/domain";

import { failed, keyReused, result, idempotencyKeyInput } from "./results";
import type { McpServerOptions } from "./server";
import { batchMutationIds, requestHash } from "./writes";

export function registerProposalTool(
  server: McpServer,
  { db, principal, webOrigin }: Pick<McpServerOptions, "db" | "principal" | "webOrigin">,
) {
  server.registerTool(
    "propose_changes",
    {
      title: "Propose changes for review",
      description:
        "Prepare up to 200 edits to the user's own albums, folders or lists without applying them. Give the user the review URL. For each edit include prior values in base for exactly the fields being edited. Use after for earlier change numbers that must succeed first. Use the existing approval tools for gated operations.",
      inputSchema: z.object({
        changes: proposalChangesSchema,
        idempotencyKey: idempotencyKeyInput.optional(),
      }),
      outputSchema: z.object({
        id: z.uuid(),
        url: z.string(),
        idempotencyKey: z.string(),
        expiresAt: z.string(),
        state: z.string(),
      }),
      annotations: { readOnlyHint: false, destructiveHint: false, openWorldHint: false },
    },
    async (args) => {
      const key = args.idempotencyKey ?? uuidv7();
      const draft = await proposeChanges(
        db,
        principal,
        args.changes,
        key,
        requestHash("propose_changes", args),
        batchMutationIds,
      );
      if (draft === "reused") return keyReused();
      if (!draft)
        return failed(
          "not_found",
          "Check that the proposal is current and you own each album, folder and list.",
        );
      return result("Open the review link to check the proposal and its status.", {
        id: draft.id,
        url: new URL("/proposals/" + draft.id, webOrigin).href,
        expiresAt: draft.expiresAt,
        state: draft.state,
        idempotencyKey: key,
      });
    },
  );
}
