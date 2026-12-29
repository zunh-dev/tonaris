use super::{Workspace, content::units};
use crate::{
    navigation::{Catalog, Inbox},
    startup::Library,
};
use anyhow::{Context as _, Result, ensure};
use gpui_kit::{TestAppContext, point, prelude::*, px, size, test::TestWindowExt as _};
use serde_json::json;
use std::{
    fs::File,
    io::Write,
    time::{Duration, Instant},
};
use tonaris_sync::{Paths, Store};

fn report(label: &str, mut samples: Vec<Duration>, frames: bool) -> Result<()> {
    samples.sort_unstable();
    let p95 = samples[(samples.len() * 95).div_ceil(100) - 1];
    writeln!(
        std::io::stdout(),
        "{label} p95 {p95:?} max {:?}",
        samples.last()
    )?;
    ensure!(
        !frames || samples.iter().all(|d| *d < Duration::from_millis(16)),
        "{label} exceeds 16ms"
    );
    Ok(())
}

fn bootstrap() -> Result<Vec<u8>> {
    let mut snapshot: serde_json::Value =
        serde_json::from_reader(File::open(std::env::var("TONARIS_BENCHMARK")?)?)?;
    let demo: serde_json::Value = serde_json::from_str(include_str!("../../assets/owned.json"))?;
    let covers: Vec<_> = demo["albums"]
        .as_array()
        .context("fixture")?
        .iter()
        .filter_map(|row| row["artworkUrl"].as_str())
        .collect();
    for (i, row) in snapshot["albums"]
        .as_array_mut()
        .context("albums")?
        .iter_mut()
        .enumerate()
    {
        row["artworkUrl"] = covers[i % covers.len()].into();
    }
    Ok(serde_json::to_vec(&snapshot)?)
}

