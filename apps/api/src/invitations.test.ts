// Sharing invitations through the API (FR-07.4–FR-07.6; DS-66, TS-33, TS-72): the email to the recipient's current
// address with its delivery recorded, a failure kept for Resend, no second email on a replay, the inbox and the email's
// page for the recipient and anyone else, and accepting into access.

import { afterEach, beforeEach, describe, expect, test } from "bun:test";

import { findMutationResult, jobs, shareGrants } from "@tonaris/db";
import { canReadContainer } from "@tonaris/db/testing";
import {
  invitationListSchema,
  invitationStateSchema,
  mutationResultSchema,
  shareSettingsSchema,
  uuidv7,
  type Mutation,
  type MutationResult,
} from "@tonaris/domain";

import { emailJob, emailJobKind } from "./email/outbox";
import { saveInvitation } from "./invitations";
import { startJobWorker } from "./jobs/worker";
import { createTestApp } from "./testing";

let t: Awaited<ReturnType<typeof createTestApp>>;
let denis: string;
let ownerId: string;
let anna: { id: string; cookie: string };
const annaEmail = "anna@example.com";

beforeEach(async () => {
  t = await createTestApp();
  ({ cookie: denis, id: ownerId } = await t.signIn("denis@example.com"));
  anna = await t.signIn(annaEmail);
});

afterEach(async () => {
  await t.drop();
});

type Unsent = Mutation extends infer M
  ? M extends Mutation
    ? Omit<M, "mutationId">
    : never
  : never;

async function send(
  mutation: Unsent,
  as: string,
  mutationId = uuidv7(),
): Promise<MutationResult["outcome"]> {
  const response = await t.call("/v1/mutations", {
    json: { mutationId, ...mutation },
    headers: { cookie: as },
  });
  expect(response.status).toBe(200);
  return mutationResultSchema.parse(await response.json()).outcome;
}

async function createList() {
  await send({ name: "account.setDisplayName", args: { displayName: "Denis" } }, denis);
  const doom = uuidv7();
  await send(
    { name: "container.create", args: { id: doom, kind: "list", parentId: null, name: "Doom" } },
    denis,
  );
  return doom;
}
async function shared(): Promise<{ doom: string; grantId: string }> {
  const doom = await createList();
  const grantId = uuidv7();
  await send(
    { name: "share.invite", args: { grantId, containerId: doom, email: annaEmail } },
    denis,
  );
  return { doom, grantId };
}

/** The invitation's delivery as the owner's dialog reads it, once it is no longer sending. */
async function delivery(doom: string): Promise<string | null | undefined> {
  for (let attempt = 0; attempt < 50; attempt += 1) {
    // oxlint-disable-next-line no-await-in-loop
    const response = await t.call(`/v1/containers/${doom}/sharing`, { headers: { cookie: denis } });
    // oxlint-disable-next-line no-await-in-loop
    const status = shareSettingsSchema.parse(await response.json()).invitations[0]?.emailStatus;
    if (status !== "sending") return status;
    // oxlint-disable-next-line no-await-in-loop
    await Bun.sleep(20);
  }
  return "sending";
}

const state = async (grantId: string, as: string) =>
  invitationStateSchema.parse(
    await (await t.call(`/v1/invitations/${grantId}`, { headers: { cookie: as } })).json(),
  );

