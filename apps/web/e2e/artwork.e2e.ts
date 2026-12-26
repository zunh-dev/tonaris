// Artwork in a real browser (FR-03.4, Q-05; DS-23, TS-103): albums show their artwork through the API's image proxy,
// never from the artwork's own host, under the page's strict CSP; artwork that fails keeps the fallback tile, as an
// album without artwork has; and the inspector edits an album's artwork URL, refusing one that isn't an https link.
// Find artwork offers the Cover Art Archive's covers in the inspector and the manual entry form (TON-112). The
// browser-test API's image host and covers are stubs (`fixtureImageFetch`, `fixtureCovers`). Each test signs in
// with its own account.

import { artworkPath } from "@tonaris/domain";

import { accounts, apiUrl } from "./support/accounts";
import { signIn } from "./support/sign-in";
import { expect, test, type Page } from "./support/test";
import { added, album, created, live, saved, violations, foldersAsRows } from "./support/workspace";

test.use({ storageState: { cookies: [], origins: [] } });

const rowOf = (page: Page, gridName: string, text: string) =>
  page.getByRole("grid", { name: gridName }).getByRole("row").filter({ hasText: text });
const inspector = (page: Page) => page.getByRole("complementary", { name: "Album" });

test("artwork shows through the image proxy, and a failed one keeps the tile", async ({ page }) => {
  const requested: string[] = [];
  page.on("request", (request) => requested.push(request.url()));
  await signIn(page, accounts.artworkShown);
  await live(page);
  const grunge = await created(page, "Grunge");
  const bleach = album("Bleach", { artworkUrl: "https://images.example/bleach.png" });
  const missing = album("Moth", { artworkUrl: "https://images.example/missing.png" });
  await added(page, [bleach, missing, album("Nevermind")], grunge.id);
  await page.goto(`/l/${grunge.id}`);
  await live(page);

  const image = rowOf(page, "Grunge", "Bleach").locator("img");
  await expect(image).toHaveAttribute("src", new RegExp(`^${apiUrl}/img/[\\w-]{22}/[\\w-]+$`));
  await expect
    .poll(() => image.evaluate((element: HTMLImageElement) => element.naturalWidth))
    .toBe(1);
  // A failed load leaves the tile, never an error; an album without artwork has the tile only.
  await expect(rowOf(page, "Grunge", "Moth").locator("img")).toHaveCount(0);
  await expect(rowOf(page, "Grunge", "Moth")).toContainText("M");
  await expect(rowOf(page, "Grunge", "Nevermind").locator("img")).toHaveCount(0);

  // The inspector names it.
  await rowOf(page, "Grunge", "Bleach").getByRole("gridcell").first().click();
  await expect(inspector(page).getByRole("img", { name: "Cover of Bleach" })).toBeVisible();

  // The artwork's own host is never contacted from the browser.
  expect(requested.filter((url) => url.includes("images.example"))).toEqual([]);
});

test("a personal header keeps its crop across reloads and ignores album selection", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1728, height: 980 });
  await signIn(page, accounts.headerCover);
  await live(page);
  const grunge = await created(page, "Grunge");
  await added(
    page,
    [
      album("Bleach", { artworkUrl: "https://images.example/bleach.png" }),
      album("In Utero", { originalYear: 1993, artworkUrl: "https://images.example/in-utero.png" }),
    ],
    grunge.id,
  );
  await page.goto(`/l/${grunge.id}`);
  await live(page);
  await page.getByRole("radio", { name: "Edit", exact: true }).click();
  const list = page.getByRole("complementary", { name: "List", exact: true });
  await expect(list).toBeVisible();
  await page.getByRole("button", { name: "Header from In Utero" }).click();
  await page.getByRole("slider", { name: "Vertical position" }).press("Home");
  await expect(list.getByRole("slider")).toHaveValue("0");
  const header = page.locator(".panorama-art");
  const source = await rowOf(page, "Grunge", "In Utero").locator("img").getAttribute("src");
  if (!source) throw new Error("Missing artwork URL");
  await expect(header).toHaveAttribute("src", source);
  await saved(page);
  await page.reload();
  await live(page);
  // The full action group stays on one dark surface, even where the cover is bright.
  const actions = page.locator(".panorama [data-page-actions]");
  const backdrop = await page
    .locator(".bg-app")
    .first()
    .evaluate((element) => getComputedStyle(element).backgroundColor);
  await expect(actions).toHaveCSS("background-color", backdrop);
  await expect(actions.getByRole("radio", { name: "Edit" })).toBeChecked();
  expect(await violations(page, "[data-page-actions]")).toEqual([]);
  const first = rowOf(page, "Grunge", "Bleach");
  const top = async () => (await first.boundingBox())?.y;
  // Opening an album must preserve both axes and the cover size, even at the breakpoint.
  const checkPanel = async (width: number) => {
    await page.setViewportSize({ width, height: 980 });
    await expect(list).toBeVisible();
    const before = await top();
    const cover = first.locator("img").first();
    const box = await cover.boundingBox();
    expect(box).toBeTruthy();
    await first.getByRole("gridcell").first().click();
    await expect(inspector(page)).toContainText("Bleach");
    await expect(header).toHaveCSS("object-position", "50% 0%");
    await expect(header).toHaveAttribute("src", source);
    await expect.poll(top).toBe(before);
    await expect.poll(() => cover.boundingBox()).toEqual(box);
    await page.getByRole("separator", { name: "Resize album panel" }).press("End");
    await expect.poll(top).toBe(before);
    await expect(actions.getByRole("radio", { name: "Edit" })).toBeInViewport({ ratio: 1 });
    await expect(actions.getByRole("button", { name: "Display" })).toBeInViewport({ ratio: 1 });
    await page.keyboard.press("Escape");
    await expect(inspector(page)).toHaveCount(0);
    await expect(list.getByRole("button", { name: /Last opened.*Bleach/ })).toBeVisible();
    await expect.poll(top).toBe(before);
  };
  await checkPanel(1728);
  await checkPanel(1100);
  await page.getByRole("button", { name: "Gatefold", exact: true }).click();
  await page.setViewportSize({ width: 390, height: 844 });
  const zoom = page.getByRole("button", { name: "Enlarge artwork" });
  await expect
    .poll(async () => {
      const box = await zoom.boundingBox();
      return box && Math.min(box.width, box.height);
    })
    .toBeGreaterThanOrEqual(44);
});

