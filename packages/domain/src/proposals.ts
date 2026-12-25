import { maxBatchItems } from "./limits";
import * as input from "./mutation-inputs";
// Optional web review of ordinary MCP edits (FR-10.10). This closed set is
// checked both when a proposal is recorded and before it runs.
import type { Outcome } from "./outcomes";
import { z } from "./zod";

const proposedEdit = z.discriminatedUnion("name", [
  input.albumUpdateSchema.omit({ mutationId: true }),
  input.albumDescribeSchema.omit({ mutationId: true }),
  input.containerRenameSchema.omit({ mutationId: true }),
  input.containerDescribeSchema.omit({ mutationId: true }),
  input.containerSetColorSchema.omit({ mutationId: true }),
  input.containerSetIconSchema.omit({ mutationId: true }),
  input.membershipAddSchema.omit({ mutationId: true }),
  input.membershipRemoveSchema.omit({ mutationId: true }),
]);
const number = z.int().positive().max(maxBatchItems);
const steps = z.array(number).max(maxBatchItems);
export const proposalChangesSchema = z
  .array(
    z.object({
      edit: proposedEdit,
      after: steps.optional().describe("Numbers of earlier changes required first, starting at 1."),
    }),
  )
  .min(1)
  .max(maxBatchItems)
  .refine(
    (rows) =>
      rows.every(({ edit, after = [] }, i) => {
        if (after.some((n) => n > i) || new Set(after).size !== after.length) return false;
        if (edit.name !== "album.update") return true;
        const keys = Object.keys(edit.args).filter((k) => k !== "id");
        return (
          keys.length > 0 &&
          keys.length === Object.keys(edit.base).length &&
          keys.every((k) => Object.hasOwn(edit.base, k))
        );
      }),
    "Use only earlier change numbers and give the previous value for each edited field.",
  );
export type ProposalChanges = z.infer<typeof proposalChangesSchema>;
export const proposalDecisionSchema = z.discriminatedUnion("decision", [
  z.object({ decision: z.literal("discard") }).strict(),
  z.object({ decision: z.literal("apply"), selected: steps.min(1) }).strict(),
]);
export type ProposalDecision = z.infer<typeof proposalDecisionSchema>;

export const proposalSchema = z.object({
  id: z.uuid(),
  clientName: z.string().nullable(),
  expiresAt: z.iso.datetime(),
  state: z.enum(["pending", "discarded", "finished"]),
  items: z.array(
    z.object({
      id: z.uuid(),
      target: z.string(),
      details: z.array(z.string()),
      after: steps,
      outcome: z.string().nullable(),
    }),
  ),
});
export type Proposal = z.infer<typeof proposalSchema>;

export function selectionValid(
  items: readonly { after?: readonly number[] | undefined }[],
  selected: readonly number[],
) {
  const set = new Set(selected);
  return (
    set.size > 0 &&
    set.size === selected.length &&
    selected.every((n) => {
      const row = items[n - 1];
      return !!row && row.after?.every((dep) => set.has(dep)) !== false;
    })
  );
}

const labels: Record<string, string> = {
  title: "Title",
  artistCredit: "Artist",
  releaseType: "Release type",
  originalYear: "Year",
  isLive: "Live",
  recordingYearStart: "Recording from",
  recordingYearEnd: "Recorded through",
  color: "Color",
  name: "Name",
  description: "Description",
  icon: "Icon",
};
const display = (value: unknown) => (value === null ? "(none)" : JSON.stringify(value));
export function proposalDetails(edit: ProposalChanges[number]["edit"]): string[] {
  if (edit.name === "membership.add") return ["Add to this list"];
  if (edit.name === "membership.remove") return ["Remove from this list"];
  const base: Record<string, unknown> = edit.base;
  return Object.entries(edit.args)
    .filter(([key]) => key !== "id")
    .map(([key, val]) => `${labels[key] ?? key}: ${display(base[key])} → ${display(val)}`);
}

export function proposalTarget(edit: ProposalChanges[number]["edit"]) {
  switch (edit.name) {
    case "membership.add":
    case "membership.remove":
      return { albumId: edit.args.albumId, containerId: edit.args.listId };
    case "album.update":
    case "album.describe":
      return { albumId: edit.args.id };
    case "container.describe":
    case "container.rename":
    case "container.setColor":
    case "container.setIcon":
      return { containerId: edit.args.id };
    default:
      throw new Error("Unrecognized proposal target");
  }
}
export function proposalOutcome(result: Outcome | undefined): string {
  switch (result?.status) {
    case "confirmed":
      return "Saved";
    case "conflict":
      return "Conflict. The saved value has changed.";
    case "failed":
      return result.problem.detail ?? result.problem.title;
    case "skipped":
      return "Skipped because an earlier edit failed.";
    case undefined:
      return "Left out";
    case "needs_approval":
    case "needs_input":
    default:
      return "Needs a new review.";
  }
}
