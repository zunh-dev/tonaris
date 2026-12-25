// What the transport makes of an answer (TS-22, TON-45): a capture still running is no answer yet, so the outbox sends
// the entry again; any other refusal with a problem fails the writes.

import { describe, expect, test } from "bun:test";

import { failure, uuidv7 } from "@tonaris/domain";

import type { OutboxEntry } from "./persistence";
import { entrySender } from "./transport";

const entry: OutboxEntry = {
  id: uuidv7(),
  tab: "tab",
  lane: "capture",
  createdAt: 1,
  items: [
    {
      key: "a",
      mutation: {
        mutationId: uuidv7(),
        name: "album.capture",
        args: {
          albumId: uuidv7(),
          link: "https://open.spotify.com/album/1KQ1Pf4ikoK1jBbOtOHvOv",
          listId: null,
        },
      },
    },
  ],
};

/** A fetch answering every request with `problem`. */
const answering = (problem: ReturnType<typeof failure>["problem"]) => () =>
  Promise.resolve(
    new Response(JSON.stringify(problem), {
      status: problem.status,
      headers: { "content-type": "application/problem+json" },
    }),
  );

describe("entrySender (TS-22)", () => {
  test("a capture still running is no answer yet", async () => {
    const running = failure("in_progress", "This change is still being saved.").problem;
    const sent = await entrySender("http://api", answering(running))(entry);
    expect("unanswered" in sent).toBe(true);
  });

  test("any other refusal fails the writes", async () => {
    const refused = failure("validation_failed", "No.").problem;
    const sent = await entrySender("http://api", answering(refused))(entry);
    expect(sent).toEqual({
      answered: [{ status: "failed", code: "validation_failed", problem: refused }],
    });
  });
});

const send = (body: unknown, status = 200) =>
  entrySender("http://api", () => Promise.resolve(Response.json(body, { status })));

describe("a failure code added to v1 (TS-09)", () => {
  const problem = {
    ...failure("validation_failed", "Try a different title.").problem,
    code: "new_error",
  };
  const item = { mutationId: uuidv7(), outcome: { status: "failed", code: problem.code, problem } };
  const fallback = {
    status: "failed",
    code: "internal_error",
    problem: { ...problem, code: "internal_error" },
  } as const;
  test("a refusal and an individual answer keep the problem and finish the write", async () => {
    expect(await send(problem, 422)(entry)).toEqual({ answered: [fallback] });
    expect(await send(item)(entry)).toEqual({ answered: [fallback] });
  });
  test("a batch keeps the other answers in order", async () => {
    const known = failure("unsupported_link", "Unsupported.");
    const batch = { batchId: entry.id, items: [item, { mutationId: uuidv7(), outcome: known }] };
    expect(await send(batch)({ ...entry, items: [...entry.items, ...entry.items] })).toEqual({
      answered: [fallback, known],
    });
  });
  test("malformed codes and incomplete problems are still unanswered", async () => {
    await Promise.all(
      [{ ...problem, code: 7 }, { ...problem, code: "" }, { code: "new_error" }].map(
        async (body) => {
          expect(await send(body, 422)(entry)).toHaveProperty("unanswered");
          expect(
            await send({ ...item, outcome: { ...item.outcome, problem: body } })(entry),
          ).toHaveProperty("unanswered");
        },
      ),
    );
  });
});