test("artwork a row has shown shows in the inspector at once, without fading in", async ({
  page,
}) => {
  await signIn(page, accounts.artworkAtOnce);
  await live(page);
  // Folders as rows, which this test is about; cards are their default (TON-174).
  await foldersAsRows(page);
  const grunge = await created(page, "Grunge");
  await added(
    page,
    [album("Bleach", { artworkUrl: "https://images.example/bleach.png" })],
    grunge.id,
  );
  await page.goto(`/l/${grunge.id}`);
  await live(page);
  const image = (locator: ReturnType<typeof inspector>) =>
    locator.evaluate((element: HTMLImageElement) => ({
      loaded: element.naturalWidth > 0,
      opacity: getComputedStyle(element).opacity,
      fade: getComputedStyle(element).transitionDuration,
    }));

  // The row's artwork fades in as it loads (DS-23).
  const row = rowOf(page, "Grunge", "Bleach");
  await expect
    .poll(() => image(row.locator("img")))
    .toEqual({ loaded: true, opacity: "1", fade: "0.15s" });

  // The inspector's copy of it is there at once (TON-159).
  await row.getByRole("gridcell").first().click();
  const cover = inspector(page).getByRole("img", { name: "Cover of Bleach" }).locator("img");
  expect(await image(cover)).toEqual({ loaded: true, opacity: "1", fade: "0s" });
});

test("a new list's covers fade with the grid only once", async ({ page }) => {
  await signIn(page, accounts.artworkSwitch);
  await live(page);
  await page.evaluate(async () => {
    await window.tonarisSync?.defaults
      .update("defaults", (draft) => {
        draft.layout = "grid";
      })
      .when("settled");
  });
  const first = await created(page, "Doom");
  await added(page, [album("Nightfall")], first.id);
  await page.goto(`/l/${first.id}`);
  await live(page);

  // Create the destination here so the collection's cover fans haven't loaded its artwork.
  const next = await created(page, "Grunge");
  const slow = "https://images.example/nevermind.png";
  await added(
    page,
    [
      album("Bleach", { artworkUrl: "https://images.example/bleach.png" }),
      album("Nevermind", { artworkUrl: slow }),
      album("In Utero"),
    ],
    next.id,
  );
  // Hold the page fade still. One cover arrives during it and one after it.
  const held = Promise.withResolvers<void>();
  await page.route(`${apiUrl}${artworkPath(slow, "*")}`, async (route) => {
    await held.promise;
    await route.continue();
  });
  await page.evaluate(() => {
    // oxlint-disable-next-line typescript/unbound-method
    const animate = Element.prototype.animate;
    Element.prototype.animate = function (keyframes, options) {
      const animation = animate.call(this, keyframes, options);
      if (animation.id === "page-fade") {
        animation.pause();
        animation.currentTime = 40;
      }
      return animation;
    };
  });
  await page.getByRole("treeitem", { name: /^Grunge\b/ }).click();
  const tile = (title: string) =>
    page.getByRole("gridcell", { name: new RegExp(`^${title}`) }).locator('[data-slot="artwork"]');
  const cover = tile("Bleach").locator("img");
  await expect(cover).toHaveCSS("opacity", "1");
  await expect(cover).toHaveCSS("transition-duration", "0s");
  await expect(tile("Bleach")).toHaveCSS("opacity", "1");
  await expect(tile("Nevermind")).toHaveCSS("opacity", "0");
  await expect(tile("In Utero")).toHaveCSS("opacity", "1");

  // Once the page has appeared, a slow cover shows its tile and fades in as usual.
  await page.evaluate(() => {
    for (const animation of document.getAnimations()) {
      if (animation.id === "page-fade") animation.finish();
    }
  });
  await expect(tile("Nevermind")).toHaveCSS("opacity", "1");
  held.resolve();
  const late = tile("Nevermind").locator("img");
  await expect(late).toHaveCSS("opacity", "1");
  await expect(late).toHaveCSS("transition-duration", "0.15s");
});

