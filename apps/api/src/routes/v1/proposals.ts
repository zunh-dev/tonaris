import { Elysia } from "elysia";
import { z } from "zod";

import { type Database, reviewProposal } from "@tonaris/db";
import {
  problemSchema,
  proposalSchema,
  proposalDecisionSchema,
  type ProposalDecision,
} from "@tonaris/domain";

import type { SessionGuard } from "../../auth/plugin";
import { ProblemError } from "../../problem";
import type { Mutations } from "../../sync/runner";

export function proposalRoutes(
  session: SessionGuard,
  { db, mutations }: { db: Database; mutations: Mutations },
) {
  const path = z.object({ id: z.uuid() });
  const response = {
    200: proposalSchema,
    401: problemSchema,
    404: problemSchema,
    422: problemSchema,
  };
  async function review(userId: string, id: string, decision?: ProposalDecision) {
    const { view, executed } = await reviewProposal(db, userId, id, decision);
    if (!view)
      throw new ProblemError(404, "not_found", "This proposal has expired or is unavailable.");
    if (view === "missing")
      throw new ProblemError(
        422,
        "validation_failed",
        "A selected item is no longer available. Leave it out and try again.",
      );
    if (view === "invalid")
      throw new ProblemError(422, "validation_failed", "Choose edits and their prerequisites.");
    for (const done of executed) mutations.announce(userId, done);
    return view;
  }
  return new Elysia()
    .use(session)
    .get(
      "/proposals/:id",
      {
        signedIn: true,
        params: path,
        response,
        detail: {
          summary: "Review proposed collection edits",
          operationId: "getProposal",
          tags: ["approvals"],
        },
      },
      ({ params, account }) => review(account.id, params.id),
    )
    .post(
      "/proposals/:id/decision",
      {
        signedIn: true,
        params: path,
        body: proposalDecisionSchema,
        response,
        detail: {
          summary: "Apply selected edits or discard a proposal",
          operationId: "decideProposal",
          tags: ["approvals"],
        },
      },
      ({ params, account, body }) => review(account.id, params.id, body),
    );
}
