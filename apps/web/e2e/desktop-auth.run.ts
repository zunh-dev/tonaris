// Only the temporary native client sees its grant. Pass the browser handoff URL over a
// private socket, with tracing off so the browser's callback URL stays out of artifacts.
import { mkdtemp, rm } from "node:fs/promises";

import { expect, test } from "@playwright/test";

import { accounts } from "./support/accounts";
import { signInEmail } from "./support/mailpit";
import { requestCode } from "./support/sign-in";

test("the native client signs in with an emailed code and a passkey", async ({ page, context }) => {
  const dir = await mkdtemp("/tmp/tonaris-auth-");
  const socket = dir + "/handoff";
  const urls = [Promise.withResolvers<string>(), Promise.withResolvers<string>()];
  const list = Promise.withResolvers<string>();
  const ready = Promise.withResolvers<void>();
  let step = 0;
  const server = Bun.serve({
    unix: socket,
    async fetch(request) {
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
    await result;
  } finally {
    ready.resolve();
    child.kill();
    await server.stop(true);
    await rm(dir, { recursive: true, force: true });
  }
});
