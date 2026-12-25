// Private history (FR-09.6). Only read the extra columns here. Stream clients still receive ordinary changes.
import { and, count, desc, eq, gt, inArray, isNotNull, isNull, lt, sql } from "drizzle-orm";

import {
  historyContext,
  historyPosition,
  planUndo,
  replayUndo,
  mutationTooOld,
  outcomeSchema,
  historyEntities,
  historyIds,
  historyPageSize,
  organizationAt,
  proposalOutcome,
  reviewHistory,
  syncRetentionMs,
  yesterdayAt,
  type HistoryEntry,
  type HistoryPage,
  type Principal,
  type UndoSelection,
} from "@tonaris/domain";

import { readSnapshot, type Database, type Transaction } from "./client";
import {
  albums,
  changeLog,
  containers,
  memberships,
  mutations,
  shareGrants,
  shareLinks,
} from "./schema";
import { executeMutation, headSeq, lockAccount, type ExecutedMutation } from "./sync";

const nodeColumns = {
  id: containers.id,
  kind: containers.kind,
  name: containers.name,
  parentId: containers.parentId,
};

function entries(
  tx: Transaction,
  owner: string,
  filter: { before?: number | undefined; selected?: number[] },
) {
  const c = changeLog;
  return tx
    .select({
      seq: c.seq,
      entity: c.entity,
      entityId: sql<string>`lower(${c}.entity_id)`,
      op: c.op,
      batchId: c.batchId,
      mutationId: c.mutationId,
      history: c.history,
      createdAt: c.createdAt,
      newer: sql<boolean>`exists(select 1 from ${c} newer where newer.account_id = ${c}.account_id
      and newer.entity = ${c}.entity and lower(newer.entity_id) = lower(${c}.entity_id) and newer.seq > ${c}.seq)`,
    })
    .from(c)
    .where(
      and(
        eq(c.accountId, owner),
        gt(c.createdAt, new Date(Date.now() - syncRetentionMs)),
        isNotNull(c.history),
        inArray(c.entity, historyEntities),
        filter.before ? lt(c.seq, filter.before) : undefined,
        filter.selected ? inArray(c.seq, filter.selected) : undefined,
      ),
    )
    .orderBy(desc(c.seq))
    .limit(historyPageSize + 1);
}

async function targets(tx: Transaction, owner: string, rows: HistoryEntry[]) {
  const ids = rows.map(historyIds);
  const records = await tx
    .select({ id: albums.id, artist: albums.artistCredit, title: albums.title })
    .from(albums)
    .where(
      and(
        eq(albums.ownerId, owner),
        isNull(albums.trashedAt),
        inArray(
          albums.id,
          ids.flatMap((t) => t.albumId ?? []),
        ),
      ),
    );
  const groups = ids.some((t) => t.containerId)
    ? await tx
        .select({
          ...nodeColumns,
          shared: sql<boolean>`exists(select 1 from ${shareLinks} l
    where l.container_id=${containers}.id and l.revoked_at is null)
    or exists(select 1 from ${shareGrants} g where g.container_id=${containers}.id and g.status in ('accepted','pending'))`,
        })
        .from(containers)
        .where(and(eq(containers.ownerId, owner), isNull(containers.trashedAt)))
    : [];
  const keys = rows.flatMap((row) => historyPosition(row) ?? []);
  const c = changeLog;
  const key = sql<string>`lower(${c.entityId})`;
  const places = keys.length
    ? await tx
        .selectDistinctOn([key], { id: key, seq: c.seq, mutationId: c.mutationId })
        .from(c)
        .where(and(eq(c.accountId, owner), eq(c.entity, "position"), inArray(key, keys)))
        .orderBy(key, desc(c.seq))
    : [];
  return historyContext(groups, records, places);
}

export function collectionHistory(
  db: Database,
  owner: string,
  before?: number,
): Promise<HistoryPage> {
  return readSnapshot(db, async (tx) => {
    const rows = await entries(tx, owner, { before });
    const more = rows.length > historyPageSize;
    if (more) rows.pop();
    const context = await targets(tx, owner, rows);
    return {
      next: more ? (rows.at(-1)?.seq ?? null) : null,
      items: rows.map((row) => reviewHistory(row, context).item),
    };
  });
}

