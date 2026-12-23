# Tonaris

Tonaris is a personal album-collection web app (creator-hosted, invite-only, English UI, dark theme). Read `README.md` for the workspace layout, local services and scripts.

## Sources of truth

- Product behavior, scope, permissions and quality targets: `docs/product-requirements.md` (`FR-`, `X-`, `Q-`, `AC-`).
- Design system, screens and copy: `docs/design-spec.md` (`DS-`).
- Architecture, contracts, data, MCP and operations: `docs/tech-spec.md` (`TS-`).
- Capability specs and change workflow: `openspec/specs/` and `openspec/config.yaml`.
- Reviewer rule list: `.agents/skills/review-pr/repo-rules.md`.

When product behavior changes, update `docs/product-requirements.md` first (with a change-log entry), then the design and tech specs.

## Core rules

- **Bun is the only runtime (TS-05).** Never invoke Node or add a Node dependency. Start third-party CLIs as `bun --bun <tool>` or `bunx --bun <tool>`.
- **Layering and parity (TS-02, TS-03, X-02).** Every business rule lives in `packages/domain`. HTTP routes, MCP tools, jobs and `apps/web` adapt it and never duplicate rules. `apps/web` reads and writes only through `apps/api` (no Start server functions for data).
- **API and data (TS-09, TS-17).** `/v1` changes are additive only; regenerate and review `apps/api/openapi/v1.json` with `bun run openapi:generate`. Schema changes ship with reviewed Drizzle migrations (`bun run db:generate`), never edited after merge.
- **UI and security (DS-10, TS-101).** Use semantic tokens only, never primitives. Keep server-rendered pages free of inline `style` attributes, un-nonced inline scripts and `eval`.
- **Plain prose.** Follow `.agents/skills/plain-writing/SKILL.md` for PR descriptions, issues, docs and specs (no em dashes, no filler).

## Before pushing

CI does not run the test suite on PRs, so run the local gate before pushing:

1. `bun run format` twice (oxfmt can take two passes).
2. `bun run check` (format, lint, typecheck, workspace, refs, specs, migrations, OpenAPI, unit and Playwright tests; needs local Postgres 18 and Mailpit).
3. `bun run build` when `apps/` or `packages/` changed.

## Skills and OpenSpec

All repository and OpenSpec skills live in `.agents/skills/` (linked from `.claude/skills/` for Claude Code and `.grok/skills/` for Grok Build).

- Feature and Design GitHub issues get one OpenSpec change with `x-issue: <n>` in `.openspec.yaml`, archived as the PR's last commit (TS-132). Bug, Chore and Spike issues get none.
- OpenSpec's generated skills invoke bare `openspec`. `mise.toml` and `.claude/settings.json` put `tooling/bin` on `PATH` so `openspec` runs on Bun (`tooling/bin/openspec`). If your shell does not have `openspec` on `PATH`, run `./tooling/bin/openspec` or `bunx --bun openspec` instead.

## GitHub Issues

Work is tracked in GitHub Issues on this repository (`zunh-dev/tonaris`), using `gh` CLI (see `README.md` and TS-130 to TS-132).

- Read an issue and its comments with `gh issue view <n> --comments`.
- Find ready open work with `gh issue list --state open --search "-is:blocked"`.
- Issue Types are `Feature`, `Design`, `Bug`, `Chore` and `Spike` (`gh issue create --type <Type>`). Labels follow `area:*`, `cap:*`, `gate:*` and `priority:*`. Milestones group delivery phases. Put agent-facing details under `<details><summary>Agent notes</summary>`.
