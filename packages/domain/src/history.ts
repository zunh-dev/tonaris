// FR-09.6. A history record is private to the owner's log, never a stream change.
import type { ChangeInput, Mutation } from "./commands";
import { chainOf, moveProblem, treeOf } from "./container-tree";
import { uuidv7 } from "./ids";
import { maxBatchItems } from "./limits";
import { membershipKey } from "./memberships";
import { containerMoveSchema } from "./mutation-inputs";
import { nameKey } from "./normalize";
import { positionKey } from "./positions";
import { proposedEdit, proposalDetails, proposalLabel } from "./proposals";
import { z } from "./zod";

const editSchema = z.discriminatedUnion("name", [
  ...proposedEdit.options,
  containerMoveSchema.omit({ mutationId: true }),
]);
type Edit = z.infer<typeof editSchema>;
export type HistoryNode = {
  id: string;
  kind: "folder" | "list";
  name: string;
  parentId: string | null;
};
export type HistoryRecord = { v: 1; edit?: Edit; deleted?: HistoryNode };
export const historyEntities = ["album", "container", "membership"];
export const historyPageSize = maxBatchItems;
export const yesterdayAt = (now: Date) => new Date(now.getTime() - 86_400_000);

// The checked base belongs to the applied edit. Read back the saved values because e.g. names are trimmed.
export function historyRecord(
  change: ChangeInput,
  mutation: Mutation | undefined,
  deleted?: HistoryNode,
): HistoryRecord | null {
  if (!historyEntities.includes(change.entity)) return null;
  if (deleted) return { v: 1, deleted };
  const record: HistoryRecord = { v: 1 };
  if (!mutation) return record;
  const parsed = editSchema.safeParse(mutation);
  if (!parsed.success) return record;
  const edit = parsed.data;
  if (edit.name === "membership.add" || edit.name === "membership.remove") {
    if (
      change.entity === "membership" &&
      membershipKey(edit.args.listId, edit.args.albumId) === change.id
    )
      record.edit = {
        ...edit,
        args: { listId: edit.args.listId.toLowerCase(), albumId: edit.args.albumId.toLowerCase() },
      };
  } else if (
    change.op === "update" &&
    change.data &&
    change.id.toLowerCase() === edit.args.id.toLowerCase() &&
    edit.name.startsWith(change.entity + ".")
  ) {
    const saved: Record<string, unknown> = { ...change.data };
    const args = Object.fromEntries(Object.keys(edit.args).map((k) => [k, saved[k] ?? null]));
    args.id = edit.args.id.toLowerCase();
    if (edit.name === "container.move") {
      record.edit = {
        name: edit.name,
        args: {
          id: edit.args.id.toLowerCase(),
          parentId: edit.args.parentId?.toLowerCase() ?? null,
        },
        base: { parentId: edit.base.parentId?.toLowerCase() ?? null },
      };
    } else record.edit = editSchema.parse({ ...edit, args });
  }
  return record;
}

const sequenceSchema = z.int().positive();
export const undoSelectionSchema = z
  .object({
    mutationId: z.uuid({ version: "v7" }),
    batch: z.uuid(),
    selected: z
      .array(z.object({ seq: sequenceSchema, target: z.string() }))
      .min(1)
      .max(maxBatchItems),
  })
  .strict()
  .refine(({ selected }) => new Set(selected.map((item) => item.seq)).size === selected.length);