export function undoHistory(
  db: Database,
  principal: Extract<Principal, { kind: "user" }>,
  selection: UndoSelection,
) {
  const owner = principal.userId;
  const { mutationId, selected, batch } = selection;
  return db.transaction(async (tx) => {
    await lockAccount(tx, owner);
    const [existing] = await tx
      .select({ account: mutations.accountId, name: mutations.name, result: mutations.result })
      .from(mutations)
      .where(eq(mutations.id, mutationId));
    if (existing) {
      if (existing.account !== owner || existing.name !== "history.undo") return undefined;
      const outcome = outcomeSchema.parse(existing.result);
      const results =
        outcome.status === "confirmed" ? replayUndo(selection, outcome.result) : undefined;
      return results ? { results, executed: [] } : undefined;
    }
    const now = new Date();
    if (mutationTooOld(mutationId, now)) return undefined;
    const rows = await entries(tx, owner, { selected: selected.map((item) => item.seq) });
    const context = await targets(tx, owner, rows);
    const plans = planUndo(selection, rows, context);
    if (!plans) return undefined;
    const executed: ExecutedMutation[] = [];
    const results = [];
    for (const plan of plans) {
      const { seq } = plan;
      if (!plan.inverse) {
        results.push({ seq, saved: false, message: plan.message ?? "This change is unavailable." });
        continue;
      }
      // A savepoint per item, in reverse order under the same owner lock.
      // oxlint-disable-next-line no-await-in-loop
      const done = await executeMutation(tx, principal, plan.inverse, undefined, {
        batchId: mutationId,
      });
      executed.push(done);
      const outcome = done.result.outcome;
      const saved = outcome.status === "confirmed" && done.changes.length > 0;
      results.push({
        seq,
        saved,
        message: saved
          ? "Undone"
          : outcome.status === "confirmed"
            ? "Already changed."
            : proposalOutcome(outcome),
      });
    }
    // The receipt and all successful compensations commit together. A lost response can be replayed (TS-22).
    await tx.insert(mutations).values({
      id: mutationId,
      accountId: owner,
      principal: "user:" + principal.client,
      name: "history.undo",
      status: "confirmed",
      receivedAt: now,
      completedAt: new Date(),
      result: { status: "confirmed", seq: await headSeq(tx, owner), result: { batch, results } },
    });
    return { results, executed };
  });
}

export function yesterdayOrganization(db: Database, owner: string, now = new Date()) {
  return readSnapshot(db, async (tx) => {
    const at = yesterdayAt(now);
    const groups = await tx
      .select({ ...nodeColumns, trashedAt: containers.trashedAt })
      .from(containers)
      .where(eq(containers.ownerId, owner));
    const sizes = await tx
      .select({ id: memberships.listId, n: count() })
      .from(memberships)
      .innerJoin(containers, eq(memberships.listId, containers.id))
      .innerJoin(albums, eq(memberships.albumId, albums.id))
      .where(
        and(eq(memberships.ownerId, owner), isNull(containers.trashedAt), isNull(albums.trashedAt)),
      )
      .groupBy(memberships.listId);
    const counts = new Map(sizes.map(({ id, n }) => [id, n]));
    const c = changeLog;
    const recent = and(eq(c.accountId, owner), gt(c.createdAt, at));
    const moves = await tx
      .select({ entityId: sql<string>`lower(${c}.entity_id)`, op: c.op, history: c.history })
      .from(c)
      .where(and(recent, eq(c.entity, "container")))
      .orderBy(desc(c.seq));
    // Membership keys are listId:albumId. Omit permanent deletions even when their log rows still exist.
    const list = sql<string>`lower(split_part(${c.entityId}, ':', 1))`;
    const deltas = await tx
      .select({
        id: list,
        missing: sql<boolean>`bool_or(${albums.id} is null or ${c.history} is null)`,
        delta:
          sql`sum(case when ${albums.id} is null or ${c.history} is null then 0 when ${c.op}='delete' then 1 when ${c.op}='insert' then -1 else 0 end)`.mapWith(
            Number,
          ),
      })
      .from(c)
      .leftJoin(
        albums,
        and(
          eq(albums.ownerId, owner),
          sql`${albums.id}::text = lower(split_part(${c.entityId}, ':', 2))`,
        ),
      )
      .where(and(recent, eq(c.entity, "membership")))
      .groupBy(list);
    for (const { id, delta } of deltas) counts.set(id, (counts.get(id) ?? 0) + delta);
    return organizationAt(
      at,
      groups,
      counts,
      moves,
      deltas.some((d) => d.missing),
    );
  });
}
