// Only the temporary native client sees its grant. Pass the browser handoff URL over a
// private socket, with tracing off so the browser's callback URL stays out of artifacts.
import { mkdtemp, rm } from "node:fs/promises";

import { expect, test, type Page, type APIRequestContext } from "@playwright/test";
import { z } from "zod";

import { accounts, newAddresses, invitee } from "./support/accounts";
import { clearInbox, emailedCode, signInEmail } from "./support/mailpit";
import {
  authorizeUrl,
  callTool,
  catchCallback,
  exchange,
  pkce,
  registerClient,
} from "./support/mcp";
import { requestCode } from "./support/sign-in";

// Create real private reviews on the disposable API. The browser grants a
// separate MCP connection. Only the two review IDs go back to Rust.
async function reviews(page: Page, client: APIRequestContext, album: string) {
  const clientId = await registerClient(client);
  const { verifier, challenge } = await pkce();
  const receipt = await catchCallback(page);
  await page.goto(
    authorizeUrl(clientId, challenge, "collection:read collection:manage offline_access"),
  );
  await page.getByRole("radio", { name: /Manage collection/ }).check();
  await page.getByRole("button", { name: "Connect" }).click();
  await expect(page.getByText("Connected")).toBeVisible();
  const { token } = await exchange(client, {
    clientId,
    code: receipt()?.get("code") ?? "",
    verifier,
  });
  const proposed = z.object({ url: z.string() }).parse(
    await callTool(client, token, "propose_changes", {
      changes: [
        {
          edit: {
            name: "album.describe",
            args: { id: album, description: "Play next" },
            base: { description: null },
          },
        },
        {
          edit: {
            name: "album.update",
            args: { id: album, originalYear: 1960 },
            base: { originalYear: 1959 },
          },
          after: [1],
        },
      ],
    }),
  );
  const approval = z
    .object({ approvalId: z.string() })
    .parse(await callTool(client, token, "delete_items", { albumIds: [album] }));
  return {
    proposalId: new URL(proposed.url).pathname.split("/").at(-1),
    approvalId: approval.approvalId,
  };
}

test("the native client signs in with an emailed code and a passkey", async ({
  page,
  context,
  playwright,
}) => {
  const dir = await mkdtemp("/tmp/tonaris-auth-");
  const socket = dir + "/handoff";
  const urls = Array.from({ length: 3 }, () => Promise.withResolvers<string>());
  const shared = Promise.withResolvers<string>();
  const watching = Promise.withResolvers<void>();
  const received = Promise.withResolvers<void>();
  const list = Promise.withResolvers<string>();
  const ready = Promise.withResolvers<void>();
  let step = 0;
  const server = Bun.serve({
    unix: socket,
    async fetch(request) {
      const path = new URL(request.url).pathname;
      if (path === "/prepare") {
        const client = await playwright.request.newContext();
        try {
          const links = await reviews(page, client, await request.text());
          await clearInbox(accounts.unagreed);
          await clearInbox(newAddresses.moved);
          return Response.json({
            ...links,
            to: newAddresses.moved,
            recovery: newAddresses.notRecovered,
            invitee,
          });
        } finally {
          await client.dispose();
        }
      }
      if (path === "/current" || path === "/new")
        return new Response(
          await emailedCode(path === "/current" ? accounts.unagreed : newAddresses.moved, 1),
        );
      if (path === "/collaboration") {
        shared.resolve(await request.text());
        await watching.promise;
        return new Response(null);
      }
      if (new URL(request.url).pathname === "/visible") {
        await received.promise;
        return new Response(null);
      }
      if (new URL(request.url).pathname === "/order") {
        list.resolve(await request.text());
        await ready.promise;
        return new Response(null);
      }
      const target = urls[step++];
      if (!target) return new Response(null, { status: 400 });
      target.resolve(await request.text());
      return new Response(null);
    },
  });
  const child = Bun.spawn(
    ["cargo", "test", "--locked", "local_browser_handoff", "--", "--ignored"],
    {
      cwd: "../../native/crates/tonaris-desktop",
      env: { ...process.env, TONARIS_TEST_SOCKET: socket },
      stdout: "ignore",
      stderr: "inherit",
    },
  );
  const result = child.exited.then((status) => {
    if (status !== 0) throw new Error("The native handoff test failed.");
    return null;
  });
  const next = async (index: number) => {
    const address = await Promise.race([urls[index]!.promise, result]);
    if (!address) throw new Error("The native test ended before the handoff.");
    await page.goto(address);
  };
  try {
    await next(0);
    await requestCode(page, accounts.unagreed, "");
    const { code } = await signInEmail(accounts.unagreed);
    await page.getByLabel("Code", { exact: true }).fill(code);
    await expect(
      page.getByRole("heading", { name: "Signed in. You can close this tab." }),
    ).toBeVisible();

    const cdp = await context.newCDPSession(page);
    await cdp.send("WebAuthn.enable");
    await cdp.send("WebAuthn.addVirtualAuthenticator", {
      options: {
        protocol: "ctap2",
        transport: "internal",
        hasResidentKey: true,
        hasUserVerification: true,
        isUserVerified: true,
        automaticPresenceSimulation: true,
      },
    });
    await page.goto("/settings/account");
    await page.getByRole("button", { name: "Add a passkey" }).click();
    await expect(page.getByText("Passkey added.")).toBeVisible();
    await context.clearCookies();
    await page.addInitScript(() => {
      PublicKeyCredential.isConditionalMediationAvailable = () => Promise.resolve(false);
    });
    await next(1);
    await page.getByRole("button", { name: "Sign in with a passkey" }).click();
    await expect(
      page.getByRole("heading", { name: "Signed in. You can close this tab." }),
    ).toBeVisible();
    const id = await Promise.race([list.promise, result]);
    if (!id) throw new Error("Missing test list.");
    await page.goto(`/l/${id}`);
    const titles = page
      .getByRole("grid", { name: "Desktop order" })
      .locator('[data-slot="card-title"]');
    await expect(titles).toHaveText(["Anchor", "Second"]);
    ready.resolve();
    await expect(titles).toHaveText(["Second", "Anchor"]);
    const collaborator = await context.browser()!.newPage({ baseURL: new URL(page.url()).origin });
    try {
      const address = await Promise.race([urls[2]!.promise, result]);
      if (!address) throw new Error("Missing editor handoff.");
      await collaborator.goto(address);
      await requestCode(collaborator, accounts.creator, "");
      const login = await signInEmail(accounts.creator);
      await collaborator.getByLabel("Code", { exact: true }).fill(login.code);
      await expect(
        collaborator.getByRole("heading", { name: "Signed in. You can close this tab." }),
      ).toBeVisible();
      const sharedId = await Promise.race([shared.promise, result]);
      if (!sharedId) throw new Error("Missing shared list.");
      await page.goto(`/l/${sharedId}`);
      await expect(page.getByText("Original recording", { exact: true }).first()).toBeVisible();
      watching.resolve();
      await expect(page.getByText("Edited by collaborator", { exact: true }).first()).toBeVisible();
      received.resolve();
      await result;
      const validate = Bun.spawn(["bun", "run", "export:validate", dir + "/collection.zip"], {
        cwd: "../..",
        stdout: "inherit",
        stderr: "inherit",
      });
      expect(await validate.exited).toBe(0);
    } finally {
      await collaborator.close();
    }
  } finally {
    watching.resolve();
    received.resolve();
    ready.resolve();
    child.kill();
    await server.stop(true);
    await rm(dir, { recursive: true, force: true });
  }
});
