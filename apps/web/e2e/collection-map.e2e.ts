import { bootstrapSchema, type Container } from "@tonaris/domain";

import { accounts } from "./support/accounts";
import { signIn } from "./support/sign-in";
import { expect, test } from "./support/test";
import { insert, list, live, rename, violations } from "./support/workspace";

const folder = (name: string, parentId: string | null = null): Container => ({
  ...list(name),
  kind: "folder",
  parentId,
});

test.use({ storageState: { cookies: [], origins: [] } });
test("collection map follows the live tree, finds a list and restores its view on Back", async ({
  page,
}) => {
  await signIn(page, accounts.collectionMap);
  await live(page);
  await page.getByRole("link", { name: "Collection map" }).click();
  const map = page.getByRole("main");
  await expect(map.getByText(/make your first folder/)).toBeVisible();
  const show = map.getByRole("switch", { name: "Show lists" });
  await insert(page, list("Standalone"));
  await expect(map.getByText("Turn on Show lists to see your lists.")).toBeVisible();
  await show.click();
  await expect(map.getByRole("link", { name: "Standalone, list" })).toBeVisible();
  await show.click();
  await expect(show).not.toBeChecked();
  const metal = folder("Metal");
  const thrash = folder("Thrash", metal.id);
  const bay = { ...list("Bay Area"), parentId: thrash.id };
  const jazz = folder("Jazz");
  await insert(page, metal, thrash, bay, jazz, { ...list("Кино"), parentId: jazz.id });
  const leaf = map.getByRole("link", { name: "Metal / Thrash / Bay Area, list" });
  await expect(map.getByText("3 folders · 3 lists")).toBeVisible();
  await expect(map.getByRole("link", { name: "Metal / Thrash, folder" })).toBeVisible();
  await expect(leaf).toHaveCount(0);
  await expect(map.locator(".map-branch")).toHaveCount(3);
  const search = map.getByRole("searchbox");
  await search.fill("Bay");
  await expect(map.getByText(/No folders found/)).toBeVisible();
  await search.press("Escape");
  await show.press("Space");
  await expect(show).toBeChecked();
  await expect(map.getByRole("link", { name: "Standalone, list" })).toBeVisible();
  await expect(leaf).toBeVisible();
  expect(await violations(page, "main")).toEqual([]);
  await leaf.focus();
  await map.getByRole("link", { name: "Metal, folder" }).hover();
  await expect(map.getByText("1 folder · 1 list")).toBeVisible();
  await map.getByRole("heading").hover();
  await expect(leaf).toBeFocused();
  await expect(map.getByText("0 albums")).toBeVisible();
  await map.getByRole("link", { name: "Metal, folder" }).click();
  await expect(page).toHaveURL("/map?folder=" + metal.id);
  await map.getByRole("link", { name: "Open folder Metal" }).click();
  await expect(page).toHaveURL("/f/" + metal.id);
  await page.goBack();
  await expect(map.getByRole("link", { name: "Open folder Metal" })).toBeVisible();
  await page.goBack();
  await expect(leaf).toBeVisible();
  await rename(page, bay.id, "München");
  await expect(map.getByRole("link", { name: /München/ })).toBeVisible();
  await page.emulateMedia({ reducedMotion: "reduce" });
  const find = map.getByRole("searchbox", { name: "Find on map" });
  await find.fill("kino");
  await expect(map.getByRole("button", { name: "Jazz / Кино" })).toBeVisible();
  await find.fill("munchen");
  await find.press("Enter");
  const found = map.getByRole("link", { name: /München/ });
  await expect(found).toBeFocused();
  await expect(found).toHaveCSS("animation-name", "none");
  await expect(map.getByText("Metal / Thrash / München", { exact: true })).toBeVisible();
  const at = await found.boundingBox();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL("/l/" + bay.id);
  await page.goBack();
  await expect.poll(() => found.boundingBox()).toEqual(at);
  await expect(show).toBeChecked();
  await show.click();
  await expect(found).toHaveCount(0);
  await expect(map.getByRole("button", { name: "Zoom out" })).toBeDisabled();
  await page.reload();
  await expect(show).toBeVisible();
  await expect(show).not.toBeChecked();
  await search.fill("Thrash");
  await search.press("Enter");
  await expect(map.getByRole("link", { name: "Metal / Thrash, folder" })).toBeFocused();
  await expect(map.getByText("0 folders · 1 list")).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL("/map?folder=" + thrash.id);
  const center = map.getByRole("link", { name: "Open folder Thrash" });
  await expect(center).toBeFocused();
  expect(
    await map.evaluate((el) =>
      el.getAnimations({ subtree: true }).some((a) => a.id === "map-flight"),
    ),
  ).toBe(false);
  await expect(show).toBeChecked();
  await expect(show).toBeDisabled();
  await expect(map.getByRole("link", { name: "München, list" })).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL("/f/" + thrash.id);
  await page.goBack();
  await expect(center).toBeVisible();
  await page.goBack();
  await expect(show).not.toBeChecked();
  await map.getByRole("button", { name: "Fit map" }).click();
  await expect(map.getByRole("button", { name: "Zoom out" })).toBeDisabled();
  const home = map.getByRole("link", { name: "Collection", exact: true });
  await home.hover();
  const before = (await home.boundingBox())!;
  await page.mouse.down();
  await page.mouse.move(before.x + 110, before.y + 30, { steps: 5 });
  await page.mouse.up();
  await expect.poll(async () => (await home.boundingBox())?.x).toBeGreaterThan(before.x + 50);
  await home.hover();
  await page.mouse.wheel(0, -240);
  await expect(map.getByRole("button", { name: "Zoom out" })).toBeEnabled();
  await home.click();
  await expect(page).toHaveURL("/c");
});

