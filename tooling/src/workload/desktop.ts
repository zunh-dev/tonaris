// Benchmark in an isolated test schema so the developer's collection and seed stay intact.
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { $ } from "bun";

import { bootstrapSnapshot } from "@tonaris/db";
import { createTestDatabase } from "@tonaris/db/testing";

import { generateWorkload, scaledWorkload } from "./generate";
import { seedWorkload } from "./seed";

const dir = await mkdtemp(join(tmpdir(), "tonaris-benchmark-"));
try {
  const file = join(dir, "workload.json");
  const database = await createTestDatabase();
  try {
    const workload = generateWorkload(scaledWorkload(50_000, 10_000));
    await seedWorkload(database.db, workload);
    await Bun.write(file, JSON.stringify(await bootstrapSnapshot(database.db, workload.owner.id)));
  } finally {
    await database.drop();
  }
  await $.cwd(
    "native",
  )`TONARIS_BENCHMARK=${file} cargo test --release --locked -p tonaris-sync --test workload -- --ignored --nocapture`;
  await $.cwd(
    "native/crates/tonaris-desktop",
  )`TONARIS_BENCHMARK=${file} cargo test --release --locked collection_frames -- --ignored --nocapture`;
} finally {
  await rm(dir, { recursive: true, force: true });
}
