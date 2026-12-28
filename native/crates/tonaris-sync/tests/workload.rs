use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{
    env,
    fs::File,
    io::Write,
    time::{Duration, Instant},
};
use tonaris_core::{ids::Ids, wire::Album};
use tonaris_sync::{Paths, Store};

fn p95(mut samples: Vec<Duration>) -> Duration {
    samples.sort_unstable();
    samples[(samples.len() * 95).div_ceil(100) - 1]
}

#[test]
#[ignore = "run bun run bench:desktop to seed the isolated 50k test schema"]
fn workload() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let paths = Paths::at(
        dir.path(),
        &dir.path().join("cache"),
        "https://benchmark.test",
        "person",
    )?;
    let mut store = Store::open(paths.clone(), None)?;
    store.bootstrap(File::open(env::var("TONARIS_BENCHMARK")?)?)?;
    let snapshot = store.snapshot();
    let all = snapshot.all("album")?;
    ensure!(all.len() == 50_000, "expected 50,000 albums");
    let id = all[0]["id"].as_str().context("missing id")?.to_owned();
    drop((snapshot, all, store));
    let mut opens = Vec::new();
    for _ in 0..30 {
        let timer = Instant::now();
        let store = Store::open(paths.clone(), None)?;
        let snapshot = store.snapshot();
        ensure!(
            snapshot.record::<Album>("album", &id)?.is_some(),
            "album absent"
        );
        ensure!(!snapshot.group("container", "")?.is_empty(), "no root");
        opens.push(timer.elapsed());
    }
    let mut store = Store::open(paths, None)?;
    let start = Instant::now();
    store.snapshot().prepare_search()?;
    let preparation = start.elapsed();
    let mut edits = Vec::new();
    let mut searches = Vec::new();
    let mut ids = Ids::default();
    for n in 0..30 {
        let next = ids.generate().map_err(anyhow::Error::msg)?.to_string();
        let album = store
            .snapshot()
            .record::<Album>("album", &id)?
            .context("missing album")?;
        let title = format!("Revision {n}");
        let mutation = serde_json::from_value(
            json!({"name":"album.update","mutationId":next,"args":{"id":id,"title":title},"base":{"title":album.title}}),
        )?;
        let timer = Instant::now();
        store.enqueue(&[mutation])?;
        ensure!(
            store
                .snapshot()
                .record::<Album>("album", &id)?
                .is_some_and(|a| a.title == title),
            "missing feedback"
        );
        edits.push(timer.elapsed());
        let seq = store.snapshot().seq.context("seq")? + 1;
        store.answered(&[serde_json::from_value(
            json!({"mutationId":next,"outcome":{"status":"confirmed","seq":seq,"result":{}}}),
        )?])?;
        let row = store.snapshot().record::<Album>("album", &id)?;
        store.apply(&[serde_json::from_value(
            json!({"mutationId":next,"seq":seq,"entity":"album","op":"update","id":id,"data":row}),
        )?])?;
        for q in ["s", "se", "sea", "live", "night", "record", "revision"] {
            let timer = Instant::now();
            let result = store.snapshot().search("album", q, 8)?;
            searches.push(timer.elapsed());
            if q == "revision" {
                ensure!(result.1.contains(&id), "stale search");
            }
        }
    }
    let (open, edit, search) = (p95(opens), p95(edits), p95(searches));
    writeln!(
        std::io::stdout(),
        "50,000 albums. Warm p95 {open:?}, edit p95 {edit:?}, search p95 {search:?}, initial indexing {preparation:?}"
    )?;
    ensure!(
        open <= Duration::from_millis(50)
            && edit <= Duration::from_millis(10)
            && search <= Duration::from_millis(10),
        "desktop latency budget"
    );
    Ok(())
}
