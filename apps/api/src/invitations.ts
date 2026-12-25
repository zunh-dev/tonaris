// The grant, mutation result and email job commit together (FR-07.5, TS-33, TS-72).
import { executeMutation, invitationToDeliver, type Transaction } from "@tonaris/db";
import {
  ownerLabel,
  shareInviteResultSchema,
  type Mutation,
  type Principal,
} from "@tonaris/domain";

import { emailOutbox } from "./email/outbox";

type InvitationMutation = Extract<Mutation, { name: "share.invite" | "share.resendInvitation" }>;
const invitationResult = shareInviteResultSchema.pick({ grantId: true, emailing: true });

/** The invitation's page, which the email links to (DS-66). */
export const invitationUrl = (webOrigin: string, grantId: string) =>
  `${webOrigin}/invitations/${grantId}`;

export async function saveInvitation(
  tx: Transaction,
  principal: Principal,
  mutation: InvitationMutation,
  webOrigin: string,
) {
  const executed = await executeMutation(tx, principal, mutation);
  const { outcome } = executed.result;
  if (executed.replayed || outcome.status !== "confirmed") return { executed, queued: false };
  const { grantId, emailing } = invitationResult.parse(outcome.result);
  if (!emailing) return { executed, queued: false };
  const invitation = await invitationToDeliver(tx, grantId);
  if (!invitation) throw new Error("Missing recipient for a new invitation.");
  await emailOutbox(tx).send(
    "share-invitation",
    invitation.to,
    {
      // Sharing needs a display name (TS-34), so there is one.
      ownerName: ownerLabel(invitation.ownerName, { start: true }),
      containerName: invitation.containerName,
      kind: invitation.kind,
      link: invitationUrl(webOrigin, grantId),
      role: invitation.role,
    },
    { outcome: { kind: "share_grant", id: grantId } },
  );
  return { executed, queued: true };
}
