// What a view shows: its own choices, else the account defaults (FR-05.2, FR-11.7, DS-44).

import { describe, expect, test } from "bun:test";

import { appViewDefaults, unsetView, type ViewPrefs } from "@tonaris/domain";

import { defaultsFrom, presentationOf } from "./presentation";

const view = (values: Partial<ViewPrefs>): ViewPrefs => ({ ...unsetView("unsorted"), ...values });

describe("a view's presentation (FR-11.7)", () => {
  test("a view with no choice shows DS-44's first-time defaults", () => {
    expect(presentationOf("albums", undefined, appViewDefaults)).toEqual({
      sortMode: "year",
      sortDir: "asc",
      grouped: false,
      layout: "rows",
    });
    // Folders open as cards (TON-174).
    expect(presentationOf("containers", undefined, appViewDefaults)).toEqual({
      sortMode: "manual",
      sortDir: "asc",
      grouped: false,
      layout: "grid",
    });
  });

  test("a remembered sort wins over the defaults, and unset choices follow them", () => {
    const defaults = { ...appViewDefaults, listSortMode: "name" as const, grouped: true };
    expect(presentationOf("albums", undefined, defaults).sortMode).toBe("name");
    expect(presentationOf("albums", view({ sortMode: "year", sortDir: "desc" }), defaults)).toEqual(
      { sortMode: "year", sortDir: "desc", grouped: true, layout: "rows" },
    );
    expect(presentationOf("albums", view({ grouped: false, layout: "grid" }), defaults)).toEqual({
      sortMode: "name",
      sortDir: "asc",
      grouped: false,
      layout: "grid",
    });
  });

  test("folders and the root are always combined, and take their layout from their own default", () => {
    expect(
      presentationOf("containers", view({ sortMode: "created", sortDir: "desc", grouped: true }), {
        ...appViewDefaults,
        grouped: true,
        layout: "grid",
        folderLayout: "rows",
      }),
    ).toEqual({ sortMode: "created", sortDir: "desc", grouped: false, layout: "rows" });
    // A folder's own choice wins (TON-174).
    expect(
      presentationOf("containers", view({ layout: "grid" }), {
        ...appViewDefaults,
        folderLayout: "rows",
      }).layout,
    ).toBe("grid");
  });

  test("a mode the view's kind doesn't take gives way to the default", () => {
    expect(
      presentationOf("containers", view({ sortMode: "year", sortDir: "desc" }), appViewDefaults),
    ).toMatchObject({ sortMode: "manual", sortDir: "asc" });
  });

  test("Gatefold follows the account until a personal layout wins", () => {
    const defaults = { ...appViewDefaults, gatefold: true };
    expect(presentationOf("albums", undefined, defaults).gatefold).toBe(true);
    expect(presentationOf("albums", view({ layout: "grid" }), defaults).gatefold).toBeFalsy();
    expect(presentationOf("containers", undefined, defaults).gatefold).toBeFalsy();
    const single = presentationOf("albums", view({ gatefold: true }), appViewDefaults);
    expect(defaultsFrom("albums", single).gatefold).toBe(true);
  });

  test("saving as the default takes the choices of the view's kind", () => {
    const shown = presentationOf("albums", view({ grouped: true }), appViewDefaults);
    expect(defaultsFrom("albums", shown)).toEqual({
      listSortMode: "year",
      listSortDir: "asc",
      grouped: true,
      layout: "rows",
      gatefold: false,
    });
    expect(
      defaultsFrom("containers", presentationOf("containers", undefined, appViewDefaults)),
    ).toEqual({ folderSortMode: "manual", folderSortDir: "asc", folderLayout: "grid" });
  });
});
test("Gatefold follows an album preference, falls back for older clients and never takes over folders", () => {
  const defaults = { ...appViewDefaults, gatefold: true };
  expect(presentationOf("albums", undefined, defaults).gatefold).toBe(true);
  expect(presentationOf("containers", undefined, defaults).gatefold).toBeUndefined();
  expect(presentationOf("albums", view({ layout: "grid" }), defaults).gatefold).toBeUndefined();
  const explicit = presentationOf(
    "albums",
    view({ layout: "grid", gatefold: true }),
    appViewDefaults,
  );
  expect(explicit).toMatchObject({ layout: "grid", gatefold: true });
  expect(defaultsFrom("albums", explicit).gatefold).toBe(true);
});