fn sample(store: &Store) -> Result<(Library, Vec<crate::navigation::Item>)> {
    let copy = store.snapshot();
    ensure!(copy.album_count()? == 50_000);
    let catalog = Catalog::read(&copy, &Inbox::default(), None, false)?;
    let mut lists = catalog
        .items
        .values()
        .filter(|item| item.albums() && item.id != "unsorted")
        .collect::<Vec<_>>();
    lists.sort_by_key(|i| std::cmp::Reverse(i.count));
    let first = lists[0];
    ensure!(
        first.count == Some(500),
        "expected 500 albums, got {:?}",
        first.count
    );
    let mut device = copy.device.clone();
    device.last_view = Some(first.id.clone());
    store.remember(&device)?;
    let data = Library {
        share: None,
        refused: None,
        copy: store.snapshot(),
        demo: None,
        inbox: None,
        artwork: None,
        name: "Benchmark".into(),
        creator: false,
        offline: false,
    };
    Ok((data, lists.into_iter().take(2).cloned().collect()))
}
#[test]
#[ignore = "bun run bench:desktop seeds an isolated 50k test database"]
fn collection_frames() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let paths = Paths::at(
        temp.path(),
        &temp.path().join("cache"),
        "https://benchmark.test",
        "person",
    )?;
    let bytes = bootstrap()?;
    let cold = Instant::now();
    let mut store = Store::open(paths.clone(), None)?;
    store.bootstrap(bytes.as_slice())?;
    writeln!(
        std::io::stdout(),
        "Cold snapshot to SQLite {:?}",
        cold.elapsed()
    )?;
    drop(store);
    drop(bytes);
    let warm = Instant::now();
    let mut store = Store::open(paths, None)?;
    let (data, lists) = sample(&store)?;
    let dispatcher = gpui_kit::TestDispatcher::new(0);
    let scheduler = dispatcher.scheduler().clone();
    let mut cx = TestAppContext::build(dispatcher, None);
    cx.update(crate::init)?;
    let (tx, _) = tokio::sync::mpsc::unbounded_channel();
    let mut entity = None;
    let window = cx.open_window(size(px(1280.), px(800.)), |w, cx| {
        let shell = cx.new(|cx| Workspace::new(data.clone(), tx, w, cx));
        entity = Some(shell.clone());
        gpui_kit::base::Root::new(shell, w, cx)
    });
    let shell = entity.context("shell")?;
    cx.run_until_parked();
    ensure!(cx.update(|a| shell.read(a).page.is_some()), "first page");
    writeln!(
        std::io::stdout(),
        "Reopen to first list through idle {:?}",
        warm.elapsed()
    )?;
    measure(&mut cx, window.into(), &shell, data, &lists, &mut store)?;
    cx.run_until_parked();
    cx.update(|app| {
        app.background_executor().forbid_parking();
        app.quit();
    });
    cx.run_until_parked();
    drop(cx);
    scheduler.end_test();
    Ok(())
}
fn measure(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    shell: &gpui_kit::Entity<Workspace>,
    mut data: Library,
    lists: &[crate::navigation::Item],
    store: &mut Store,
) -> Result<()> {
    search_times(&data)?;
    super::palette::palette_frames(cx, window, shell)?;
    map_frames(cx, window, shell)?;
    let mut switches = vec![];
    let mut frames = vec![];
    let mut sorts = vec![];
    let mut gatefold = vec![];
    for round in 0..30 {
        let item = &lists[round % 2];
        let start = Instant::now();
        cx.update_window(window, |_, w, cx| {
            let start = Instant::now();
            shell.update(cx, |v, cx| v.go(&item.id, w, cx));
            w.render_frame(cx);
            frames.push(start.elapsed());
        })?;
        cx.run_until_parked();
        let page = cx
            .update(|cx| shell.read(cx).page.clone())
            .context("view")?;
        switches.push(start.elapsed());
        let choices = json!({
           "sortMode":if round%4<2{"name"}else{"year"},
           "sortDir":if round%4<2{"desc"}else{"asc"},
           "grouped":round%2==0,
           "layout":if round%3==0{"grid"}else{"rows"},
           "gatefold":round%3==2
        });
        let edit = page.update(choices).context("sort edit")?;
        store.enqueue(&[edit])?;
        data.copy = store.snapshot();
        let now = Instant::now();
        cx.update_window(window, |_, w, cx| {
            let start = Instant::now();
            shell.update(cx, |v, cx| v.receive(data.clone(), cx));
            w.render_frame(cx);
            frames.push(start.elapsed());
        })?;
        cx.run_until_parked();
        let page = cx
            .update(|cx| shell.read(cx).page.clone())
            .context("updated view")?;
        ensure!(page.route == item.id && page.gatefold == (round % 3 == 2));
        sorts.push(now.elapsed());
        for step in 0..8 {
            cx.update_window(window, |_, w, cx| {
                let start = Instant::now();
                shell.update(cx, |v, cx| {
                    if page.gatefold {
                        v.choose((round * 8 + step) % page.order.len(), cx);
                    } else {
                        v.scroll.set_offset(point(px(0.), px(-units(step * 1900))));
                    }
                    cx.notify();
                });
                w.render_frame(cx);
                let elapsed = start.elapsed();
                frames.push(elapsed);
                if page.gatefold {
                    gatefold.push(elapsed);
                }
            })?;
            cx.run_until_parked();
        }
    }
    report("Gatefold selection frame", gatefold, true)?;
    // The test dispatcher drains all outstanding tasks including decoding.
    // These are completion times across many frames, not individual frames.
    report("List switch through idle", switches, false)?;
    report("Sort/group/layout through idle", sorts, false)?;
    report("GPUI frame", frames, true)
}

fn search_times(data: &Library) -> Result<()> {
    data.copy.prepare_search()?;
    let expanded = std::collections::HashSet::new();
    let mut samples = vec![];
    for _ in 0..10 {
        for q in ["a", "ar", "art", "artist", "o", "e", "s", "00", "20", "zzz"] {
            let start = Instant::now();
            let hits = crate::browse::Results::owned(&data.copy, q, &expanded)?;
            std::hint::black_box(hits);
            samples.push(start.elapsed());
        }
    }
    report("Owned palette", samples, false)
}
fn map_frames(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    shell: &gpui_kit::Entity<Workspace>,
) -> Result<()> {
    cx.update_window(window, |_, w, cx| {
        cx.set_reduce_motion(true);
        shell.update(cx, |v, cx| {
            v.device.show_lists = Some(true);
            v.go("map", w, cx);
        });
    })?;
    cx.run_until_parked();
    ensure!(cx.update(|a| shell.read(a).catalog.owned.len()) == 10_000);
    let mut frames = vec![];
    for step in 0..120 {
        cx.update_window(window, |_, w, cx| {
            let start = Instant::now();
            shell.update(cx, |v, cx| {
                let camera = &mut v.nav.current.camera;
                if step % 2 == 0 {
                    camera.scale(if step < 60 { 1.08 } else { 1. / 1.08 }, 0.3, 0.2);
                } else {
                    camera.pan(if step < 60 { 0.02 } else { -0.02 }, 0.);
                }
                cx.notify();
            });
            w.render_frame(cx);
            frames.push(start.elapsed());
        })?;
        cx.run_until_parked();
    }
    report("Map frame (pan and zoom)", frames, false)
}
