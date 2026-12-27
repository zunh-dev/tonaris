import { describe, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import {
  bunRunCommands,
  checkReferences,
  checkSkillLinks,
  definedIds,
  directOriginalYear,
  errorCodeDrift,
  repositoryPath,
  specErrorCodes,
} from "./references";

const rootDir = path.resolve(import.meta.dir, "../../..");

describe("definedIds", () => {
  test("reads headings, bold paragraphs, table rows and retired IDs", () => {
    const markdown = [
      "### FR-01 — Lists, folders, Unsorted, and Trash",
      "**FR-01.2 Folders.** Folders hold lists.",
      "| AC-07 | Share a list | … |",
      "- **retired FR-02.7** (edition enrichment)",
      "Cites TS-09 without defining it.",
    ].join("\n");
    expect([...definedIds(markdown)].toSorted()).toEqual(["AC-07", "FR-01", "FR-01.2", "FR-02.7"]);
  });
});

describe("repositoryPath", () => {
  test("keeps repository paths and drops a line number or anchor", () => {
    expect(repositoryPath("apps/web/src/start.ts")).toBe("apps/web/src/start.ts");
    expect(repositoryPath("apps/web/src/start.ts:12")).toBe("apps/web/src/start.ts");
    expect(repositoryPath("docs/deploy.md#feedback-board")).toBe("docs/deploy.md");
    expect(repositoryPath("packages/ui/")).toBe("packages/ui");
  });

  test("skips placeholders, globs, commands and other tokens", () => {
    expect(repositoryPath("openspec/changes/<name>/")).toBeUndefined();
    expect(repositoryPath("tooling/src/spikes/**")).toBeUndefined();
    expect(repositoryPath("apps/api/openapi/{v1}.json")).toBeUndefined();
    expect(repositoryPath("docs/… and more")).toBeUndefined();
    expect(repositoryPath("bun run check")).toBeUndefined();
    expect(repositoryPath("src/app.ts")).toBeUndefined();
  });
});

describe("bunRunCommands", () => {
  test("reads the script and the --cwd folder", () => {
    expect(bunRunCommands("Run `bun run check`, then `bun run --cwd apps/web test:perf`.")).toEqual(
      [
        { script: "check", cwd: undefined },
        { script: "test:perf", cwd: "apps/web" },
      ],
    );
  });
});

describe("specErrorCodes", () => {
  test("reads the codes each bullet names outside parentheses and before a colon, and stops after the list", () => {
    const spec = [
      "Statuses: `failed`, `conflict`.",
      "",
      "Error `code`s:",
      "",
      "- `validation_failed`, `required_missing`",
      "- `unauthenticated` (401: no valid session or `token`), `permission_denied`",
      "- `internal_error`: an unexpected fault, unlike `not_a_code`",
      "",
      "- `after_the_list`",
    ].join("\n");
    expect(specErrorCodes(spec)).toEqual([
      "validation_failed",
      "required_missing",
      "unauthenticated",
      "permission_denied",
      "internal_error",
    ]);
    expect(specErrorCodes("No list here.")).toBeUndefined();
  });

  test("errorCodeDrift names a code on either side only", () => {
    expect(
      errorCodeDrift(["a", "b"], ["a", "c"]).map(({ detail }) => detail.split(" ")[0]),
    ).toEqual(["c", "b"]);
  });
});

describe("checkSkillLinks", () => {
  test("passes when AGENTS.md and all canonical skills are linked, and flags drift", () => {
    const dir = mkdtempSync(path.join(tmpdir(), "tonaris-skill-links-"));
    try {
      writeFileSync(path.join(dir, "AGENTS.md"), "# Agents\n");
      symlinkSync("AGENTS.md", path.join(dir, "CLAUDE.md"));
      mkdirSync(path.join(dir, ".agents/skills/demo"), { recursive: true });
      writeFileSync(path.join(dir, ".agents/skills/demo/SKILL.md"), "---\nname: demo\n---\n");
      writeFileSync(path.join(dir, ".agents/skills/THIRD_PARTY_NOTICES.md"), "# Notices\n");
      for (const linked of [".claude/skills", ".grok/skills"]) {
        mkdirSync(path.join(dir, linked), { recursive: true });
        symlinkSync("../../.agents/skills/demo", path.join(dir, linked, "demo"));
        symlinkSync(
          "../../.agents/skills/THIRD_PARTY_NOTICES.md",
          path.join(dir, linked, "THIRD_PARTY_NOTICES.md"),
        );
      }
      expect(checkSkillLinks(dir)).toEqual([]);

      // Unshared skill only in .claude/skills and a missing link in .grok/skills.
      mkdirSync(path.join(dir, ".claude/skills/only-claude"), { recursive: true });
      rmSync(path.join(dir, ".grok/skills/demo"));
      expect(checkSkillLinks(dir).map((finding) => finding.where)).toEqual([
        ".claude/skills/only-claude",
        ".grok/skills/demo",
      ]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

describe("directOriginalYear", () => {
  test("flags direct .originalYear in web views and export-viewer when recording years are ignored", () => {
    expect(
      directOriginalYear("apps/web/src/features/trash/demo.tsx", "return album.originalYear;\n"),
    ).toHaveLength(1);
    expect(
      directOriginalYear("packages/domain/src/export-viewer.ts", "return album.originalYear;\n"),
    ).toHaveLength(1);
  });

  test("allows chronology(), recordingYearStart, and allowlisted form modules", () => {
    expect(
      directOriginalYear(
        "apps/web/src/features/trash/demo.tsx",
        "return chronology(album).label ?? album.originalYear;\n",
      ),
    ).toEqual([]);
    expect(
      directOriginalYear(
        "apps/web/src/features/collection/album-form.ts",
        "return album.originalYear;\n",
      ),
    ).toEqual([]);
    expect(
      directOriginalYear("packages/domain/src/albums.ts", "return album.originalYear;\n"),
    ).toEqual([]);
  });
});

describe("repository", () => {
  test("has no IDs, paths, scripts, OpenSpec changes, skill links or error codes that point nowhere", async () => {
    expect(await checkReferences(rootDir)).toEqual([]);
  });
});
