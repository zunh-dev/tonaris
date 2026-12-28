// Native authorization (TS-30). The ordinary Better Auth endpoints still perform sign-in,
// PKCE, token issuance and rotation. A live authorization backs every desktop request.
import { verifyJwsAccessToken } from "better-auth/oauth2";
import { errors as joseErrors } from "jose";
import { z } from "zod";

import {
  desktopClientId,
  desktopScope,
  nativeAccount,
  nativeRefresh,
  revokeNativeGrants,
  type Database,
} from "@tonaris/db";
import { termsVersion, type Account, type Principal } from "@tonaris/domain";

import { ProblemError } from "../problem";
import type { SyncHub } from "../sync/hub";
import type { Auth } from "./auth";
import { rotateInTransaction } from "./transaction";

const claimsSchema = z.object({
  azp: z.literal(desktopClientId),
  client_id: z.literal(desktopClientId),
  sub: z.uuid(),
  grant_id: z.uuid(),
  exp: z.number(),
  scope: z.string(),
  aud: z.string(),
  // Sender-bound tokens must never work as bearer credentials.
  cnf: z.undefined().optional(),
});

const fail = () => new ProblemError(401, "unauthenticated", "This token isn't valid for this API.");

function validCallback(uri: string | null): boolean {
  const match = uri?.match(/^http:\/\/(?:127\.0\.0\.1|\[::1\]):([1-9]\d{0,4})\/callback$/);
  return !!match && Number(match[1]) <= 65535;
}

function fullScope(value: string | null): boolean {
  const scopes = value?.split(" ");
  return scopes?.length === 2 && scopes.includes(desktopScope) && scopes.includes("offline_access");
}

const invalid = (error: string) =>
  Response.json({ error }, { status: 400, headers: { "cache-control": "no-store" } });

/** The authorization endpoint accepts the browser's GET, and the token endpoints accept OAuth forms. */
export function desktopAuth(
  auth: Auth,
  db: Database,
  hub: SyncHub,
  apiOrigin: string,
  wakeJobs: () => void,
) {
  const jwksCacheKey = {};
  const audience = `${apiOrigin}/v1`;
  async function verify(token: string) {
    try {
      const payload = await verifyJwsAccessToken(token, {
        jwksFetch: () => auth.api.getJwks(),
        jwksCacheKey,
        verifyOptions: {
          issuer: `${apiOrigin}/auth`,
          audience,
          requiredClaims: ["azp", "exp", "sub"],
        },
      });
      const result = claimsSchema.safeParse(payload);
      if (result.success && result.data.aud === audience && fullScope(result.data.scope))
        return result.data;
    } catch (error) {
      if (!(error instanceof joseErrors.JOSEError || error instanceof TypeError)) throw error;
    }
    return undefined;
  }

  async function authenticate(request: Request) {
    const token = request.headers.get("authorization")?.match(/^Bearer +([^\s]+)$/i)?.[1];
    const claims = token ? await verify(token) : undefined;
    if (!claims) throw fail();
    const user = await nativeAccount(db, claims.sub, claims.grant_id);
    if (!user) throw fail();
    const account: Account = {
      id: user.id,
      email: user.email,
      displayName: user.displayName || null,
      avatarHue: user.avatarHue,
      about: user.about,
      role: user.role,
      termsAgreed: user.termsVersion === termsVersion,
    };
    const principal: Principal = {
      kind: "user",
      userId: user.id,
      role: user.role,
      client: "native",
    };
    return { account, principal, sessionId: claims.grant_id, accessExpiresAt: claims.exp * 1000 };
  }

  async function handle(request: Request, endpoint: string): Promise<Response | undefined> {
    if (endpoint === "GET /auth/oauth2/authorize") {
      const params = new URL(request.url).searchParams;
      if (!params.getAll("client_id").includes(desktopClientId)) return undefined;
      if (
        new Set(params.keys()).size !== params.size ||
        !validCallback(params.get("redirect_uri")) ||
        params.get("resource") !== audience ||
        !fullScope(params.get("scope")) ||
        params.get("code_challenge_method") !== "S256" ||
        !/^[A-Za-z0-9_-]{43}$/.test(params.get("code_challenge") ?? "") ||
        params.get("prompt")?.split(" ").includes("consent")
      )
        return invalid("invalid_request");
      return undefined;
    }
    const revoke = endpoint === "POST /auth/oauth2/revoke";
    if (!revoke && endpoint !== "POST /auth/oauth2/token") return undefined;
    // Match the provider's allowed media type so both layers read the same form.
    if (
      !/^application\/x-www-form-urlencoded\s*(;|$)/i.test(
        request.headers.get("content-type") ?? "",
      )
    )
      return invalid("invalid_request");
    const params = new URLSearchParams(await request.clone().text());
    if (!params.getAll("client_id").includes(desktopClientId)) return undefined;
    if (new Set(params.keys()).size !== params.size || request.headers.has("authorization"))
      return invalid("invalid_request");
    if (
      !revoke &&
      (params.get("resource") !== audience ||
        (params.has("scope") && !fullScope(params.get("scope"))))
    )
      return invalid("invalid_target");
    if (!revoke && params.get("grant_type") !== "refresh_token") return undefined;
    const token = params.get(revoke ? "token" : "refresh_token");
    if (!token) return invalid("invalid_request");
    const claims = revoke && token.includes(".") ? await verify(token) : undefined;
    const result = await db.transaction(async (tx) => {
      const row = claims
        ? {
            userId: claims.sub,
            grantId: claims.grant_id,
            revoked: null,
            expiresAt: new Date(claims.exp * 1000),
          }
        : await nativeRefresh(tx, new Bun.CryptoHasher("sha256").update(token).digest("base64url"));
      if (!row?.grantId || row.expiresAt <= new Date())
        return { response: revoke ? new Response() : invalid("invalid_grant") };
      if (revoke || row.revoked) {
        await revokeNativeGrants(tx, row.userId, { only: row.grantId });
        return { response: revoke ? new Response() : invalid("invalid_grant"), ended: row.grantId };
      }
      return { response: await rotateInTransaction(tx, auth, request) };
    });
    if (result.ended) {
      hub.endSession(result.ended);
      wakeJobs();
    }
    return result.response;
  }
  return { authenticate, handle };
}

export type DesktopAuth = ReturnType<typeof desktopAuth>;