test("the inspector edits the artwork URL, refusing one that isn't https", async ({ page }) => {
  await signIn(page, accounts.artworkEdited);
  await live(page);
  const grunge = await created(page, "Grunge");
  const record = album("In Utero");
  await added(page, [record], grunge.id);
  await page.goto(`/l/${grunge.id}?album=${record.id}`);
  await live(page);
  await page.keyboard.press("e");

  const field = inspector(page).getByRole("textbox", { name: "Artwork URL" });
  await field.fill("http://images.example/in-utero.png");
  await field.press("Enter");
  await expect(inspector(page)).toContainText(
    "Give the artwork as an https link, such as https://example.com/cover.jpg.",
  );
  await field.fill("https://images.example/in-utero.png");
  await field.press("Enter");
  await saved(page);
  await expect(rowOf(page, "Grunge", "In Utero").locator("img")).toHaveAttribute(
    "src",
    new RegExp(`^${apiUrl}/img/`),
  );
});

test("Find artwork in the inspector offers covers, and saves the one chosen", async ({ page }) => {
  await signIn(page, accounts.artworkFound);
  await live(page);
  const thrash = await created(page, "Thrash");
  const record = album("Kill 'Em All", { artistCredit: "Metallica", originalYear: 1983 });
  await added(page, [record], thrash.id);
  await page.goto(`/l/${thrash.id}?album=${record.id}`);
  await live(page);
  await page.keyboard.press("e");

  // "Find", a ghost button to the right of the Artwork URL field, on its row (TON-124).
  const find = inspector(page).getByRole("button", { name: "Find artwork" });
  await expect(find).toHaveText("Find");
  const field = await inspector(page).getByRole("textbox", { name: "Artwork URL" }).boundingBox();
  const button = await find.boundingBox();
  expect(button && field && button.x >= field.x + field.width).toBe(true);
  expect(
    button && field && Math.abs(button.y + button.height / 2 - (field.y + field.height / 2)),
  ).toBeLessThan(2);
  await find.click();
  const covers = page.getByRole("list", { name: "Covers" });
  await expect(covers.getByRole("button")).toHaveCount(2);
  await expect(covers.locator("img").first()).toHaveAttribute(
    "src",
    new RegExp(`^${apiUrl}/img/[\\w-]{22}/[\\w-]+$`),
  );
  expect(await violations(page, '[data-slot="popover-content"]')).toEqual([]);

  await expect(covers.getByRole("button").first()).toHaveAccessibleName(
    "Kill ’Em All 1983 · Album",
  );
  await covers.getByRole("button", { name: /^Kill ’Em All 1983/ }).click();
  await expect(covers).toHaveCount(0);
  await saved(page);
  await expect(inspector(page).getByRole("textbox", { name: "Artwork URL" })).toHaveValue(
    "https://images.example/kill-em-all.png",
  );
  await expect(rowOf(page, "Thrash", "Kill 'Em All").locator("img")).toHaveAttribute(
    "src",
    new RegExp(`^${apiUrl}/img/`),
  );
});

test("Find artwork in the manual entry form fills the Artwork URL, and says what it can't find", async ({
  page,
}) => {
  await signIn(page, accounts.artworkFoundForm);
  await live(page);
  await page.goto("/c");
  await live(page);
  await page.getByRole("button", { name: "Add album" }).click();
  await page
    .getByRole("dialog", { name: "Add albums" })
    .getByRole("button", { name: "Enter manually" })
    .click();
  const form = page.getByRole("dialog", { name: "New album" });
  const find = form.getByRole("button", { name: "Find artwork" });
  const covers = page.getByRole("list", { name: "Covers" });

  // It waits for a title and an artist.
  await expect(find).toHaveAttribute("aria-disabled", "true");
  await form.getByRole("textbox", { name: "Title" }).fill("Kill 'Em All");
  await form.getByRole("textbox", { name: "Artist" }).fill("Metallica");
  await find.click();
  await covers.getByRole("button", { name: /^Kill ’Em All for One/ }).click();
  await expect(covers).toHaveCount(0);
  await expect(form.getByRole("textbox", { name: "Artwork URL" })).toHaveValue(
    "https://images.example/kill-em-all-for-one.png",
  );

  await form.getByRole("textbox", { name: "Artist" }).fill("Nobody Known");
  await find.click();
  await expect(page.getByText("No covers found.")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByText("No covers found.")).toHaveCount(0);
  await expect(form).toBeVisible();

  await form.getByRole("textbox", { name: "Artist" }).fill("Down");
  await find.click();
  await expect(page.getByRole("alert")).toContainText("Couldn't reach MusicBrainz. Try again.");
  await expect(page.getByRole("button", { name: "Try again" })).toBeVisible();
});
