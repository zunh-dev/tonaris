# Desktop performance verification

On 29 December 2026, the release builds opened a collection of 50,000 albums in 10,000 folders and lists on an Apple M4 Max running macOS 27.3. The timings below cover the local store and GPUI on the CPU. They exclude sign-in and network transfer. The approved Q-01 targets use [5,000 albums](tech-spec.md#14-quality-targets-and-verification). FR-15.1 permits slower responses at the collection limit.

## Reproduce the run

Start the local test database and run the following from the repository root with Rust 1.100.0.

```sh
WORKLOAD_ALBUMS=50000 WORKLOAD_CONTAINERS=10000 bun run bench:desktop
```

[The benchmark](../tooling/src/workload/desktop.ts) calls the same generator and seeder as `bun run seed:workload` with these counts fixed in code. It uses a fresh PostgreSQL schema, exports the owner's actual bootstrap response and drops the schema. Each Rust test opens a new temporary SQLite directory. The GUI test substitutes demo covers so it exercises decoding without sending requests to an artwork provider.

## Measured times

| Operation | Samples | p95 | Slowest |
| --- | ---: | ---: | ---: |
| Reopen SQLite and read an album and the root | 30 | 31.15 ms | |
| Queue a title edit and read the optimistic title | 30 | 8.42 ms | |
| Find albums in the local index after edits | 210 | 3.58 ms | |
| Rank owned results across kinds | 100 | 3.53 ms | 3.94 ms |
| Search keystroke through rendered result | 60 | 9.34 ms | 9.94 ms |
| Switch between two large lists and finish pending work | 30 | 3.65 ms | 61.33 ms |
| Change sort, grouping and layout and finish pending work | 30 | 97.26 ms | 346.99 ms |
| Draw a frame during a switch, layout change or scroll | 300 | 2.26 ms | 2.75 ms |
| Select another album in Gatefold | 80 | 0.82 ms | 0.93 ms |
| Pan or zoom the Map with lists visible | 120 | 3.55 ms | 3.85 ms |

A cold start from local snapshot bytes through the first rendered list took 1.718 s, including 1.293 s to import into SQLite. A warm start through the same step took 498 ms. Both measurements include choosing the benchmark list, constructing the catalog and waiting for background work. The separate search index took 136 ms to build. These are single samples. The test browser was also running during this run.

[The store test](../native/crates/tonaris-sync/tests/workload.rs) checks that the edited title is visible and searchable. It fails above 50 ms for warm reads or 10 ms for edits and search at p95. [The GUI test](../native/crates/tonaris-desktop/src/workspace/benchmark.rs) uses a 1280 × 800 window and alternates the largest lists, each with 500 albums. It exercises Grid, Rows and Gatefold. The individual frame check fails above 16 ms. A switch or a change of layout also waits for decoding and other tasks. The longest of those changes took 347 ms across multiple frames. These tests can't establish display refresh rate or GPU latency.

## Installed builds

The Apple Silicon DMG passed signature verification after copying to a temporary directory. On three consecutive launches of that copy with `--demo --smoke`, the backend took 3.1, 1.4 and 1.5 ms. The first GPUI draw took 223, 140 and 132 ms. The first populated collection took 292, 213 and 186 ms. The visible demo misses the 100 ms goal in #725. Creating the native window alone took at least 128 ms. A separate launch after signing in on the disposable API reopened the account in 167 ms.

Both glibc 2.39 builds ran on Debian trixie with Mesa software Vulkan. ARM64 ran natively in the Linux VM. x86_64 ran under emulation. Each Debian package installed with `dpkg`. Both payloads started on X11 under Xvfb and Wayland under Weston with a virtual seat. AppImages used `--appimage-extract-and-run`. These runs exclude FUSE mounting and physical driver performance.

On the Mac, the installed app opened the browser handoff in the test Chromium session, loaded the collection, restored it after restart and signed out. The test confirmed the login item was gone afterward. Both Linux packages on each architecture loaded the signed-in test collection on X11 through isolated Secret Service sessions. All accounts and services used test data.

## Stress cases

`bun run test:desktop-auth` creates lists through the API and waits for a second session to see them. [The window test](../native/crates/tonaris-desktop/src/workspace/stress.rs) visits an empty list, a one-album list and a list with eight albums at 960 × 680, 1280 × 800 and 1728 × 1080. The last list runs in Grid, Rows and Gatefold. It has a 200-character name, 1,000-character titles or credits, missing artwork and text in Latin, Arabic, Cyrillic, Greek and Japanese scripts. The test checks counts and opens the inspector. It selects all eight albums in each layout and checks their horizontal bounds and complete accessible titles and credits.

The offline Activity tests replay a conflict and a rejected edit at the same three sizes. A later change invalidates the first preview. The user must review the new value before applying the edit. The live test restarts the store, reconnects, keeps an independent description change and resolves a title conflict in the second session. See the [accessibility walkthrough](accessibility-walkthrough.md#native-desktop).