export type UndoSelection = z.infer<typeof undoSelectionSchema>;
export const undoResultsSchema = z.array(
  z.object({ seq: sequenceSchema, message: z.string(), saved: z.boolean() }),
);
export const undoReceiptSchema = z.object({ batch: z.uuid(), results: undoResultsSchema });
export const historyPageSchema = z.object({
  next: sequenceSchema.nullable(),
  items: z.array(
    z.object({
      seq: sequenceSchema,
      batch: z.string(),
      at: z.iso.datetime(),
      target: z.string(),
      details: z.array(z.string()),
      reason: z.string().nullable(),
    }),
  ),
});
export type HistoryPage = z.infer<typeof historyPageSchema>;
export const yesterdaySchema = z.object({
  at: z.iso.datetime(),
  partial: z.boolean(),
  items: z.array(
    z.object({ id: z.uuid(), path: z.string(), count: z.int().nonnegative().nullable() }),
  ),
});
export type Yesterday = z.infer<typeof yesterdaySchema>;
export type HistoryEntry = {
  entity: string;
  entityId: string;
  seq: number;
  op: string;
  history: HistoryRecord | null;
  createdAt: Date;
  batchId: string | null;
  mutationId: string | null;
  newer: boolean;
};
export function historyIds(row: Pick<HistoryEntry, "entity" | "entityId">) {
  if (row.entity === "membership") {
    const [containerId, albumId] = row.entityId.split(":");
    return { containerId, albumId };
  }
  return row.entity === "container"
    ? { containerId: row.entityId, albumId: undefined }
    : { albumId: row.entityId, containerId: undefined };
}
type PositionChange = { id: string; seq: number; mutationId: string | null };
export function historyPosition({ history }: HistoryEntry) {
  const edit = history?.edit;
  if (edit?.name === "membership.add") return positionKey(edit.args.listId, edit.args.albumId);
  if (edit?.name === "membership.remove") return positionKey("unsorted", edit.args.albumId);
  if (edit?.name === "container.move")
    return positionKey(edit.args.parentId ?? "root", edit.args.id);
  return undefined;
}
function siblingKey(parent: string | null, name: string) {
  return (parent ?? "root") + ":" + nameKey(name);
}
export function historyContext(
  groups: (HistoryNode & { shared: boolean })[],
  records: { id: string; title: string; artist: string }[],
  positions: PositionChange[],
) {
  return {
    albums: new Map(records.map((a) => [a.id, a])),
    nodes: new Map(groups.map((g) => [g.id, g])),
    shared: new Set(groups.filter((g) => g.shared).map((g) => g.id)),
    places: new Map(positions.map((p) => [p.id, p])),
    names: new Map(groups.map((g) => [siblingKey(g.parentId, g.name), g.id])),
    tree: treeOf(groups),
  };
}
type Context = ReturnType<typeof historyContext>;
function path(id: string | null, nodes: ReadonlyMap<string, HistoryNode>) {
  if (id === null) return "Collection";
  return proposalLabel({ containerId: id }, undefined, nodes.get(id), nodes);
}
function sharedPath(id: string | null, { tree, shared }: Context) {
  if (id === null) return false;
  const chain = chainOf(tree, id);
  if (chain.some((nodeId) => shared.has(nodeId))) return true;
  const top = chain.at(-1);
  const root = top === undefined ? undefined : tree.byId.get(top);
  return !root || root.parentId !== null;
}
function reversal(edit: Edit): Mutation {
  const mutationId = uuidv7();
  if (edit.name === "membership.add" || edit.name === "membership.remove")
    return {
      mutationId,
      name: edit.name === "membership.add" ? "membership.remove" : "membership.add",
      args: edit.args,
    };
  const { id, ...current } = edit.args;
  const inverse = editSchema.parse({ name: edit.name, args: { id, ...edit.base }, base: current });
  return { ...inverse, mutationId };
}
const unavailable = "This item is in Trash or no longer available.";
const sharing = "This could change who has access. Review sharing first.";
export function reviewHistory(row: HistoryEntry, ctx: Context) {
  const { albumId, containerId } = historyIds(row);
  const album = albumId ? ctx.albums.get(albumId) : undefined;
  const group = containerId ? ctx.nodes.get(containerId) : undefined;
  const item = proposalLabel(
    { ...(albumId ? { albumId } : {}), ...(containerId ? { containerId } : {}) },
    album,
    group,
    ctx.nodes,
  );
  const edit = row.history?.v === 1 ? row.history.edit : undefined;
  const subject =
    row.entity === "membership"
      ? "List entry"
      : row.entity === "album"
        ? "Album"
        : "Folder or list";
  const verb = row.op === "insert" ? "added" : row.op === "delete" ? "removed" : "changed";
  let details = [subject + " " + verb];
  let reason: string | null = !item
    ? unavailable
    : !edit
      ? "This change cannot be undone here."
      : row.newer
        ? "This item changed again. The later edit is kept."
        : null;
  const place = ctx.places.get(historyPosition(row) ?? "");
  if (!reason && place && place.seq > row.seq && place.mutationId !== row.mutationId)
    reason = "This item was rearranged later. Its new place is kept.";
  if (!reason && group && (edit?.name === "container.move" || edit?.name === "container.rename")) {
    const parent = edit.name === "container.move" ? edit.base.parentId : group.parentId;
    const name = edit.name === "container.rename" ? edit.base.name : group.name;
    const taken = ctx.names.get(siblingKey(parent, name));
    if (taken && taken !== group.id)
      reason = "Another folder or list already uses this name there.";
    if (edit.name === "container.move" && moveProblem(ctx.tree, group.id, parent))
      reason = "This move would create a cycle or exceed the folder depth limit.";
  }
  let target = item ?? subject;
  if (item && edit) {
    if (edit.name === "container.move") {
      const from = path(edit.base.parentId, ctx.nodes);
      const to = path(edit.args.parentId, ctx.nodes);
      details = [
        "Moved from " +
          (from ?? "an unavailable folder") +
          " to " +
          (to ?? "an unavailable folder"),
      ];
      if (!from || !to) reason = unavailable;
      else if (sharedPath(edit.args.id, ctx) || sharedPath(edit.base.parentId, ctx))
        reason = sharing;
      target = item + " (" + (from ?? "unavailable") + ")";
    } else {
      details = proposalDetails(edit);
      if (edit.name === "membership.add" || edit.name === "membership.remove") {
        details = [
          edit.name === "membership.add" ? "Added to this list" : "Removed from this list",
        ];
        if (sharedPath(edit.args.listId, ctx)) reason = sharing;
      }
    }
  }
  return {
    item: {
      seq: row.seq,
      batch: row.batchId ?? row.mutationId ?? String(row.seq),
      at: row.createdAt.toISOString(),
      target,
      details,
      reason,
    },
    inverse: !reason && edit ? reversal(edit) : undefined,
  };
}

