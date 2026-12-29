// The isolated GPUI package has its own lockfile and target directory (TS-05).
import { $ } from "bun";

const native = new URL("../../native/", import.meta.url);
const desktop = new URL("crates/tonaris-desktop/", native);

async function check(directory: URL) {
  const cargo = $.cwd(Bun.fileURLToPath(directory));
  await cargo`cargo fmt --all --check`;
  await cargo`cargo clippy --locked --all-targets -- -D warnings`;
  // Build the AccessKit tree in headless windows too. Duplicate nodes panic in debug.
  await cargo`GPUI_A11Y_ACTIVE=1 cargo test --locked`;
}

await $`bun apps/web/scripts/native-tables.ts --check`;
await $`bun apps/web/scripts/desktop-welcome.tsx --check`;
await $`bun apps/web/scripts/desktop-icons.tsx --check`;
await check(native);
await check(desktop);
const build = $.cwd(Bun.fileURLToPath(desktop));
if (!Bun.argv.includes("--debug-only")) await build`cargo build --release --locked`;
await build`mise exec cargo-deny@0.22.3 -- cargo deny check`;
