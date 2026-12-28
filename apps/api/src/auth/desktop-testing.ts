// The desktop app's browser handoff against the test API. No client secret or test-only grant.
import { expect } from "bun:test";

import { z } from "zod";

import { mcpHarness, pkce } from "../mcp/testing";
import type { createTestApp } from "../testing";

type App = Awaited<ReturnType<typeof createTestApp>>;
const clientId = "tonaris-desktop";
export const desktopTokens = z.object({
  access_token: z.string(),
  refresh_token: z.string(),
  expires_in: z.number(),
});
export function desktopHarness(t: App) {
  const resource = `${t.config.apiOrigin}/v1`;
  const { tokenRequest, clientCall } = mcpHarness(() => t);
  const authorize = (cookie: string, challenge: string, overrides: Record<string, string> = {}) => {
    const query = new URLSearchParams({
      response_type: "code",
      client_id: clientId,
      redirect_uri: "http://127.0.0.1:49153/callback",
      scope: "account:full offline_access",
      state: "state-1",
      code_challenge: challenge,
      code_challenge_method: "S256",
      resource,
      ...overrides,
    });
    return t.call(`/auth/oauth2/authorize?${query.toString()}`, {
      headers: { cookie, accept: "text/html" },
      redirect: "manual",
    });
  };
  async function codeForm(cookie: string, redirectUri = "http://127.0.0.1:49153/callback") {
    const { challenge, verifier } = await pkce();
    const response = await authorize(cookie, challenge, { redirect_uri: redirectUri });
    expect(response.status).toBe(302);
    const target = new URL(response.headers.get("location") ?? "");
    expect(target.origin + target.pathname).toBe(redirectUri);
    expect(target.searchParams.get("state")).toBe("state-1");
    const code = z.string().parse(target.searchParams.get("code"));
    return {
      grant_type: "authorization_code",
      code,
      client_id: clientId,
      redirect_uri: redirectUri,
      resource,
      code_verifier: verifier,
    };
  }
  async function grant(cookie: string, redirectUri?: string) {
    const response = await tokenRequest(await codeForm(cookie, redirectUri));
    expect(response.status).toBe(200);
    return desktopTokens.parse(await response.json());
  }
  const refresh = (token: string) =>
    tokenRequest({
      grant_type: "refresh_token",
      client_id: clientId,
      resource,
      refresh_token: token,
    });
  const revoke = (token: string) =>
    clientCall("/auth/oauth2/revoke", {
      method: "POST",
      headers: { "content-type": "application/x-www-form-urlencoded" },
      body: new URLSearchParams({ client_id: clientId, token }),
    });
  const me = (token: string, cookie?: string) =>
    clientCall("/v1/me", {
      headers: { authorization: `Bearer ${token}`, ...(cookie ? { cookie } : {}) },
    });
  return { authorize, codeForm, grant, refresh, revoke, me };
}
