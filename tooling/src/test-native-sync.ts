// Start the same disposable API as the web engine tests and authorize each native client
// through the public loopback flow. Only the test process receives the short-lived grants.
import { z } from "zod";

const ready = z.object({
  url: z.url(),
  apiOrigin: z.url(),
  accounts: z.array(z.object({ id: z.string(), email: z.string(), sessions: z.array(z.string()) })),
});
async function serverInfo(stream: ReadableStream<Uint8Array>) {
  let text = "";
  const decoder = new TextDecoder();
  for await (const chunk of stream) {
    text += decoder.decode(chunk, { stream: true });
    const end = text.indexOf("\n");
    if (end >= 0) return ready.parse(JSON.parse(text.slice(0, end)));
  }
  throw new Error("The test API stopped before it was ready.");
}

async function grant(url: string, apiOrigin: string, cookie: string) {
  const verifier = Buffer.from(crypto.getRandomValues(new Uint8Array(32))).toString("base64url");
  const challenge = Buffer.from(
    await crypto.subtle.digest("SHA-256", new TextEncoder().encode(verifier)),
  ).toString("base64url");
  const common = {
    resource: apiOrigin + "/v1",
    client_id: "tonaris-desktop",
    redirect_uri: "http://127.0.0.1:49153/callback",
  };
  const state = Bun.randomUUIDv7();
  const query = new URLSearchParams({
    ...common,
    state,
    response_type: "code",
    scope: "account:full offline_access",
    code_challenge: challenge,
    code_challenge_method: "S256",
  });
  const approval = await fetch(url + "/auth/oauth2/authorize?" + query.toString(), {
    headers: { cookie, accept: "text/html" },
    redirect: "manual",
  });
  if (approval.status !== 302)
    throw new Error("Test authorization failed with HTTP " + String(approval.status));
  const destination = new URL(approval.headers.get("location") ?? "");
  if (
    destination.origin + destination.pathname !== common.redirect_uri ||
    destination.searchParams.get("state") !== state
  )
    throw new Error("Unexpected test callback.");
  const code = z.string().parse(destination.searchParams.get("code"));
  const token = await fetch(url + "/auth/oauth2/token", {
    method: "POST",
    body: new URLSearchParams({
      ...common,
      code,
      grant_type: "authorization_code",
      code_verifier: verifier,
    }),
  });
  if (!token.ok) throw new Error("Test token exchange failed with HTTP " + String(token.status));
  return z.object({ access_token: z.string() }).parse(await token.json()).access_token;
}

const server = Bun.spawn(["bun", "apps/api/src/test-server.ts"], {
  env: { ...process.env, TEST_ACCOUNTS: "2" },
  stdout: "pipe",
  stderr: "inherit",
});
try {
  const { url, apiOrigin, accounts } = await serverInfo(server.stdout);
  const clients = await Promise.all(
    accounts.map(async ({ id, email, sessions }) => ({
      id,
      email,
      token: await grant(url, apiOrigin, z.string().parse(sessions[0])),
    })),
  );
  const test = Bun.spawn(
    ["cargo", "test", "--locked", "-p", "tonaris-sync", "--test", "live", "--", "--ignored"],
    {
      cwd: "native",
      env: { ...process.env, TONARIS_TEST_API: JSON.stringify({ url, clients }) },
      stdout: "inherit",
      stderr: "inherit",
    },
  );
  if ((await test.exited) !== 0) throw new Error("Native sync conformance failed.");
} finally {
  server.kill("SIGTERM");
  await server.exited;
}
