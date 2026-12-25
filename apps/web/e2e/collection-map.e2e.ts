import type { Container } from "@tonaris/domain";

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
  const metal = folder("Metal");
  const thrash = folder("Thrash", metal.id);
  const bay = { ...list("Bay Area"), parentId: thrash.id };
  const jazz = folder("Jazz");
  await insert(page, metal, thrash, bay, jazz, { ...list("Кино"), parentId: jazz.id });
  const leaf = map.getByRole("link", { name: "Metal / Thrash / Bay Area, list" });
  await expect(leaf).toBeVisible();
  await expect(map.getByText("3 folders · 2 lists")).toBeVisible();
  expect(await violations(page, "main")).toEqual([]);
  await leaf.focus();
  await map.getByRole("link", { name: "Metal, folder" }).hover();
  await expect(map.getByText("1 folder · 1 list")).toBeVisible();
  await map.getByRole("heading").hover();
  await expect(leaf).toBeFocused();
  await expect(map.getByText("0 albums")).toBeVisible();
  await map.getByRole("link", { name: "Metal, folder" }).click();
  await expect(page).toHaveURL("/f/" + metal.id);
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
