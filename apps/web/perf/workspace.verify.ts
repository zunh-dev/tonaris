// Real collection views on the seeded account (#653, Q-01, TS-120). The isolated
// sync benchmark in q01.perf.ts stays separate so we can compare the two.
import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";

import { expect, type Page, test } from "@playwright/test";

import { bootstrapSchema, sortAlbums, type Album, type Bootstrap } from "@tonaris/domain";

import { signIn } from "../e2e/support/sign-in";
import { live, saved } from "../e2e/support/workspace";
import { verifyApiPort } from "../playwright.verify.config";
import { profiles, throttled } from "./reference";

function pickList(snapshot: Bootstrap) {
  const owned = new Map(snapshot.albums.map((album) => [album.id, album]));
  const groups = new Map<string, Album[]>();
  for (const { listId, albumId } of snapshot.memberships) {
    const album = owned.get(albumId);
    if (!album) continue;
    const list = groups.get(listId);
    if (list) list.push(album);
    else groups.set(listId, [album]);
  }
  for (const [id, albums] of [...groups].toSorted((a, b) => b[1].length - a[1].length)) {
    if (albums.length < 100 || albums.length > 500) continue;
    const list = snapshot.containers.find((row) => row.id === id);
    if (!list) continue;
    const year = sortAlbums(albums, { mode: "year", dir: "asc" })[0];
    const name = sortAlbums(albums, { mode: "name", dir: "asc" })[0];
    if (!year || !name || year.title === name.title) continue;
    return { list, size: albums.length, year, name };
  }
  throw new Error(
    "Seed the workload with a list of 100 to 500 albums and two distinct sort orders.",
  );
}

type Workload = ReturnType<typeof pickList>;
const cell = '[role="grid"] [role="gridcell"] span.text-fg-primary';
const title = '[data-slot="card-title"]';
const artist = 'aside[aria-label="Album"] h2 + p';
const panel = 'aside[aria-label="Album"] h2';
const spotlight = ".spotlight h2";

/** Start inside Chromium, excluding Playwright's own click preparation. Require
 * the expected first result both before and after the next paint opportunity. */
async function measure(
  page: Page,
  target: string,
  expected: string,
  action: () => Promise<void>,
  trigger: "click" | "edit" = "click",
) {
  await page.evaluate(
    ({ selector, text, event }) => {
      const matches = () => {
        const el = document.querySelector(selector);
        if (
          !(el instanceof HTMLElement) ||
          el.textContent !== text ||
          !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })
        )
          return false;
        const rect = el.getBoundingClientRect();
        if (
          rect.width <= 0 ||
          rect.height <= 0 ||
          rect.bottom <= 0 ||
          rect.top >= innerHeight ||
          rect.left >= innerWidth ||
          rect.right <= 0
        )
          return false;
        // A mobile bottom sheet can cover a result without hiding it from the DOM.
        const dialog = document.querySelector('[data-slot="dialog-content"]');
        if (!dialog || dialog.contains(el)) return true;
        const sheet = dialog.getBoundingClientRect();
        return (
          rect.top < sheet.top ||
          rect.left < sheet.left ||
          rect.bottom > sheet.bottom ||
          rect.right > sheet.right
        );
      };
      if (matches()) throw new Error("The requested result is already visible: " + text);
      const elapsed = new Promise<number>((resolve, reject) => {
        const start = (input: Event) => {
          // Check again on each frame. CSS transitions may move the result
          // into view without a DOM mutation.
          function check() {
            if (performance.now() - input.timeStamp > 15000) {
              reject(new Error("Did not paint " + selector + " with " + text));
              return;
            }
            if (!matches()) {
              requestAnimationFrame(check);
              return;
            }
            setTimeout(() => {
              if (matches()) resolve(performance.now() - input.timeStamp);
              else requestAnimationFrame(check);
            }, 0);
          }
          requestAnimationFrame(check);
        };
        document.addEventListener(event, start, { once: true, capture: true });
      });
      Object.assign(window, { workspaceElapsed: elapsed });
    },
    { selector: target, text: expected, event: trigger },
  );
  await action();
  const elapsed: number = await page.evaluate(() => Reflect.get(window, "workspaceElapsed"));
  expect(elapsed).toBeGreaterThan(0);
  return Math.round(elapsed);
}

