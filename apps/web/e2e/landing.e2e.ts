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
  expect(html).toContain("/art/sleeves/bluehour-wide.webp");
  expect(html).toContain("Field Notes");
  expect(html).toContain("Rainy Sundays");
  expect(html).not.toContain("?page=");

  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("/");
  await expect(page).toHaveURL(/\/welcome$/);
  await expect(page.getByRole("heading", { level: 1, name: title })).toBeVisible();
  await expect(page.getByRole("group", { name: "Sample albums" }).getByRole("button")).toHaveCount(
    18,
  );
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

test("the public collection shows one album in several lists and keeps layout choices local", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 850 });
  const images: string[] = [];
  page.on("request", (r) => {
    if (r.resourceType() === "image") images.push(new URL(r.url()).pathname);
  });
  await page.goto("/welcome");
  const region = page.getByRole("region", { name: "Sample collection" });
  const grid = region.getByRole("group", { name: "Sample albums" });
  const field = grid.getByRole("button", { name: /Field Notes/ });
  // Wait for hydration and the page's initial scroll restoration before measuring.
  await expect(field).toBeEnabled();
  await page.evaluate(() => document.fonts.ready);
  await region.scrollIntoViewIfNeeded();
  const largePreviewRequests = () =>
    images.filter(
      (path) =>
        /^\/art\/sleeves\/\w+\.webp$/.test(path) &&
        !["uv", "bloom", "radio"].some((id) => path.endsWith("/" + id + ".webp")),
    );
  const box = await field.boundingBox();
  await field.click();
  const details = region.getByRole("region", { name: "Album details" });
  await expect(details).toContainText("Spotify · Apple Music · Qobuz");
  expect(await field.boundingBox()).toEqual(box);
  await page.keyboard.press("Escape");
  await expect(details).toHaveCount(0);
  await expect(field).toBeFocused();
  await field.click();
  await details.getByRole("button", { name: "Ambient" }).click();
  await expect(region.getByRole("heading", { name: "Ambient" })).toBeVisible();
  await expect(field).toBeVisible();
  await region.getByRole("button", { name: /Morning coffee/ }).click();
  await expect(grid.getByRole("button")).toHaveCount(9);
  await region.getByRole("button", { name: "Rows" }).click();
  await region.getByRole("searchbox").fill("Saudade");
  await expect(grid.getByRole("button")).toHaveCount(1);
  await region.getByRole("searchbox").clear();
  // Grid, Rows and the inspector use only thumbnails, even on high-density screens.
  expect(largePreviewRequests()).toEqual([]);
  await region.getByRole("button", { name: "Gatefold" }).click();
  await region.getByRole("button", { name: "Next album" }).click();
  await expect(region.getByRole("heading", { name: "Saudade Avenue" })).toBeVisible();
  await region.getByRole("button", { name: "Grid" }).click();
  await expect(page).toHaveURL(/\/welcome$/);
  // Only the two releases shown in Gatefold can fetch larger artwork here.
  expect(largePreviewRequests().filter((path) => !/\/(suns|saudade)\.webp$/.test(path))).toEqual(
    [],
  );
  await page.getByRole("navigation", { name: "Main" }).getByText("How it works").click();
  await expect(page).toHaveURL(/#how-it-works$/);
  await expect(page.getByRole("heading", { name: /Paste a link/ })).toBeInViewport();
});

test.describe("sample sleeves", () => {
  test.use({ deviceScaleFactor: 2, viewport: { width: 1440, height: 900 } });

  test("genre lists show real images and large covers stay sharp on Retina displays", async ({
    page,
  }) => {
    await page.goto("/welcome");
    const sample = page.getByRole("region", { name: "Sample collection" });
    async function checkGenre(name: string) {
      await sample.getByRole("button", { name: new RegExp("^" + name + "\\b") }).click();
      await expect(sample.getByRole("heading", { name, exact: true })).toBeVisible();
      const images = sample.getByRole("group", { name: "Sample albums" }).locator("img");
      expect(await images.count()).toBeGreaterThan(1);
      await images.evaluateAll((covers) =>
        Promise.all(
          covers.map((cover) => {
            if (!(cover instanceof HTMLImageElement)) throw new Error("Expected an album cover");
            return cover.decode();
          }),
        ),
      );
    }
    await checkGenre("Jazz");
    await checkGenre("Electronic");
    await checkGenre("Rock");
    await checkGenre("Metal");
    await sample.getByRole("button", { name: "Gatefold" }).click();

    // A srcset image reports a density-adjusted naturalWidth. Check the actual files
    // once the browser has selected and loaded the candidates in view.
    async function checkDensity(selector: string, count: number) {
      const covers = page.locator(selector);
      await expect(covers).toHaveCount(count);
      await covers.first().scrollIntoViewIfNeeded();
      await expect
        .poll(() =>
          covers.evaluateAll(async (items) => {
            const densities = await Promise.all(
              items.map(async (cover) => {
                if (
                  !(cover instanceof HTMLImageElement) ||
                  !cover.complete ||
                  !cover.naturalWidth ||
                  !cover.clientWidth
                )
                  return 0;
                const original = new Image();
                original.src = cover.currentSrc;
                await original.decode();
                return original.naturalWidth / cover.clientWidth;
              }),
            );
            return Math.min(...densities);
          }),
        )
        .toBeGreaterThanOrEqual(2);
    }
    await checkDensity(".sample-sleeve img:last-child", 1);
    await checkDensity(".feature-covers img", 3);
  });
});

test("on a phone the sample list picker and album panel stay inside the page", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/welcome");
  await page.getByRole("combobox", { name: "Sample list" }).selectOption("Ambient");
  await page.getByRole("button", { name: /Field Notes/ }).click();
  await expect(page.getByRole("region", { name: "Album details" })).toBeVisible();
  await page.getByRole("button", { name: "Close album details" }).click();
  await expect(page.getByRole("group", { name: "Sample albums" })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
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