test("panning a dense collection map keeps the same connections and never replays their entrance", async ({
  page,
}) => {
  const roots = Array.from({ length: 12 }, (_, i) => folder("Genre " + i));
  const inside = Array.from({ length: 281 }, (_, i) =>
    folder("Folder " + i, roots[i % roots.length]!.id),
  );
  const rows = Array.from({ length: 1691 }, (_, i) => ({
    ...list("List " + i),
    parentId: inside[i % inside.length]!.id,
  }));
  await page.route("**/v1/sync/details/bootstrap", async (route) => {
    const response = await route.fetch();
    const snapshot = bootstrapSchema.parse(await response.json());
    await route.fulfill({
      response,
      json: { ...snapshot, containers: roots.concat(inside, rows) },
    });
  });
  await page.setViewportSize({ width: 1608, height: 1044 });
  await signIn(page, accounts.mapPan);
  await page.getByRole("link", { name: "Collection map" }).click();
  const map = page.getByRole("main");
  await expect(map.getByText("293 folders · 1691 lists")).toBeVisible();
  await expect(map.getByRole("switch", { name: "Show lists" })).not.toBeChecked();
  expect(await map.locator(".map-branch").count()).toBeLessThanOrEqual(293);
  await map.getByRole("switch", { name: "Show lists" }).click();
  await expect.poll(() => map.locator(".map-branch").count()).toBeGreaterThan(293);
  const home = map.getByRole("link", { name: "Collection", exact: true });
  await home.hover();
  const lines = map.locator(".map-branch path");
  await expect(lines.first()).toBeAttached();
  await map.evaluate(async (el) =>
    Promise.allSettled(el.getAnimations({ subtree: true }).map((a) => a.finished)),
  );
  const before = (await home.boundingBox())!;
  const paths = await map.evaluateHandle((el) =>
    Array.from(el.querySelectorAll(".map-branch path")),
  );
  await page.mouse.down();
  await page.mouse.move(before.x + 47, before.y + 47, { steps: 10 });
  await page.mouse.up();
  await expect.poll(async () => (await home.boundingBox())!.x).toBeGreaterThan(before.x + 12);
  expect(await paths.evaluate((nodes) => nodes.filter((n) => !n.isConnected).length)).toBe(0);
  await map.getByRole("button", { name: "Zoom in" }).click();
  await map.getByRole("button", { name: "Fit map" }).click();
  await expect(lines.first()).toHaveCSS("animation-name", "none");
  await expect(map.locator(".map-link").first()).toHaveCSS("animation-name", "none");
});

