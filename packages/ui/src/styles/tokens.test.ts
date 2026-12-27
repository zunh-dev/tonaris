// The token test (DS-14): contrast targets, the DS-12 values as tuned, no primitives outside tokens.css, and the
// text sizes the class merging knows (DS-13).

import { describe, expect, test } from "bun:test";
import path from "node:path";

import { washColor } from "../lib/wash";
import { contrastOnGround, contrastRatio, parseOklch, toHex } from "./color";
import { textSizes } from "./text-sizes";
import { readTokens, tokensPath } from "./tokens";

const tokens = await readTokens();
const surfaces = ["bg-app", "bg-panel", "bg-raised", "bg-hover"];

/** Every pair below its minimum, as `fg on bg: ratio < minimum`; empty when all pass. */
function failures(foregrounds: string[], backgrounds: string[], minimum: number): string[] {
  return foregrounds.flatMap((foreground) =>
    backgrounds.flatMap((background) => {
      const ratio = contrastRatio(tokens.color(foreground), tokens.color(background));
      return ratio < minimum
        ? [`${foreground} on ${background}: ${ratio.toFixed(2)}:1 < ${minimum}:1`]
        : [];
    }),
  );
}

/** Every foreground below 4.5:1 on a translucent `ground` over each backdrop, by name and ratio. */
function failuresOnGround(foregrounds: string[], ground: string, backdrops: string[]): string[] {
  return foregrounds.flatMap((foreground) =>
    backdrops.flatMap((backdrop) => {
      const behind = backdrop === "white" ? parseOklch("oklch(1 0 0)") : tokens.color(backdrop);
      const ratio = contrastOnGround(tokens.color(foreground), tokens.color(ground), behind);
      return ratio < 4.5
        ? [`${foreground} on ${ground} over ${backdrop}: ${ratio.toFixed(2)}:1`]
        : [];
    }),
  );
}

describe("DS-14 contrast targets", () => {
  test("informational text reaches 4.5:1 on every surface", () => {
    expect(failures(["fg-primary", "fg-secondary", "fg-tertiary"], surfaces, 4.5)).toEqual([]);
  });

  test("input borders, the focus ring and status colors reach 3:1 on every surface", () => {
    const boundaries = [
      "border-strong",
      "focus",
      "status-success",
      "status-warning",
      "status-danger",
      "status-info",
    ];
    expect(failures(boundaries, surfaces, 3)).toEqual([]);
  });

  test("primary buttons: the label reaches 4.5:1 on the fill, and the fill 3:1 on the panel", () => {
    expect(failures(["fg-on-accent"], ["accent-fill"], 4.5)).toEqual([]);
    expect(failures(["accent-fill"], ["bg-app", "bg-panel"], 3)).toEqual([]);
  });

  test("a cover's label reaches 4.5:1 on its ground, even over a white cover (DS-22)", () => {
    const white = parseOklch("oklch(1 0 0)");
    const ratio = contrastOnGround(
      tokens.color("fg-on-artwork"),
      tokens.color("bg-on-artwork"),
      white,
    );
    expect(ratio).toBeGreaterThanOrEqual(4.5);
  });

  test("text on a frosted layer reaches 4.5:1, even over a white cover (DS-16, TON-168)", () => {
    expect(
      failuresOnGround(["fg-primary", "fg-secondary", "fg-tertiary"], "bg-frosted", ["white"]),
    ).toEqual([]);
  });

  test("text in a field reaches 4.5:1 on the panel and in a dialog (DS-20, TON-168)", () => {
    expect(
      failuresOnGround(["fg-primary", "fg-tertiary"], "bg-field", [
        "bg-panel",
        "bg-raised",
        "bg-app",
      ]),
    ).toEqual([]);
  });

  test("text keeps 4.5:1 on the album panel's wash, in a field too, for every cover hue (DS-46, TON-173)", () => {
    const shortfalls = Array.from({ length: 72 }, (_, step) => washColor(step * 5, 1)).flatMap(
      (wash) => {
        const ground = parseOklch(wash);
        const field = tokens.color("bg-field");
        return ["fg-primary", "fg-secondary", "fg-tertiary"].flatMap((foreground) => {
          const plain = contrastRatio(tokens.color(foreground), ground);
          const inField = contrastOnGround(tokens.color(foreground), field, ground);
          return plain < 4.5 || inField < 4.5
            ? [
                `${foreground} on ${wash}: ${plain.toFixed(2)}:1, in a field ${inField.toFixed(2)}:1`,
              ]
            : [];
        });
      },
    );
    expect(shortfalls).toEqual([]);
  });

  test("folder and list colors reach 3:1 on every surface and on a selected row (DS-27, TON-175)", () => {
    const colors = ["red", "orange", "amber", "green", "teal", "blue", "violet", "pink"].map(
      (color) => `folder-${color}`,
    );
    expect(failures(colors, [...surfaces, "bg-selected"], 3)).toEqual([]);
  });

  test("welcome links and the selected sample list reach 4.5:1 (#639)", () => {
    expect(failures(["accent-fill", "accent-solid"], surfaces, 4.5)).toEqual([]);
    expect(failuresOnGround(["accent-solid"], "accent-soft", surfaces)).toEqual([]);
  });

  test("a failing pair is reported by name and ratio", () => {
    expect(failures(["fg-disabled"], ["bg-hover"], 4.5)).toEqual([
      expect.stringMatching(/^fg-disabled on bg-hover: \d\.\d\d:1 < 4\.5:1$/),
    ]);
  });
});