async function options(page: Page) {
  await page.getByRole("button", { name: /^(Display|View options)$/ }).click();
  const popup = page.getByRole("dialog", { name: "View options" });
  await expect(popup).toBeVisible();
  return (name: string) => popup.getByRole("radio", { name, exact: true }).click();
}
async function dismiss(page: Page) {
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog", { name: "View options" })).toHaveCount(0);
  await saved(page);
}

async function workspace(page: Page, { list, year, name }: Workload) {
  const samples = {
    open: [] as number[],
    sort: [] as number[],
    grid: [] as number[],
    panel: [] as number[],
    edit: [] as number[],
    gatefold: [] as number[],
  };
  const parent = list.parentId ? "/f/" + list.parentId : "/c";
  await page.goto(parent);
  await live(page);
  const link = page.locator('main a[href="/l/' + list.id + '"]').first();
  const grid = page.getByRole("grid", { name: list.name, exact: true });
  const aside = page.getByRole("complementary", { name: "Album" });
  async function visit() {
    await expect(link).toBeVisible();
    samples.open.push(await measure(page, cell, year.title, () => link.click()));
    await expect(grid.getByRole("gridcell").first()).toContainText(year.title);
    const choose = await options(page);
    samples.sort.push(await measure(page, cell, name.title, () => choose("Name")));
    samples.sort.push(await measure(page, cell, year.title, () => choose("Year")));
    samples.grid.push(await measure(page, title, year.title, () => choose("Grid")));
    await dismiss(page);
    samples.panel.push(
      await measure(page, panel, year.title, () => grid.locator(title).first().click()),
    );
    await expect(page).toHaveURL(new RegExp("album=" + year.id));
    await expect(aside).toContainText(year.artistCredit);
    // A phone has no editing controls. Time the same optimistic write on
    // both profiles via the test client, as the isolated benchmark does.
    const credit = async (value: string) => {
      samples.edit.push(
        await measure(
          page,
          artist,
          value,
          () =>
            page.evaluate(
              ({ id, value: creditText }) => {
                const client = window.tonarisSync;
                if (!client) throw new Error("Missing test client");
                document.dispatchEvent(new Event("edit"));
                client.albums.update(id, (row) => {
                  row.artistCredit = creditText;
                });
              },
              { id: year.id, value },
            ),
          "edit",
        ),
      );
      await expect(aside).toContainText(value);
      await saved(page);
    };
    try {
      await credit("Workspace timing");
    } finally {
      const changed = await page.evaluate(
        (id) => window.tonarisSync?.albums.get(id)?.artistCredit === "Workspace timing",
        year.id,
      );
      if (changed) await credit(year.artistCredit);
    }
    await aside.getByRole("button", { name: "Close album" }).click();
    await expect(aside).toHaveCount(0);
    const layout = await options(page);
    samples.gatefold.push(
      await measure(page, spotlight, year.title, async () => {
        await layout("Gatefold");
        await dismiss(page);
      }),
    );
    await (
      await options(page)
    )("Rows");
    await dismiss(page);
    await expect(grid.getByRole("gridcell").first()).toContainText(year.title);
    // Opening and closing the panel also add history entries.
    for (let i = 0; i < 4 && new URL(page.url()).pathname !== parent; i++) {
      // oxlint-disable-next-line no-await-in-loop -- traverse the SPA history in order
      await page.goBack();
    }
    await expect(page).toHaveURL(new RegExp(parent + "$"));
  }
  for (let n = 0; n < 20; n++) {
    // oxlint-disable-next-line no-await-in-loop -- each visit starts in the parent folder
    await visit();
  }
  return Object.fromEntries(
    Object.entries(samples).map(([key, values]) => [
      key,
      {
        first: values[0],
        samples: values,
        p95: values.toSorted((a, b) => a - b)[Math.ceil(values.length * 0.95) - 1],
      },
    ]),
  );
}

