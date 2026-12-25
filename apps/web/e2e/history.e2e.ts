import { bootstrapSchema, uuidv7 } from "@tonaris/domain";

import { accounts, apiUrl } from "./support/accounts";
import { signIn } from "./support/sign-in";
import { expect, test } from "./support/test";
import { added, album, live, saved, violations } from "./support/workspace";

test.use({ storageState: { cookies: [], origins: [] } });
test("an owner selects just one change and can look back a day", async ({ page }) => {
  await signIn(page, accounts.history);
  await live(page);
  const records = [album("Green"), album("Red")];
  await added(page, records);
  await saved(page);
  const result = await page.request.post(apiUrl + "/v1/batches", {
    headers: { origin: new URL(page.url()).origin },
    data: {
      batchId: uuidv7(),
      items: records.map((r) => ({
        name: "album.describe",
        args: { id: r.id, description: r.title + " sleeve" },
        base: { description: null },
        mutationId: uuidv7(),
      })),
    },
  });
  expect(result.ok()).toBe(true);
  await page.goto("/settings/data");
  await page.getByRole("link", { name: "Collection history" }).click();
  const green = page.getByRole("checkbox", { name: /Green sleeve/ });
  await green.check();
  expect(await violations(page, "main")).toEqual([]);
  // Lose the first response after the server commits. Retrying must return the receipt.
  await page.route(
    "**/v1/history/undo",
    async (route) => {
      await route.fetch();
      await route.abort();
    },
    { times: 1 },
  );
  await page.getByRole("button", { name: "Undo selected" }).click();
  await expect(page.getByRole("button", { name: "Retry undo" })).toBeVisible();
  await page.getByRole("button", { name: "24 hours ago" }).click();
  await page.getByRole("button", { name: "Recent changes" }).click();
  await page.getByRole("button", { name: "Retry undo" }).click();
  await expect(page.getByText(/Green · Undone/)).toBeVisible();
  await expect(page.getByRole("checkbox", { name: /Red sleeve/ })).not.toBeChecked();
  const current = await page.request.get(apiUrl + "/v1/sync/details/bootstrap");
  const { albums } = bootstrapSchema.parse(await current.json());
  expect(albums.find((r) => r.title === "Green")?.description).toBeNull();
  expect(albums.find((r) => r.title === "Red")?.description).toBe("Red sleeve");
  await page.getByRole("button", { name: "24 hours ago" }).click();
  await expect(page.getByText("No folders or lists to show.")).toBeVisible();
});
