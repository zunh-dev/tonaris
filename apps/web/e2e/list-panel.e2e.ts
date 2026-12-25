import { accounts } from "./support/accounts";
import { signIn } from "./support/sign-in";
import { expect, test } from "./support/test";
import { added, album, created, live, saved, violations } from "./support/workspace";

test.use({ storageState: { cookies: [], origins: [] } });

test("a wide list keeps its place through review, decade jumps and album edits", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await signIn(page, accounts.listPanel);
  await live(page);
  const list = await created(page, "Origin");
  const concert = album("On stage", { isLive: true, originalYear: null, recordingYearStart: 1995 });
  const studio = Array.from({ length: 35 }, (_, i) =>
    album(`Studio ${i + 1}`, {
      originalYear: 1987,
      artworkUrl: "https://images.example/bleach.png",
    }),
  );
  await added(page, [...studio, concert], list.id);
  await page.goto(`/l/${list.id}`);
  await live(page);
  const panel = page.getByRole("complementary", { name: "List", exact: true });
  const view = page.getByRole("radio", { name: "View", exact: true });
  const edit = page.getByRole("radio", { name: "Edit", exact: true });
  await expect(panel).toBeVisible();
  await expect(panel.getByRole("textbox")).toHaveCount(0);
  await expect(panel.getByRole("button", { name: "List actions" })).toHaveCount(0);
  await expect(panel.getByRole("button", { name: "Review" })).toHaveCount(0);
  await expect(panel.getByRole("button", { name: "Share", exact: true })).toBeVisible();
  await expect(
    panel.getByRole("button", { name: /36 Albums.*1 Live.*1987–1995 Years/ }),
  ).toBeVisible();
  await expect(panel.getByRole("button", { name: /recording year|release year/i })).toHaveCount(0);
  const decade = panel.getByRole("button", { name: /1 album.*1990s/ });
  await expect(decade).toBeVisible();
  expect(await violations(page, 'aside[aria-label="List"]')).toEqual([]);
  const grid = page.getByRole("grid", { name: "Origin" });
  const item = grid.getByText("On stage", { exact: true });
  await page.getByRole("button", { name: "Rows", exact: true }).click();
  await decade.click();
  await expect(item).toBeInViewport();
  const row = await item.boundingBox();
  await item.click();
  await expect(page.getByRole("complementary", { name: "Album", exact: true })).toBeVisible();
  await expect.poll(() => item.boundingBox()).toEqual(row);
  await page.keyboard.press("Escape");
  await expect(panel).toBeVisible();
  await expect.poll(() => item.boundingBox()).toEqual(row);

  await page.getByRole("button", { name: "Gatefold", exact: true }).click();
  const cover = page.locator(".spotlight-art");
  await expect(cover).toBeVisible();
  await cover.hover({ position: { x: 8, y: 8 } });
  await cover.evaluate(async (node) => {
    await Promise.all(node.getAnimations().map((effect) => effect.finished));
  });
  await expect(cover).toHaveCSS("transform", "none");
  const coverBox = await cover.boundingBox();
  await cover.click();
  const albumPanel = page.getByRole("complementary", { name: "Album", exact: true });
  await expect(albumPanel).toBeVisible();
  await expect(albumPanel.getByRole("button", { name: "Use as list header" })).toHaveCount(0);
  await expect.poll(() => cover.boundingBox()).toEqual(coverBox);
  await page.keyboard.press("Escape");
  await expect(panel).toBeVisible();
  await expect.poll(() => cover.boundingBox()).toEqual(coverBox);
  await page.getByRole("button", { name: "Rows", exact: true }).click();

  const width = await panel.boundingBox();
  await edit.click();
  await expect(panel.getByRole("textbox", { name: "Name", exact: true })).toBeVisible();
  await expect.poll(() => panel.boundingBox()).toEqual(width);
  await panel.getByRole("button", { name: "Review" }).click();
  await expect(page.getByRole("complementary", { name: "Review" })).toBeVisible();
  await view.click();
  await expect(decade).toBeVisible();
  await expect(page.getByRole("complementary", { name: "Review" })).toHaveCount(0);
  await edit.click();
  await panel.getByRole("button", { name: "Artwork 1", exact: true }).click();
  const review = page.getByRole("complementary", { name: "Review" });
  const artwork = review.getByRole("textbox", { name: "Artwork URL" });
  await artwork.fill("https://images.example/in-utero.png");
  await artwork.press("Enter");
  await expect(review.getByText("Every album has artwork.")).toBeVisible();
  await review.getByRole("button", { name: "List", exact: true }).click();
  await expect(panel.getByRole("button", { name: "Artwork 1", exact: true })).toHaveCount(0);
  await panel.getByRole("button", { name: "Link 36" }).click();
  const link = review.getByRole("textbox", { name: "Service link" }).first();
  await link.fill("https://open.spotify.com/album/1KQ1Pf4ikoK1jBbOtOHvOv");
  await link.press("Enter");
  await review.getByRole("button", { name: "List", exact: true }).click();
  await expect(panel.getByRole("button", { name: "Link 35" })).toBeVisible();
  await saved(page);
  const checkLayout = async (layout: "Grid" | "Rows") => {
    await page.getByRole("button", { name: layout, exact: true }).click();
    await decade.click();
    await expect(item).toBeInViewport();
    const box = await item.boundingBox();
    await item.click();
    await expect(albumPanel).toBeVisible();
    await expect.poll(() => item.boundingBox()).toEqual(box);
    await albumPanel.getByRole("button", { name: "Close album" }).click();
    await expect(panel).toBeVisible();
    await expect.poll(() => item.boundingBox()).toEqual(box);
  };
  await checkLayout("Grid");
  const heading = page.locator(".panorama-name");
  expect(
    await heading.evaluate((node) => parseFloat(getComputedStyle(node).paddingBottom)),
  ).toBeGreaterThan(0);
  await item.click();
  await page.keyboard.press("Escape");
  await expect(panel).toBeVisible();
  const card = grid.getByRole("gridcell").filter({ hasText: "On stage" });
  await expect(card).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(card).toHaveAttribute("data-open", "true");
  await expect(card).toBeFocused();
  await expect(card).toHaveCSS("outline-style", "solid");
  await expect(card.locator('[data-slot="artwork"]')).toHaveCSS("outline-style", "none");
  await page.keyboard.press("Escape");
  await expect(panel).toBeVisible();
  await checkLayout("Rows");
  const listName = panel.getByRole("textbox", { name: "Name", exact: true });
  await listName.fill("");
  await panel.getByRole("button", { name: /Last opened.*On stage/ }).click();
  await expect(page.getByRole("complementary", { name: "Album" })).toBeVisible();
  await page.getByRole("radio", { name: "View", exact: true }).click();
  await expect(listName).toBeFocused();
  await expect(listName).toHaveAttribute("aria-invalid", "true");
  await listName.press("Escape");
  await expect(listName).toHaveValue("Origin");
  await panel.getByRole("button", { name: /Last opened.*On stage/ }).click();
  await page.getByRole("button", { name: "Previous album", exact: true }).click();
  await expect(page.getByRole("complementary", { name: "Album" })).toContainText("35 / 36");
  await page.getByRole("button", { name: "Close album" }).click();
  await page.getByRole("button", { name: "Gatefold", exact: true }).click();
  await decade.click();
  await expect(page.getByRole("main").getByText("On stage", { exact: true }).first()).toBeVisible();
  await panel.getByRole("button", { name: /36 Albums/ }).click();
  await expect(decade).toBeHidden();
  await saved(page);
  await page.reload();
  await live(page);
  await expect(panel.getByRole("button", { name: /36 Albums/ })).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  await page.setViewportSize({ width: 1099, height: 900 });
  await expect(panel).toHaveCount(0);
  await view.click();
  await expect(panel).toHaveCount(0);
  await page.setViewportSize({ width: 1100, height: 900 });
  await expect(panel).toBeVisible();
  await expect(panel.getByRole("textbox")).toHaveCount(0);
});
