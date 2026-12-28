// Desktop authorizations (TS-30). Better Auth keeps the authorization's reference on every
// rotation. The current refresh row is the live grant, independent of the browser session.
import { and, eq, gt, inArray, isNull, ne, sql } from "drizzle-orm";

import { uuidv7 } from "@tonaris/domain";

import type { UserRow } from "./accounts";
import type { Database, Transaction } from "./client";
import { recordInLedger } from "./ledger";
import { oauthClientResources, oauthClients, oauthRefreshTokens as tokens, users } from "./schema";

export const desktopClientId = "tonaris-desktop";
export const desktopScope = "account:full";

export async function registerDesktopClient(db: Database, apiOrigin: string): Promise<void> {
  const clientId = desktopClientId;
  const fields = {
    name: "Tonaris desktop",
    clientSecret: null,
    applicationType: "native",
    tokenEndpointAuthMethod: "none",
    redirectUris: ["http://127.0.0.1/callback", "http://[::1]/callback"],
    scopes: [desktopScope, "offline_access"],
    disabled: false,
    skipConsent: true,
    requirePKCE: true,
    grantTypes: ["authorization_code", "refresh_token"],
    responseTypes: ["code"],
  };
  await db.transaction(async (tx) => {
    await tx
      .insert(oauthClients)
      .values({ id: uuidv7(), clientId, ...fields })
      .onConflictDoUpdate({ target: oauthClients.clientId, set: fields });
    const resourceId = `${apiOrigin}/v1`;
    await tx
      .delete(oauthClientResources)
      .where(
        and(
          eq(oauthClientResources.clientId, clientId),
          ne(oauthClientResources.resourceId, resourceId),
        ),
      );
    await tx
      .insert(oauthClientResources)
      .values({ id: uuidv7(), clientId, resourceId })
      .onConflictDoNothing();
  });
}

function current(now: Date) {
  return and(
    eq(tokens.clientId, desktopClientId),
    isNull(tokens.revoked),
    gt(tokens.expiresAt, now),
  );
}

export async function nativeAccount(
  db: Database,
  userId: string,
  grantId: string,
): Promise<UserRow | undefined> {
  const [row] = await db
    .select({ user: users })
    .from(tokens)
    .innerJoin(users, eq(users.id, tokens.userId))
    .where(
      and(
        current(new Date()),
        eq(tokens.userId, userId),
        eq(tokens.referenceId, grantId),
        isNull(users.deletingAt),
      ),
    );
  return row?.user;
}

export function activeNativeGrants(db: Database, ids: readonly string[], now: Date) {
  return db
    .select({ id: sql<string>`${tokens.referenceId}`.as("id") })
    .from(tokens)
    .where(and(current(now), inArray(tokens.referenceId, [...ids])));
}

/** Serialize redemption of a code, including a retry arriving before the first exchange
 * commits. A redeemed code still identifies its grant after refresh rotation. */
export async function nativeCodeGrant(tx: Transaction, hash: string) {
  await tx.execute(sql`select pg_advisory_xact_lock(hashtext(${"desktop-code:" + hash}))`);
  const [grant] = await tx
    .select({ userId: tokens.userId, grantId: tokens.referenceId })
    .from(tokens)
    .where(and(eq(tokens.clientId, desktopClientId), eq(tokens.authorizationCodeId, hash)))
    .limit(1);
  return grant;
}

export async function revokeNativeGrants(
  tx: Transaction,
  userId: string,
  filter: { only?: string; keep?: string } = {},
): Promise<void> {
  await tx.select({ id: users.id }).from(users).where(eq(users.id, userId)).for("no key update");
  const rows = await tx
    .delete(tokens)
    .where(
      and(
        eq(tokens.clientId, desktopClientId),
        eq(tokens.userId, userId),
        filter.only ? eq(tokens.referenceId, filter.only) : undefined,
        filter.keep ? ne(tokens.referenceId, filter.keep) : undefined,
      ),
    )
    .returning({ id: tokens.referenceId });
  // Many rotated tokens can belong to one grant. Replay must preserve a desktop that
  // completed its own email change, even if another desktop was signed out at the time.
  const grants = new Set(rows.flatMap(({ id }) => (id ? [id] : [])));
  await Promise.all(
    [...grants].map((grantId) =>
      recordInLedger(tx, {
        type: "connection.revoked",
        userId,
        clientId: desktopClientId,
        grantId,
      }),
    ),
  );
}

/** Lock in the same order as recovery and deletion, then rotate on this transaction. */
export async function nativeRefresh(tx: Transaction, hash: string) {
  const match = and(eq(tokens.clientId, desktopClientId), eq(tokens.token, hash));
  await tx
    .select({ id: users.id })
    .from(users)
    .where(inArray(users.id, tx.select({ id: tokens.userId }).from(tokens).where(match)))
    .for("no key update");
  // Read again after the lock. A concurrent use may have rotated or removed this token.
  const [row] = await tx
    .select({
      userId: tokens.userId,
      grantId: tokens.referenceId,
      revoked: tokens.revoked,
      expiresAt: tokens.expiresAt,
    })
    .from(tokens)
    .where(match)
    .for("update");
  return row;
}
