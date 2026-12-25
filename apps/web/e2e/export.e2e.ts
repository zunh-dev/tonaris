// Downloading your data in a real browser (DS-96, DS-97; FR-08.1, FR-08.6, FR-08.7; AC-41): Settings → Data says
// what's in the archive and what isn't, and the button downloads a dated ZIP, then offers it again; the
// account-deletion dialog offers the same download first.

import { readFile, writeFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";

import { unzipSync } from "fflate";

import { uuidv7 } from "@tonaris/domain";

import { accounts, apiUrl } from "./support/accounts";
import { signIn } from "./support/sign-in";
import { expect, test } from "./support/test";
import { added, album, live, created, violations } from "./support/workspace";

const create = (id: string, name: string, parentId: string | null) => ({
  mutationId: uuidv7(),
  name: "container.create",
  args: {
    id,
    name,
    parentId,
    kind: parentId ? "list" : "folder",
    description: null,
    color: null,
    icon: null,
  },
});
const remove = (id: string) => ({
  mutationId: uuidv7(),
  name: "container.delete",
  args: { id, unitId: uuidv7() },
});

test.use({ storageState: { cookies: [], origins: [] } });

test("Settings → Data downloads the archive, then offers it again", async ({
  page,
  browser,
}, testInfo) => {
  await signIn(page, accounts.exporter);
  await live(page);
  const group = await created(page, "Drone");
  const hostile =
    '</script><img src="https://invalid.example/image"><script>document.title="changed"</script>';
  await added(
    page,
    [album("Dopesmoker", { artistCredit: "Sleep", originalYear: 1999 }), album(hostile)],
    group.id,
  );
  await added(page, [album("Unfiled")]);

  // Deleting the child before its parent creates two independently dated Trash units.
  const folder = uuidv7(),
    child = uuidv7();
  const result = await page.request.post(apiUrl + "/v1/batches", {
    headers: { origin: new URL(page.url()).origin },
    data: {
      batchId: uuidv7(),
      items: [
        create(folder, "Old folder", null),
        create(child, "Old list", folder),
        remove(child),
        remove(folder),
      ],
    },
  });
  expect(result.status()).toBe(200);
  await page.goto("/settings/data");
  const section = page.getByRole("region", { name: "Download your data" });
  await expect(section).toContainText("Every album, including Unsorted and Trash");
  await expect(section).toContainText("Your sign-in email and display name");

  const downloading = page.waitForEvent("download");
  await section.getByRole("button", { name: "Download your data" }).click();
  const download = await downloading;
  expect(download.suggestedFilename()).toMatch(/^tonaris-export-\d{8}-\d{4}\.zip$/);
  const bytes = await readFile(await download.path());
  // A ZIP starts with a local file header, and keeps its entries' names readable.
  expect(bytes.subarray(0, 4)).toEqual(Buffer.from([0x50, 0x4b, 0x03, 0x04]));
  for (const name of [
    "tonaris-export.json",
    "tonaris-export.schema.json",
    "collection.md",
    "collection.html",
    "README.md",
  ])
    expect(bytes.includes(name)).toBe(true);

  const file = testInfo.outputPath("collection.html");
  const viewer = unzipSync(bytes)["collection.html"];
  if (!viewer) throw new Error("Missing viewer");
  await writeFile(file, viewer);
  const offline = await browser.newContext({
    offline: true,
    viewport: { width: 360, height: 720 },
  });
  try {
    const copy = await offline.newPage();
    const requests: string[] = [];
    copy.on("request", (request) => {
      if (!request.url().startsWith("file:")) requests.push(request.url());
    });
    await copy.goto(pathToFileURL(file).href);
    await copy.getByRole("button", { name: "List · Drone" }).click();
    await expect(copy.getByText(hostile)).toBeVisible();
    await expect(copy.locator("img")).toHaveCount(0);
    await copy.getByRole("searchbox").fill("sleep");
    await copy.getByText("Dopesmoker").click();
    await expect(copy.getByText("Release type")).toBeVisible();
    await expect(copy.getByText(hostile)).toHaveCount(0);
    await copy.getByRole("button", { name: "Unsorted" }).click();
    await expect(copy.getByText("Unfiled")).toBeVisible();
    await copy.getByRole("button", { name: "Trash", exact: true }).click();
    await expect(copy.getByRole("button", { name: "List · Old list" })).toBeVisible();
    await copy.getByRole("button", { name: "Folder · Old folder" }).click();
    await expect(copy.getByText(/^Deleted .*Expires/)).toBeVisible();
    await expect(copy.getByRole("button", { name: "List · Old list" })).toHaveCount(0);
    await expect(copy).toHaveTitle("Collection · Tonaris");
    expect(requests).toEqual([]);
  } finally {
    await offline.close();
  }
  const again = section.getByRole("button", { name: "Download again" });
  await expect(again).toBeVisible();
  const repeated = page.waitForEvent("download");
  await again.click();
  expect((await repeated).suggestedFilename()).toBe(download.suggestedFilename());
  expect(await violations(page, "main")).toEqual([]);
});

test("the account-deletion dialog offers the download first", async ({ page }) => {
  await signIn(page, accounts.exportBeforeDeleting);
  await live(page);
  await page.goto("/settings/account");
  await page.getByRole("button", { name: "Delete account", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Delete your account?" });
  const first = dialog.getByRole("region", { name: "Download your data first" });
  await expect(first).toBeVisible();
  const downloading = page.waitForEvent("download");
  await first.getByRole("button", { name: "Download your data" }).click();
  expect((await downloading).suggestedFilename()).toMatch(/^tonaris-export-\d{8}-\d{4}\.zip$/);
  await expect(dialog.getByRole("button", { name: "Delete account permanently" })).toBeDisabled();
});