test("open, sort and edit a list in the production workspace", async ({ browser }) => {
  const signedIn = await browser.newPage();
  await signIn(signedIn, "workload@tonaris.test");
  const folder = path.join(import.meta.dirname, "..", "playwright", ".perf");
  await mkdir(folder, { recursive: true });
  const state = path.join(folder, "workspace-session.json");
  await signedIn.context().storageState({ path: state });
  const response = await signedIn.request.get(
    "http://localhost:" + verifyApiPort + "/v1/sync/bootstrap",
  );
  expect(response.ok()).toBe(true);
  const snapshot = bootstrapSchema.parse(await response.json());
  const workload = pickList(snapshot);
  await signedIn.context().close();
  const summary: Record<string, unknown> = {
    albums: snapshot.albums.length,
    listSize: workload.size,
  };
  for (const [name, profile] of Object.entries(profiles)) {
    // oxlint-disable-next-line no-await-in-loop -- keep the profiles independent
    const page = await throttled(browser, profile, state);
    try {
      // oxlint-disable-next-line no-await-in-loop
      summary[name] = await workspace(page, workload);
    } finally {
      // oxlint-disable-next-line no-await-in-loop
      await page.context().close();
    }
  }
  const json = JSON.stringify(summary, null, 2);
  await writeFile(path.join(folder, "workspace-" + snapshot.albums.length + ".json"), json + "\n");
  console.log(json);
});

test("opening a large list on a cold and repeat visit", async ({ browser }) => {
  const signedIn = await browser.newPage();
  await signIn(signedIn, "workload@tonaris.test");
  const folder = path.join(import.meta.dirname, "..", "playwright", ".perf");
  await mkdir(folder, { recursive: true });
  const state = path.join(folder, "opening-session.json");
  await signedIn.context().storageState({ path: state });
  const response = await signedIn.request.get(
    "http://localhost:" + verifyApiPort + "/v1/sync/details/bootstrap",
  );
  const snapshot = bootstrapSchema.parse(await response.json());
  const { list } = pickList(snapshot);
  await signedIn.context().close();
  const page = await throttled(browser, profiles.desktop, state);
  await page.addInitScript(() => {
    const observer = new MutationObserver(() => {
      const row = document.querySelector('[aria-label="Opening collection"] li');
      if (
        row &&
        row.getBoundingClientRect().height > 0 &&
        !performance.getEntriesByName("preview").length
      ) {
        performance.mark("preview");
        requestAnimationFrame(() => {
          if (row.isConnected) performance.mark("frame");
        });
      }
      const ready = document.querySelector(
        '[role="grid"] [role="gridcell"] span.text-fg-primary,[data-slot="card-title"],.spotlight h2',
      );
      if (ready && ready.getBoundingClientRect().height > 0) {
        performance.mark("list");
        observer.disconnect();
      }
    });
    observer.observe(document, { subtree: true, childList: true });
  });
  let loads = 0;
  page.on("request", (request) => {
    if (request.method() === "GET" && request.url().endsWith("/sync/details/bootstrap")) loads++;
  });
  async function visit() {
    await page.goto("/l/" + list.id);
    await live(page);
    await page.waitForFunction(() => performance.getEntriesByName("list").length > 0);
    const marks = await page.evaluate(() =>
      Object.fromEntries(
        ["preview", "frame", "list"].map((key) => [
          key,
          Math.round(performance.getEntriesByName(key)[0]?.startTime ?? -1),
        ]),
      ),
    );
    expect(marks.frame).toBeGreaterThan(0);
    expect(marks.list).toBeGreaterThan(marks.frame ?? 0);
    return marks;
  }
  try {
    const cold = await visit();
    console.log("cold", cold, "requests", loads);
    await page.waitForFunction(async () => {
      const name = (await indexedDB.databases()).find((d) =>
        d.name?.startsWith("tonaris-sync:"),
      )?.name;
      if (!name) return false;
      return new Promise<boolean>((resolve) => {
        const open = indexedDB.open(name);
        open.onsuccess = () => {
          const db = open.result;
          const read = db.transaction("copyMeta").objectStore("copyMeta").get("copy");
          read.onsuccess = () => {
            db.close();
            resolve(Boolean(read.result));
          };
        };
      });
    });
    const repeat = await visit();
    console.log("repeat", repeat, "requests", loads);
    expect(loads).toBe(1);
    console.log(JSON.stringify({ albums: snapshot.albums.length, cold, repeat }));
  } finally {
    await page.context().close();
  }
});
