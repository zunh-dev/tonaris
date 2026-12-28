use super::{Workspace, content::units, page::Page};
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
    sync::Arc,
    time::{Duration, Instant},
};
use tonaris_sync::{Paths, Store};

fn report(label: &str, mut samples: Vec<Duration>) -> Result<()> {
    samples.sort_unstable();
    let p95 = samples[(samples.len() * 95).div_ceil(100) - 1];
    writeln!(
        std::io::stdout(),
        "{label} p95 {p95:?} max {:?}",
        samples.last()
    )?;
    ensure!(p95 < Duration::from_millis(16), "{label} exceeds 16ms");
    Ok(())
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
    let mut store = Store::open(paths, None)?;
    store.bootstrap(File::open(std::env::var("TONARIS_BENCHMARK")?)?)?;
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
    let mut data = Library {
        copy: store.snapshot(),
        demo: None,
        inbox: None,
        artwork: None,
        name: "Benchmark".into(),
        creator: false,
        offline: false,
    };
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
    let mut switches = vec![];
    let mut frames = vec![];
    let mut sorts = vec![];
    for round in 0..30 {
        let item = lists[round % 2];
        let start = Instant::now();
        let page = Page::read(&data, item)?;
        switches.push(start.elapsed());
        let edit=page.update(json!({"sortMode":if round%4<2{"name"}else{"year"},"sortDir":if round%4<2{"desc"}else{"asc"},"grouped":round%2==0,"layout":if round%3==0{"grid"}else{"rows"},"gatefold":round%3==2})).context("sort edit")?;
        store.enqueue(&[edit])?;
        data.copy = store.snapshot();
        let now = Instant::now();
        let page = Arc::new(Page::read(&data, item)?);
        sorts.push(now.elapsed());
        cx.update_window(window.into(), |_, w, cx| {
            for step in 0..8 {
                let start = Instant::now();
                shell.update(cx, |v, cx| {
                    v.nav.current.id.clone_from(&item.id);
                    v.page = Some(page.clone());
                    if page.gatefold {
                        v.choose((round * 8 + step) % page.order.len(), cx);
                    } else {
                        v.scroll.set_offset(point(px(0.), px(-units(step * 1900))));
                    }
                    cx.notify();
                });
                w.render_frame(cx);
                frames.push(start.elapsed());
            }
        })?;
    }
    drop(shell);
    cx.run_until_parked();
    cx.update(|app| {
        app.background_executor().forbid_parking();
        app.quit();
    });
    cx.run_until_parked();
    drop(cx);
    scheduler.end_test();
    report("GPUI frame", frames)?;
    report("List switch (worker)", switches)?;
    report("Sort/group/layout (worker)", sorts)
}