describe("semantic tokens", () => {
  // DS-12, with border.strong, accent.fill and fg.on-accent as tuned against DS-14 on 18 October 2026, and the
  // graphite scale and pale controls from #630.
  const expected: Record<string, string> = {
    "bg-app": "0.174 0.003 285",
    "bg-panel": "0.207 0.003 285",
    "bg-raised": "0.242 0.004 285",
    "bg-hover": "0.275 0.004 285",
    "bg-selected": "0.295 0.006 285",
    "bg-frosted": "0.242 0.004 285 / 0.94",
    "bg-field": "1 0 0 / 0.05",
    "bg-on-artwork": "0.14 0.003 285 / 0.75",
    "border-subtle": "0.309 0.004 285",
    "border-strong": "0.565 0.006 285",
    "border-artwork": "1 0 0 / 0.11",
    "fg-primary": "0.963 0.004 85",
    "fg-secondary": "0.824 0.006 285",
    "fg-tertiary": "0.71 0.007 285",
    "fg-disabled": "0.47 0.005 285",
    "fg-on-accent": "0.174 0.003 285",
    "fg-on-artwork": "0.98 0 0",
    "accent-solid": "0.87 0.018 268",
    "accent-fill": "0.925 0.006 85",
    "accent-soft": "0.87 0.018 268 / 0.12",
    "status-success": "0.72 0.15 155",
    "status-warning": "0.8 0.14 80",
    "status-danger": "0.66 0.19 25",
    "status-info": "0.72 0.11 240",
    focus: "0.87 0.018 268",
  };

  test("have the design spec's values", () => {
    const actual = Object.fromEntries(
      Object.keys(expected).map((name) => {
        const { l, c, h, alpha } = tokens.color(name);
        return [name, `${l} ${c} ${h}${alpha < 1 ? ` / ${alpha}` : ""}`];
      }),
    );
    expect(actual).toEqual(expected);
  });

  test("refer only to primitives or other semantic tokens", () => {
    const direct = [...tokens.semantic].filter(([, value]) => !value.startsWith("var(--"));
    expect(direct).toEqual([]);
  });
});

describe("components use semantic tokens only (DS-10)", () => {
  test("no source outside tokens.css references a primitive", async () => {
    const root = path.resolve(import.meta.dir, "../../../..");
    const primitive = new RegExp(`--(${[...tokens.primitives.keys()].join("|")})\\b`);
    // One glob per directory: Bun.Glob doesn't expand braces that contain a path separator.
    const globs = ["packages/ui/src/**/*.{ts,tsx,css}", "apps/web/src/**/*.{ts,tsx,css}"];
    const files = (
      await Promise.all(
        globs.map((glob) => Array.fromAsync(new Bun.Glob(glob).scan({ cwd: root }))),
      )
    )
      .flat()
      .filter((file) => path.resolve(root, file) !== tokensPath && !file.endsWith(".test.ts"));
    const offenders = (
      await Promise.all(
        files.map(async (file) => {
          const match = primitive.exec(await Bun.file(path.join(root, file)).text());
          return match ? [`${file}: ${match[0]}`] : [];
        }),
      )
    ).flat();
    expect(files.length).toBeGreaterThan(5);
    expect(offenders).toEqual([]);
  });
});

describe("text sizes (DS-13)", () => {
  test("the class merging knows every size tokens.css declares", async () => {
    const css = await Bun.file(tokensPath).text();
    const declared = new Set<string>(
      [...css.matchAll(/--text-([a-z]+):/g)].map(([, name]) => name ?? ""),
    );
    expect(new Set<string>(textSizes)).toEqual(declared);
  });

  test("no size shares a color's name, which Tailwind would read as the color (TON-101)", async () => {
    const css = await Bun.file(tokensPath).text();
    const colors = new Set([...css.matchAll(/--color-([a-z-]+):/g)].map(([, name]) => name ?? ""));
    const clashes = [...css.matchAll(/--text-([a-z]+):/g)]
      .map(([, name]) => name ?? "")
      .filter((name) => colors.has(name))
      .map(
        (name) => `--text-${name} names the --color-${name} color as text-${name}: rename the size`,
      );
    expect(clashes).toEqual([]);
  });
});

describe("DS-110 the installed app's colours", () => {
  test("the manifest and the theme-color meta are bg.app, so a phone's status bar matches the app (DRIFT-087)", async () => {
    const app = toHex(tokens.color("bg-app"));
    const web = path.join(import.meta.dir, "../../../../apps/web");
    const manifest: unknown = JSON.parse(
      await Bun.file(path.join(web, "public/manifest.webmanifest")).text(),
    );
    expect(manifest).toMatchObject({ theme_color: app, background_color: app });
    const root = await Bun.file(path.join(web, "src/routes/__root.tsx")).text();
    expect(/name: "theme-color", content: "(#[0-9a-f]{6})"/.exec(root)?.[1]).toBe(app);
  });

  test("the offline export viewer's palette matches tokens.css (DRIFT-121)", async () => {
    const viewer = await Bun.file(
      path.join(import.meta.dir, "../../../domain/src/export-viewer.ts"),
    ).text();
    for (const name of [
      "bg-app",
      "bg-panel",
      "border-subtle",
      "fg-primary",
      "fg-secondary",
      "accent-fill",
    ]) {
      const match = new RegExp(`--${name}:(oklch\\([^)]+\\))`).exec(viewer)?.[1];
      expect(match, `missing --${name} in export-viewer.ts`).toBeDefined();
      expect(parseOklch(match!)).toEqual(tokens.color(name));
    }
  });
});
