// Shared schemas, runner wiring, and single-field CAS helper for MCP write tools (TS-63, DRIFT-133).

import type { McpServer } from "@modelcontextprotocol/server";
import { z } from "zod";

import { previewSharing, type Database } from "@tonaris/db";
import {
  maxBatchItems,
  maxDescriptionLength,
  releaseTypes,
  type Audience,
  type ImpactQuery,
  type McpPrincipal,
} from "@tonaris/domain";

import {
  answerWritten,
  idempotencyKeyInput,
  keyReused,
  maxIdempotencyKeyLength,
  uuidInput as uuid,
} from "./results";
import type { McpWriter, PlanIds, PlannedItem } from "./writes";

export const writes = {
  readOnlyHint: false,
  destructiveHint: false,
  idempotentHint: false,
  openWorldHint: false,
} as const;

export const idempotencyKey = idempotencyKeyInput
  .optional()
  .describe(
    `Any unique text, up to ${maxIdempotencyKeyLength} characters, made once for this change. Send the same key with the same arguments to retry safely: nothing already done is done twice. Without one, the result names the key it used.`,
  );

export const year = z.number().int();

/**
 * Changes in one call of a tool that plans two envelopes for each, such as a join and then a leave: as many as fit in
 * one batch (TS-25).
 */
export const maxPairedChanges = maxBatchItems / 2;

/** What a description may hold, as Tonaris renders it (FR-03.5, TON-292). */
export const markdownNote =
  'It takes simple Markdown: **bold**, *italic*, lists of lines starting "- " or "1. ", and links to http or https addresses; anything else shows as written.';

/** As limits are written in tool descriptions: 2,000. */
export const count = (limit: number) => limit.toLocaleString("en");

export const viewInput = z
  .union([z.enum(["root", "unsorted"]), uuid])
  .describe("`root` for the top level, `unsorted`, or a folder's or list's ID.");

export const albumValues = z.object({
  title: z.string().optional(),
  artistCredit: z.string().optional().describe("The artist as credited."),
  releaseType: z.enum(releaseTypes).nullable().optional().describe("Null for unclassified."),
  isLive: z.boolean().nullable().optional(),
  originalYear: year.nullable().optional(),
  recordingYearStart: year
    .nullable()
    .optional()
    .describe("When it was recorded, live or not; the year it sorts by when set."),
  recordingYearEnd: year.nullable().optional(),
});

/** An album's values a hand-entered album leaves out: unknown (FR-03.1). */
export const emptyAlbum = {
  releaseType: null,
  isLive: null,
  originalYear: null,
  recordingYearStart: null,
  recordingYearEnd: null,
};

export const descriptionLimitNote = `At most ${count(maxDescriptionLength)} characters.`;

const outcomeOutput = z
  .looseObject({
    status: z
      .enum(["confirmed", "failed", "conflict", "needs_input", "needs_approval", "skipped"])
      .describe(
        "confirmed: saved. failed: nothing changed; code and message say why. conflict: it changed since the values the change was based on; conflicts give the current ones. needs_input: a choice to make (need, candidates); send the change again with it. skipped: not run, because the step it needed didn't succeed.",
      ),
  })
  .describe("The outcome, in Tonaris's vocabulary.");

export const output = (target: z.ZodRawShape) =>
  z.object({
    idempotencyKey: z.string().describe("The key this change ran under."),
    items: z.array(z.object({ ...target, outcome: outcomeOutput })),
  });

/** A planned change: its envelopes, and what each is about for the agent; steps without a target aren't reported. */
export type Plan = { items: PlannedItem[]; targets: (Record<string, unknown> | undefined)[] };

/** One target per envelope. */
export const each = (items: PlannedItem[], targets: Record<string, unknown>[]): Plan => ({
  items,
  targets,
});

/** Someone who sees content, as an agent reads it: a person by name, or anyone with a link, and through what. */
const agentAudience = (audience: Audience) =>
  audience.kind === "person"
    ? { kind: "person", name: audience.name, invited: audience.pending, via: audience.via.name }
    : { kind: "link", via: audience.via.name };

/**
 * What a move or a recovery does to sharing (FR-07.14), from the app's own preview (X-02): who newly sees it, who no
 * longer sees it through the folders it leaves, and the shares it keeps. An editor's move inside a share says only
 * whether who can see it changes, as the app tells them, with nobody's access named (FR-07.20, DRIFT-017). Undefined
 * when there is nothing to say.
 */
export async function sharingEffects(db: Database, userId: string, query: ImpactQuery) {
  const impact = await previewSharing(db, userId, query);
  if (typeof impact === "string") return undefined;
  if (impact.withheld !== undefined) {
    return impact.withheld ? { whoCanSeeItChanges: true, audiencesWithheld: true } : undefined;
  }
  const effects = {
    newlySeenBy: impact.added.map(agentAudience),
    noLongerSeenBy: impact.removed.map(agentAudience),
    stillSharedWith: impact.direct.map(agentAudience),
  };
  return Object.values(effects).some((list) => list.length > 0) ? effects : undefined;
}

export type WriteToolsContext = { db: Database; principal: McpPrincipal; writer: McpWriter };

export type WriteToolsEnv = {
  server: McpServer;
  db: Database;
  userId: string;
  run: (
    tool: string,
    args: Record<string, unknown> & { idempotencyKey?: string | undefined },
    plan: (ids: PlanIds) => Plan,
  ) => Promise<ReturnType<typeof answerWritten> | ReturnType<typeof keyReused>>;
};

export function createWriteEnv(
  server: McpServer,
  { db, principal, writer }: WriteToolsContext,
): WriteToolsEnv {
  const { userId } = principal;
  const write = writer.write;
  return {
    server,
    db,
    userId,
    async run(tool, args, plan) {
      let targets: Plan["targets"] = [];
      const written = await write(principal, {
        tool,
        args,
        idempotencyKey: args.idempotencyKey,
        plan: (planIds) => {
          const planned = plan(planIds);
          targets = planned.targets;
          return planned.items;
        },
      });
      if (written.status === "key_reused") return keyReused();
      return answerWritten(written, targets);
    },
  };
}

/**
 * Registers a single-field compare-and-set MCP write tool: reads the current value when `base` is omitted,
 * plans one envelope, and reports the single target (DRIFT-133).
 */
export function registerSingleFieldTool<
  Shape extends z.ZodRawShape,
  Base extends Record<string, unknown>,
>(
  env: WriteToolsEnv,
  spec: {
    name: string;
    title: string;
    description: string;
    inputSchema: z.ZodObject<Shape>;
    outputTarget: z.ZodRawShape;
    currentBase: (args: z.infer<z.ZodObject<Shape>>) => Promise<Base>;
    plan: (
      args: z.infer<z.ZodObject<Shape>>,
      base: Base,
    ) => { item: PlannedItem; target: Record<string, unknown> };
  },
): void {
  env.server.registerTool(
    spec.name,
    {
      title: spec.title,
      description: spec.description,
      inputSchema: spec.inputSchema,
      outputSchema: output(spec.outputTarget),
      annotations: writes,
    },
    async (args) => {
      const typed = args as z.infer<z.ZodObject<Shape>> & {
        base?: Base | undefined;
        idempotencyKey?: string | undefined;
      };
      const base = typed.base ?? (await spec.currentBase(typed));
      const { item, target } = spec.plan(typed, base);
      return env.run(spec.name, typed, () => each([item], [target]));
    },
  );
}