describe("delivery (FR-07.5, TS-72)", () => {
  test("a rollback drops the invitation, its outcome and its queued job together", async () => {
    const containerId = await createList();
    const mutationId = uuidv7();
    await t.stopJobs();
    await expect(
      t.db.transaction(async (tx) => {
        const { executed, queued } = await saveInvitation(
          tx,
          { kind: "user", role: "user", userId: ownerId, client: "web" },
          {
            name: "share.invite",
            mutationId,
            args: { grantId: uuidv7(), containerId, email: annaEmail },
          },
          t.config.webOrigin,
        );
        expect(executed.result.outcome.status).toBe("confirmed");
        expect(queued).toBe(true);
        expect(
          (await tx.select().from(jobs)).filter((job) => job.kind === emailJobKind),
        ).toHaveLength(1);
        throw new Error("test rollback");
      }),
    ).rejects.toThrow("test rollback");
    expect(await t.db.select().from(shareGrants)).toHaveLength(0);
    expect(await findMutationResult(t.db, ownerId, mutationId)).toBeUndefined();
    expect(
      (await t.db.select().from(jobs)).filter((job) => job.kind === emailJobKind),
    ).toHaveLength(0);
  });

  test("a replacement worker delivers a committed invitation once even after a replay", async () => {
    await t.stopJobs();
    const containerId = await createList();
    const grantId = uuidv7();
    const invite = {
      name: "share.invite",
      args: { containerId, grantId, email: annaEmail },
    } as const;
    const mutationId = uuidv7();
    const first = await send(invite, denis, mutationId);
    expect(first).toMatchObject({ status: "confirmed", result: { emailing: true } });
    expect(await send(invite, denis, mutationId)).toEqual(first);
    expect(
      await send({ ...invite, args: { ...invite.args, grantId: uuidv7() } }, denis),
    ).toMatchObject({ status: "confirmed", result: { emailing: false } });
    expect(
      (await t.db.select().from(jobs)).filter((job) => job.kind === emailJobKind),
    ).toHaveLength(1);
    const arrived = t.email.next(annaEmail);
    const replacement = startJobWorker(t.db, [emailJob(t.db, t.email)]);
    try {
      expect((await arrived).text).toContain(grantId);
      expect(await delivery(containerId)).toBe("sent");
    } finally {
      await replacement.stop();
    }
    expect(t.email.sent.filter((mail) => mail.template === "share-invitation")).toHaveLength(1);
  });

  test("the recipient's address gets the invitation, linking to its page; the dialog says sent", async () => {
    const arrived = t.email.next(annaEmail);
    const { doom, grantId } = await shared();
    const email = await arrived;
    expect(email.subject).toBe(`Denis invited you to view "Doom" on Tonaris`);
    expect(email.text).toContain(`${t.config.webOrigin}/invitations/${grantId}`);
    expect(email.text).toContain("forwarding it gives no one access");
    expect(await delivery(doom)).toBe("sent");
  });

  test("an invitation to edit says so (FR-07.18)", async () => {
    await send({ name: "account.setDisplayName", args: { displayName: "Denis" } }, denis);
    const doom = uuidv7();
    await send(
      { name: "container.create", args: { id: doom, kind: "list", parentId: null, name: "Doom" } },
      denis,
    );
    const arrived = t.email.next(annaEmail);
    await send(
      {
        name: "share.invite",
        args: { grantId: uuidv7(), containerId: doom, email: annaEmail, role: "edit" },
      },
      denis,
    );
    const email = await arrived;
    expect(email.subject).toBe(`Denis invited you to edit "Doom" on Tonaris`);
    expect(email.text).toContain(`Denis invited you to edit the list "Doom" on Tonaris.`);
  });

  test("a failed email keeps the invitation, and Resend sends it again; a replay sends nothing", async () => {
    t.email.failing.add(annaEmail);
    const { doom, grantId } = await shared();
    expect(await delivery(doom)).toBe("failed");
    expect((await state(grantId, anna.cookie)).state).toBe("pending");

    t.email.failing.delete(annaEmail);
    const resendId = uuidv7();
    const arrived = t.email.next(annaEmail);
    expect(
      await send({ name: "share.resendInvitation", args: { grantId } }, denis, resendId),
    ).toMatchObject({ status: "confirmed", result: { emailing: true } });
    await arrived;
    expect(await delivery(doom)).toBe("sent");
    await send({ name: "share.resendInvitation", args: { grantId } }, denis, resendId);
    await Bun.sleep(100);
    expect(t.email.sent.filter((each) => each.to === annaEmail)).toHaveLength(2);
  });
});

describe("answering (FR-07.6, DS-66)", () => {
  test("the inbox, the email's page, and accepting into access", async () => {
    const { doom, grantId } = await shared();
    const inbox = invitationListSchema.parse(
      await (await t.call("/v1/invitations", { headers: { cookie: anna.cookie } })).json(),
    );
    expect(inbox.invitations).toEqual([
      expect.objectContaining({
        id: grantId,
        owner: { displayName: "Denis", avatarHue: null },
        container: { id: doom, name: "Doom", kind: "list" },
      }),
    ]);
    const { cookie: ben } = await t.signIn("ben@example.com");
    expect(await state(grantId, ben)).toEqual({ state: "wrong_account" });
    expect(await state(grantId, anna.cookie)).toMatchObject({ state: "pending" });
    expect(await canReadContainer(t.db, { kind: "person", userId: anna.id }, doom)).toBe(false);

    expect(await send({ name: "share.accept", args: { grantId } }, ben)).toMatchObject({
      status: "failed",
      code: "not_found",
    });
    expect(await send({ name: "share.accept", args: { grantId } }, anna.cookie)).toMatchObject({
      status: "confirmed",
    });
    expect(await canReadContainer(t.db, { kind: "person", userId: anna.id }, doom)).toBe(true);
    expect(await state(grantId, anna.cookie)).toMatchObject({ state: "accepted" });
    // Accepted, it is nobody else's business: unavailable to Ben.
    expect(await state(grantId, ben)).toEqual({ state: "unavailable" });
    const emptied = invitationListSchema.parse(
      await (await t.call("/v1/invitations", { headers: { cookie: anna.cookie } })).json(),
    );
    expect(emptied.invitations).toEqual([]);
  });

  test("a declined invitation is no longer available, and grants nothing", async () => {
    const { doom, grantId } = await shared();
    expect(await send({ name: "share.decline", args: { grantId } }, anna.cookie)).toMatchObject({
      status: "confirmed",
    });
    expect(await state(grantId, anna.cookie)).toEqual({ state: "unavailable" });
    expect(await state(uuidv7(), anna.cookie)).toEqual({ state: "unavailable" });
    expect(await canReadContainer(t.db, { kind: "person", userId: anna.id }, doom)).toBe(false);
  });
});
