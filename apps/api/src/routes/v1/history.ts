import { Elysia } from "elysia";
import { z } from "zod";

import { collectionHistory, undoHistory, yesterdayOrganization, type Database } from "@tonaris/db";
import {
  historyPageSchema,
  problemSchema,
  undoResultsSchema,
  undoSelectionSchema,
  yesterdaySchema,
} from "@tonaris/domain";

import type { SessionGuard } from "../../auth/plugin";
import { ProblemError } from "../../problem";
import type { RequestLimiter } from "../../request-limits";
import type { Mutations } from "../../sync/runner";

export function historyRoutes(
  session: SessionGuard,
  { db, mutations, limiter }: { db: Database; mutations: Mutations; limiter: RequestLimiter },
) {
  const errors = { 401: problemSchema, 422: problemSchema };
  return new Elysia()
    .use(session)
    .get(
      "/history",
      {
        signedIn: true,
        query: z.object({ before: z.coerce.number().int().positive().optional() }),
        response: { 200: historyPageSchema, ...errors },
        detail: {
          summary: "Review recent collection changes",
          operationId: "getHistory",
          tags: ["sync"],
        },
      },
      ({ account, query }) => collectionHistory(db, account.id, query.before),
    )
    .get(
      "/history/organization",
      {
        signedIn: true,
        response: { 200: yesterdaySchema, ...errors },
        detail: {
          summary: "Inspect collection organization 24 hours ago",
          operationId: "getOrganization",
          tags: ["sync"],
        },
      },
      ({ account }) => yesterdayOrganization(db, account.id),
    )
    .post(
      "/history/undo",
      {
        signedIn: true,
        body: undoSelectionSchema,
        response: { 200: undoResultsSchema, ...errors, 429: problemSchema },
        detail: {
          summary: "Undo selected changes from one batch",
          operationId: "undoHistory",
          tags: ["sync"],
        },
      },
      async ({ account, principal, body }) => {
        limiter.mutation(account.id);
        const result = await undoHistory(db, principal, body);
        if (!result)
          throw new ProblemError(
            422,
            "validation_failed",
            "Check the latest history and choose changes from one batch.",
          );
        for (const done of result.executed) mutations.announce(account.id, done);
        return result.results;
      },
    );
}