// A stale review cannot retarget another account or a different batch.
export function planUndo(
  { batch, selected }: UndoSelection,
  rows: HistoryEntry[],
  context: Context,
) {
  const plans = new Map(rows.map((row) => [row.seq, reviewHistory(row, context)]));
  if ([...plans.values()].some((p) => p.item.batch !== batch)) return undefined;
  return selected
    .toSorted((a, b) => b.seq - a.seq)
    .map(({ seq, target }) => {
      const plan = plans.get(seq);
      if (!plan) return { seq, message: "This change has expired or is unavailable." };
      if (plan.item.reason) return { seq, message: plan.item.reason };
      if (plan.item.target !== target)
        return { seq, message: "The destination changed. Check the latest history." };
      return { seq, inverse: plan.inverse };
    });
}
export function replayUndo(selection: UndoSelection, result: unknown) {
  const receipt = undoReceiptSchema.safeParse(result);
  if (!receipt.success || receipt.data.batch !== selection.batch) return undefined;
  const keys = new Set(selection.selected.map((s) => s.seq));
  return keys.size === receipt.data.results.length &&
    receipt.data.results.every((r) => keys.has(r.seq))
    ? receipt.data.results
    : undefined;
}

// Read changes newest first. The database aggregates membership deltas per list, independent of order.
export function organizationAt(
  at: Date,
  retained: (HistoryNode & { trashedAt: Date | null })[],
  counts: Map<string, number>,
  changes: Pick<HistoryEntry, "entityId" | "op" | "history">[],
  partial: boolean,
): Yesterday {
  const kept = new Set(retained.map((r) => r.id));
  const nodes = new Map<string, HistoryNode>(
    retained.filter((r) => !r.trashedAt).map((r) => [r.id, r]),
  );
  for (const { entityId: id, op, history } of changes) {
    if (op === "insert") {
      nodes.delete(id);
      continue;
    }
    if (!kept.has(id) || history?.v !== 1) {
      partial = true;
      nodes.delete(id);
      continue;
    }
    if (op === "delete") {
      if (history.deleted) nodes.set(id, history.deleted);
      else partial = true;
      continue;
    }
    const node = nodes.get(id);
    if (!node) {
      partial = true;
      continue;
    }
    const edit = history.edit;
    if (edit?.name === "container.move" || edit?.name === "container.rename")
      nodes.set(id, { ...node, ...edit.base });
  }
  const items: Yesterday["items"] = [];
  for (const node of nodes.values()) {
    const name = path(node.id, nodes);
    const count = counts.get(node.id) ?? 0;
    if (!name || count < 0) {
      partial = true;
      continue;
    }
    items.push({ id: node.id, path: name, count: node.kind === "list" ? count : null });
  }
  return {
    at: at.toISOString(),
    partial,
    items: items.toSorted((a, b) => a.path.localeCompare(b.path)),
  };
}
