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
| Reopen SQLite and read an album and the root | 30 | 26.13 ms | |
| Queue a title edit and read the optimistic title | 30 | 0.53 ms | |
| Find albums in the local index after edits | 210 | 2.30 ms | |
| Rank owned results across kinds | 100 | 3.32 ms | 3.47 ms |
| Search keystroke through rendered result | 60 | 8.07 ms | 8.53 ms |
| Switch between two large lists and finish pending work | 30 | 3.54 ms | 75.40 ms |
| Change sort, grouping and layout and finish pending work | 30 | 91.09 ms | 345.70 ms |
| Draw a frame during a switch, layout change or scroll | 300 | 1.97 ms | 2.57 ms |
| Select another album in Gatefold | 80 | 0.73 ms | 0.75 ms |
| Pan or zoom the Map with lists visible | 120 | 3.32 ms | 3.63 ms |

Single measurements put cold import from local snapshot bytes into a new SQLite store at 1.275 s, initial search indexing at 131 ms and reopening the store through the first populated list at 482 ms. The last measurement includes choosing the benchmark list, constructing the catalog and waiting for background work. They are separate measurements.

[The store test](../native/crates/tonaris-sync/tests/workload.rs) checks that the edited title is visible and searchable. It fails above 50 ms for warm reads or 10 ms for edits and search at p95. [The GUI test](../native/crates/tonaris-desktop/src/workspace/benchmark.rs) uses a 1280 × 800 window and alternates the largest lists, each with 500 albums. It exercises Grid, Rows and Gatefold. The individual frame check fails above 16 ms. A switch or a change of layout also waits for decoding and other tasks. The longest of those changes took 346 ms across multiple frames. These tests can't establish display refresh rate or GPU latency.

## Installed builds

The Apple Silicon DMG passed signature verification after copying to a temporary directory. On three consecutive launches of that copy with `--demo --smoke`, the backend took 6.0, 1.4 and 1.4 ms. The first GPUI draw took 386, 136 and 134 ms. The first populated collection took 473, 188 and 195 ms. The visible demo misses the 100 ms goal in #725. Creating the native window alone took at least 131 ms. A separate launch after signing in on the disposable API reopened the account in 172 ms.

Both glibc 2.39 builds ran on Debian trixie with Mesa software Vulkan. ARM64 ran natively in the Linux VM. x86_64 ran under emulation. Each Debian package installed with `dpkg`. Both payloads started on X11 under Xvfb and Wayland under Weston with a virtual seat. AppImages used `--appimage-extract-and-run`. These runs exclude FUSE mounting and physical driver performance.

On the Mac, the installed app opened the browser handoff in the test Chromium session, loaded the collection, restored it after restart and signed out. The test confirmed the login item was gone afterward. Both Linux packages on each architecture loaded the signed-in test collection on X11 through isolated Secret Service sessions. All accounts and services used test data.

## Stress cases

`bun run test:desktop-auth` creates lists through the API and waits for a second session to see them. [The window test](../native/crates/tonaris-desktop/src/workspace/stress.rs) visits an empty list, a one-album list and a list with eight albums at 960 × 680, 1280 × 800 and 1728 × 1080. The last list runs in Grid, Rows and Gatefold. It has a 200-character name, 1,000-character titles or credits, missing artwork and text in Latin, Arabic, Cyrillic, Greek and Japanese scripts. The test checks counts, first album bounds, the untruncated accessible title and opening the inspector.

The offline Activity tests replay a conflict and a rejected edit at the same three sizes. A later change invalidates the first preview. The user must review the new value before applying the edit. The live test restarts the store, reconnects, keeps an independent description change and resolves a title conflict in the second session. See the [accessibility walkthrough](accessibility-walkthrough.md#native-desktop).
