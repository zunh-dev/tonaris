import { and, eq, inArray, isNull } from "drizzle-orm";

import {
  mcpModeOf,
  proposalChangesSchema,
  proposalSchema,
  proposalDetails,
  proposalTarget,
  proposalOutcome,
  selectionValid,
  uuidv7,
  type McpPrincipal,
  type ProposalChanges,
  type ProposalDecision,
  type Proposal,
} from "@tonaris/domain";

import type { Database, Transaction } from "./client";
import { claimOperation } from "./mcp-writes";
import { albums, containers, oauthClients, oauthConsents, proposals } from "./schema";
import { executeBatch, executeMutation, lockCollections, type ExecutedMutation } from "./sync";

async function targets(tx: Transaction, owner: string, changes: ProposalChanges) {
  const ids = changes.map(({ edit }) => proposalTarget(edit));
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
  const groups = await tx
    .select({ id: containers.id, name: containers.name, kind: containers.kind })
    .from(containers)
    .where(
      and(
        eq(containers.ownerId, owner),
        isNull(containers.trashedAt),
        inArray(
          containers.id,
          ids.flatMap((t) => t.containerId ?? []),
        ),
      ),
    );
  const byId = new Map(records.map((row) => [row.id, row]));
  const nodes = new Map(groups.map((row) => [row.id, row]));
  return ids.map(({ albumId, containerId }) => {
    const album = albumId ? byId.get(albumId) : undefined;
    const group = containerId ? nodes.get(containerId) : undefined;
    if ((albumId && !album) || (containerId && !group) || (album && group && group.kind !== "list"))
      return undefined;
    return [album && `${album.artist} / ${album.title}`, group?.name].filter(Boolean).join(" in ");
  });
}

export async function proposeChanges(
  db: Database,
  principal: McpPrincipal,
  changes: ProposalChanges,
  key: string,
  requestHash: string,
  batchIds: (id: string, n: number) => string[],
) {
  if (principal.mode !== "manage") return undefined;
  return db.transaction(async (tx) => {
    const [grant] = await tx
      .select({ scopes: oauthConsents.scopes, name: oauthClients.name })
      .from(oauthConsents)
      .innerJoin(oauthClients, eq(oauthClients.clientId, oauthConsents.clientId))
      .where(
        and(eq(oauthConsents.id, principal.grantId), eq(oauthConsents.userId, principal.userId)),
      )
      .for("share", { of: oauthConsents });
    if (!grant || mcpModeOf(grant.scopes) !== "manage") return undefined;
    const claimed = await claimOperation(tx, {
      grantId: principal.grantId,
      key,
      requestHash,
      batchId: uuidv7(),
      items: changes.length,
    });
    if (claimed.status === "reused") return "reused" as const;
    const id = claimed.batchId;
    if (claimed.status === "again") {
      const [row] = await tx.select().from(proposals).where(eq(proposals.id, id));
      return row && row.expiresAt > new Date() ? row.view : undefined;
    }
    const names = await targets(tx, principal.userId, changes);
    if (names.some((name) => !name)) return undefined;
    const expiresAt = new Date(Date.now() + 24 * 60 * 60 * 1000);
    const ids = batchIds(id, changes.length);
    const view: Proposal = {
      id,
      clientName: grant.name,
      expiresAt: expiresAt.toISOString(),
      state: "pending",
      items: changes.map(({ edit, after = [] }, i) => ({
        id: ids[i] ?? "",
        target: names[i] ?? "",
        details: proposalDetails(edit),
        after,
        outcome: null,
      })),
    };
    await tx.insert(proposals).values({ id, grantId: principal.grantId, view, changes, expiresAt });
    return view;
  });
}

export async function reviewProposal(
  db: Database,
  userId: string,
  id: string,
  decision?: ProposalDecision,
) {
  const executed: ExecutedMutation[] = [];
  const reviewed = await db.transaction(async (tx) => {
    const [row] = await tx
      .select({ draft: proposals, scopes: oauthConsents.scopes })
      .from(proposals)
      .innerJoin(oauthConsents, eq(oauthConsents.id, proposals.grantId))
      .where(and(eq(proposals.id, id), eq(oauthConsents.userId, userId)))
      .for("update");
    if (!row || mcpModeOf(row.scopes) !== "manage" || row.draft.expiresAt <= new Date())
      return undefined;
    const draft = row.draft;
    const view = proposalSchema.parse(draft.view);
    if (!decision || view.state !== "pending") return view;
    if (decision.decision === "discard") view.state = "discarded";
    else {
      const changes = proposalChangesSchema.parse(draft.changes);
      if (!selectionValid(changes, decision.selected)) return "invalid" as const;
      const ids = view.items.map((item) => item.id);
      const selected = changes.flatMap(({ edit, after = [] }, i) =>
        decision.selected.includes(i + 1)
          ? [{ ...edit, mutationId: ids[i] ?? "", dependsOn: after.map((n) => ids[n - 1] ?? "") }]
          : [],
      );
      await lockCollections(tx, userId, selected);
      if (draft.expiresAt <= new Date()) return undefined;
      const names = await targets(
        tx,
        userId,
        changes.filter((_, i) => decision.selected.includes(i + 1)),
      );
      if (names.some((name) => !name)) return "missing" as const;
      const principal: McpPrincipal = {
        kind: "mcp",
        mode: "manage",
        userId,
        grantId: draft.grantId,
      };
      const result = await executeBatch(
        tx,
        principal,
        { batchId: id, items: selected },
        {
          execute: async (mutation) => {
            const done = await executeMutation(tx, principal, mutation);
            executed.push(done);
            return done;
          },
        },
      );
      view.items.forEach((item, i) => {
        item.outcome = proposalOutcome(result.items.find((r) => r.mutationId === ids[i])?.outcome);
      });
      view.state = "finished";
    }
    await tx.update(proposals).set({ view }).where(eq(proposals.id, id));
    return view;
  });
  return { view: reviewed, executed };
}
