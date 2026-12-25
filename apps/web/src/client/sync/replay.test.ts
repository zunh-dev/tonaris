// Portable trace (TS-28). Exercise the actual engine and sender with scripted
// responses. A rejected fetch would be retried, so assert requests separately.
import { expect, test } from "bun:test";

import { mutationSchema, streamLiveSchema, streamResetSchema } from "@tonaris/domain";
import trace from "@tonaris/domain/fixtures/sync.json";

import { createSyncEngine } from "./engine";
import { createOutbox } from "./outbox";
import { entrySender } from "./transport";

test("the web engine replays the native sync trace", async () => {
  const requests: number[] = [];
  const titles: string[] = [];
  let loads = 0;
  for (const step of trace.streams) {
    if (step.end === "reset")
      expect(streamResetSchema.parse(step.payload).reason).toBe("cursor_expired");
    if (step.end === "live")
      expect(streamLiveSchema.parse(step.payload).seq).toBe(trace.expected.seq);
  }
  const engine = createSyncEngine({
    apiUrl: "https://test.invalid",
    backoff: { minMs: 1, maxMs: 2 },
    fetch: (url, init) => {
      if (url.endsWith("/bootstrap"))
        return Promise.resolve(Response.json(trace.snapshots[loads++]));
      const step = trace.streams[requests.length];
      requests.push(Number(new URL(url).searchParams.get("after")));
      if (!step) return Promise.resolve(new Response(null, { status: 401 }));
      const frames = step.changes.map(
        (row) => "id: " + row.seq + "\nevent: change\ndata: " + JSON.stringify(row) + "\n\n",
      );
      if (step.payload)
        frames.push("event: " + step.end + "\ndata: " + JSON.stringify(step.payload) + "\n\n");
      return Promise.resolve(
        new Response(
          new ReadableStream({
            start(controller) {
              controller.enqueue(new TextEncoder().encode(frames.join("")));
              if (step.end === "live" || step.end === "gap")
                init?.signal?.addEventListener("abort", () => {
                  if (controller.desiredSize !== null) controller.close();
                });
              else controller.close();
            },
          }),
        ),
      );
    },
  });
  engine.register({
    reset(snapshot) {
      for (const album of snapshot.albums) titles.push(album.title);
    },
    apply(changes) {
      for (const row of changes)
        if (row.entity === "album" && row.data) titles.push(row.data.title);
    },
  });
  const done = new Promise<void>((resolve) =>
    engine.onStatus((status) => {
      if (status === "live" || status === "signed_out") resolve();
    }),
  );
  try {
    engine.start();
    await done;
    expect(requests).toEqual(trace.streams.map((step) => step.after));
    expect(loads).toBe(trace.snapshots.length);
    expect(titles).toEqual(trace.expected.titles);
    expect(engine.seq).toBe(trace.expected.seq);
  } finally {
    engine.stop();
  }
});

test("interrupted writes keep the envelope, conflicts and future errors are final", async () => {
  const answers: string[] = [];
  for (const write of trace.writes) {
    const mutation = mutationSchema.parse(write.mutation);
    const bodies: unknown[] = [];
    for (const reply of write.responses) {
      if (reply.status === 200)
        expect(reply.body).toMatchObject({ mutationId: mutation.mutationId });
    }
    const send = entrySender("https://test.invalid", (_url, init) => {
      const reply = write.responses[bodies.length];
      if (typeof init?.body !== "string") throw new Error("Missing JSON body");
      bodies.push(JSON.parse(init.body));
      if (!reply)
        return Promise.resolve(
          Response.json(
            {
              code: "validation_failed",
              status: 422,
              type: "about:blank",
              title: "Unexpected retry",
            },
            { status: 422 },
          ),
        );
      if (!reply.status) return Promise.reject(new Error("lost reply"));
      return Promise.resolve(Response.json(reply.body, { status: reply.status }));
    });
    const outbox = createOutbox({
      send,
      backoff: { minMs: 1, maxMs: 2 },
      onState: (_, state) => {
        if (state === "unconfirmed") answers.push(state);
      },
    });
    try {
      // oxlint-disable-next-line no-await-in-loop
      const [outcome] = await outbox.enqueue([{ key: "record", mutation }]);
      if (!outcome) answers.push("unconfirmed");
      else if (outcome.status === "conflict") {
        const field = outcome.conflicts[0];
        answers.push(["conflict", field?.current, field?.attempted].join(":"));
      } else if (outcome.status === "failed")
        answers.push(["failed", outcome.code, outcome.problem.detail].join(":"));
      else answers.push(outcome.status);
    } finally {
      outbox.stop();
    }
    expect(bodies).toEqual(write.responses.map(() => write.mutation));
  }
  expect(answers).toEqual(trace.expected.answers);
});