test("the collection map explores a folder, reveals its lists and restores the previous camera", async ({
  page,
}) => {
  await signIn(page, accounts.mapFocus);
  await live(page);
  const metal = folder("Metal");
  const post = folder("Post-Metal", metal.id);
  const empty = folder("Empty", metal.id);
  const band = { ...list("Amenra"), parentId: post.id };
  const sibling = folder("Jazz");
  await insert(page, metal, post, empty, band, sibling);
  await page.getByRole("link", { name: "Collection map" }).click();
  const map = page.getByRole("main");
  const link = (name: string) => map.getByRole("link", { name, exact: true });
  const show = map.getByRole("switch", { name: "Show lists" });
  const search = map.getByRole("searchbox");
  const trail = map.getByRole("navigation", { name: "Map path" });
  await link("Metal, folder").click();
  await expect(link("Open folder Metal")).toBeVisible();
  await expect(link("Jazz, folder")).toHaveCount(0);
  await expect(map.getByText("2 folders · 1 list")).toBeVisible();
  await search.fill("Jazz");
  await expect(map.getByText(/No folders found/)).toBeVisible();
  await search.press("Escape");
  await search.fill("Post");
  await search.press("Enter");
  const node = link("Post-Metal, folder");
  await expect(node).toBeVisible();
  await expect(map.locator("[inert]")).toHaveCount(0);
  const at = await node.boundingBox();
  await node.click();
  await expect(page).toHaveURL("/map?folder=" + post.id);
  await expect(trail).toContainText("Post-Metal");
  await expect(show).toBeChecked();
  await expect(show).toBeDisabled();
  await expect(link("Empty, folder")).toHaveCount(0);
  await expect(show).toHaveAccessibleDescription("Automatic");
  await search.fill("Amenra");
  await search.press("Enter");
  await expect(link("Amenra, list")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL("/l/" + band.id);
  await page.goBack();
  await expect(link("Amenra, list")).toBeVisible();
  await page.goBack();
  await expect.poll(() => node.boundingBox()).toEqual(at);
  await expect(show).not.toBeChecked();
  await map.getByRole("button", { name: "Fit map" }).click();
  await link("Empty, folder").click();
  await expect(map.getByText("This folder is empty.")).toBeVisible();
  await expect(link("Open folder Empty")).toBeVisible();
  const only = folder("Only child", empty.id);
  await insert(page, only);
  await search.fill("Only child");
  await search.press("Enter");
  await expect(link("Only child, folder")).toBeFocused();
  await page.evaluate(async (id) => {
    await window.tonarisSync?.containers
      .update(id, (draft) => {
        draft.parentId = null;
      })
      .when("settled");
  }, only.id);
  await expect(map.getByText("This folder is empty.")).toBeVisible();
  await expect(link("Open folder Empty")).toBeInViewport({ ratio: 1 });
  await rename(page, metal.id, "Heavy");
  await trail.getByRole("link", { name: "Heavy" }).click();
  await expect(link("Open folder Heavy")).toBeVisible();
  await expect(map.locator("[inert]")).toHaveCount(0);
  expect(await violations(page, "main")).toEqual([]);
  await link("Whole collection map").click();
  await expect(page).toHaveURL("/map");
  await expect(link("Jazz, folder")).toBeVisible();
  await page.goto("/map?folder=" + band.id);
  await expect(page).toHaveURL("/map");
  await expect(link("Heavy, folder")).toBeVisible();
});
