// The landing page (TON-155, DS-120): where a signed-out visit to `/` arrives, rendered on the server, also after a
// stale session cookie; Sign in leads to the card, whose wordmark leads back; nothing for axe at desktop and phone
// widths. A signed-in visitor is offered Open Tonaris instead, and the sign-in page sends them on (TON-185). A
// signed-in `/` still opens the collection: app-shell.e2e.ts and collection-navigation.e2e.ts.

import { creatorState } from "./support/accounts";
import { expect, type Page, test } from "./support/test";
import { violations } from "./support/workspace";

test.use({ storageState: { cookies: [], origins: [] } });

const title = "Your albums, in one place.";

test("a signed-out visit to the root arrives at the landing page, rendered on the server", async ({
  page,
  request,
}) => {
  const root = await request.get("/", { maxRedirects: 0 });
  expect(root.status()).toBe(302);
  expect(root.headers().location).toBe("/welcome");

  const html = await (await request.get("/welcome")).text();
  expect(html).toContain("Your albums,");
  expect(html).toContain("in one place.");
  expect(html).toContain("/art/bluehour-wide.webp");
  expect(html).toContain("Explore demo");

  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("/");
  await expect(page).toHaveURL(/\/welcome$/);
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
  await expect(
    page.getByRole("group", { name: "Choose an album" }).getByRole("button"),
  ).toHaveCount(10);
  expect(await violations(page, "body")).toEqual([]);
});

test("on a phone the landing page fits the screen", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/welcome");
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
  expect(await violations(page, "body")).toEqual([]);
});

test("a stale session cookie passes the server, and the browser sends the root on", async ({
  page,
  context,
}) => {
  await context.addCookies([
    {
      name: "__Secure-tonaris.session_token",
      value: "stale.token",
      domain: "localhost",
      path: "/",
      secure: true,
      httpOnly: true,
      sameSite: "Lax",
    },
  ]);
  await page.goto("/");
  await expect(page).toHaveURL(/\/welcome$/);
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
});

test("Sign in opens the sign-in card, whose wordmark leads back", async ({ page }) => {
  await page.goto("/welcome");
  await page.getByRole("banner").getByRole("link", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/\/sign-in$/);
  await expect(page.getByRole("textbox", { name: "Email" })).toBeVisible();
  // The card stands alone: what Tonaris is, beside it since TON-116, is the landing page's now.
  await expect(page.getByRole("heading", { name: title })).toHaveCount(0);

  await page.getByRole("link", { name: "Tonaris, what it is" }).click();
  await expect(page).toHaveURL(/\/welcome$/);
});

/** In the workspace, past the landing and sign-in pages. */
async function inTheApp(page: Page) {
  await expect(page.getByRole("navigation", { name: "Sidebar" })).toBeVisible();
  expect(new URL(page.url()).pathname).not.toMatch(/^\/(welcome|sign-in)/);
}

test("the public sample follows the selected album and switches between layouts", async ({
  page,
}) => {
  await page.goto("/welcome");
  await page.getByRole("button", { name: "Paper Suns" }).click();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("button", { name: "Saltwater Radio" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await page.getByRole("link", { name: "Explore demo", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Saltwater Radio" })).toBeVisible();
  async function checkLayout(name: string) {
    const button = page.getByRole("button", { name, exact: true });
    await button.click();
    await expect(button).toHaveAttribute("aria-pressed", "true");
  }
  await checkLayout("Grid");
  await checkLayout("List");
  await checkLayout("Gatefold");
  await page.getByRole("button", { name: "Apple Music" }).click();
  await expect(page.getByRole("status")).toContainText("fictional");
  await page.getByRole("link", { name: "How it works" }).click();
  await page.getByRole("button", { name: /^02.*Choose lists/ }).click();
  await page.getByRole("button", { name: "On repeat" }).click();
  await expect(page.getByRole("button", { name: "On repeat" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await page.goto("/welcome?page=features");
  await page.getByRole("button", { name: "Sharing", exact: true }).first().click();
  await expect(
    page.getByRole("heading", { name: "Share one part of your collection." }),
  ).toBeVisible();
});

test.describe("signed in", () => {
  test.use({ storageState: creatorState });

  test("the landing page offers Open Tonaris, from the same page the server renders for everyone", async ({
    page,
  }) => {
    // The server's page is everyone's: Sign in, whoever asks.
    const html = await (await page.request.get("/welcome")).text();
    expect(html).toContain('href="/sign-in"');
    expect(html).not.toContain("Open Tonaris");

    await page.goto("/welcome");
    // Both entry links follow the hydrated session.
    await expect(page.getByRole("link", { name: "Open Tonaris" })).toHaveCount(2);
    await expect(page.getByRole("link", { name: "Sign in" })).toHaveCount(0);
    await expect(page.getByText("You’re signed in. Your collection is ready.")).toBeVisible();
    expect(await violations(page, "body")).toEqual([]);

    await page.getByRole("banner").getByRole("link", { name: "Open Tonaris" }).first().click();
    await inTheApp(page);
  });

  test("the sign-in page sends them on, to the page asked for or their last view", async ({
    page,
  }) => {
    await page.goto("/sign-in");
    await inTheApp(page);

    await page.goto("/sign-in?redirect=%2Funsorted");
    await expect(page).toHaveURL(/\/unsorted$/);
    await expect(page.getByRole("heading", { level: 1, name: "Unsorted" })).toBeVisible();

    // An AI client's sign-in stays, since its client may have asked for a fresh one.
    await page.goto("/sign-in?redirect=%2Foauth%2Fauthorize%3Fclient_id%3Dx%26prompt%3Dlogin");
    await expect(page.getByRole("textbox", { name: "Email" })).toBeVisible();
    await page.waitForLoadState("networkidle");
    await expect(page).toHaveURL(/\/sign-in\?redirect=/);
  });
});
