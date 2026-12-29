//! Run inside the disposable two-session browser handoff. No test-only database inserts.
use super::{page, tests::commit};
use crate::startup::Library;
use anyhow::{Context as _, Result, ensure};
use gpui_kit::{prelude::*, px, test::TestWindowExt as _};
use serde_json::{Value, json};
use tonaris_sync::{
    Session,
    core::{
        ids::Ids,
        tables::{MAX_ALBUM_TEXT_LENGTH, MAX_NAME_LENGTH},
        wire::Mutation,
    },
};

fn full(text: &str, n: usize) -> String {
    text.chars().cycle().take(n - 1).chain(['.']).collect()
}
fn create(name: &str, args: Value) -> Result<Mutation> {
    page::edit(name, args, Value::Null).context("invalid test command")
}
pub(super) async fn exercise(session: &Session, reader: &Session, data: &Library) -> Result<()> {
    let mut ids = Ids::default();
    let mut next = || {
        ids.generate()
            .map(|id| id.to_string())
            .map_err(anyhow::Error::msg)
    };
    let lists = [next()?, next()?, next()?];
    let long = full(
        "深夜 · Βράδυ · مساء · Вечер · vinyl only (ask about the Japanese pressings) · ",
        MAX_NAME_LENGTH,
    );
    let mut edits = vec![];
    for (id, name) in lists.iter().zip(["Empty shelf", "A", &long]) {
        edits.push(create(
            "container.create",
            json!({"id":id,"kind":"list","name":name,"parentId":null}),
        )?);
    }
    let title = full(
        "Symphony No. 9 in D minor, Op. 125 “Choral” · IV. Presto, Allegro assai · ",
        MAX_ALBUM_TEXT_LENGTH,
    );
    let artist = full(
        "Berliner Philharmoniker, Herbert von Karajan, Wiener Singverein, Gundula Janowitz, Hilde Rössel-Majdan, ",
        MAX_ALBUM_TEXT_LENGTH,
    );
    for (i, (name, credit)) in [
        ("I", "!!!"),
        (title.as_str(), "Ólafur Arnalds & Nils Frahm"),
        (
            "Pneumonoultramicroscopicsilicovolcanoconiosis",
            artist.as_str(),
        ),
        ("坂本龍一", "Łona"),
        ("Ágætis byrjun", "Sigur Rós"),
        ("Мумий Тролль", "Βαγγέλης"),
        ("ثلاثية", "فيروز"),
        ("...And Justice for All", "Røyksopp"),
        (
            "Sgt. Pepper’s Lonely Hearts Club Band (Remastered 2009) [Super Deluxe Edition]",
            "The Beatles",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let list = if i == 0 { &lists[1] } else { &lists[2] };
        edits.push(create(
            "album.create",
            json!({
                "id":next()?, "listId":list,"title":name,"artistCredit":credit,
                "originalYear":1877+i,
                "recordingYearStart":null,"recordingYearEnd":null,"releaseType":null,"isLive":null
            }),
        )?);
    }
    commit(session, reader, edits).await?;
    let mut data = data.clone();
    for (layout, gatefold) in [("grid", false), ("rows", false), ("rows", true)] {
        let old = reader
            .snapshot()
            .record::<Value>("view", &lists[2])?
            .unwrap_or_else(|| json!({}));
        let change=page::patch(Some(&lists[2]),&old,json!({
            "layout":layout,"gatefold":gatefold,"sortMode":"year","sortDir":"asc","grouped":false
        })).context("view")?;
        commit(session, reader, vec![change]).await?;
        data.copy = reader.snapshot();
        for (width, height) in [(960., 680.), (1280., 800.), (1728., 1080.)] {
            check(&data, &lists, width, height, gatefold)?;
        }
    }
    Ok(())
}
fn check(
    data: &Library,
    lists: &[String; 3],
    width: f32,
    height: f32,
    gatefold: bool,
) -> Result<()> {
    super::tests::with_window(data.clone(), width, height, |cx, window, shell| {
        for (list, count) in lists.iter().zip([0, 1, 8]) {
            cx.update_window(window, |_, w, cx| {
                shell.update(cx, |v, cx| v.go(list, w, cx));
            })?;
            cx.run_until_parked();
            cx.update_window(window, |_, w, cx| -> Result<()> {
                w.render_frame(cx);
                if !gatefold && width >= 1280. {
                    ensure!(
                        w.find_all("Share list").len() == 1,
                        "Share missing from list"
                    );
                    ensure!(w.find_all("Share").is_empty(), "Share duplicated");
                    w.press("e", cx);
                    w.render_frame(cx);
                    ensure!(w.find_all("list-name").len() == 1, "Missing inline fields");
                    ensure!(w.find_all("Auto").is_empty(), "Header without artwork");
                    ensure!(
                        w.find_all("missing-details").len() == usize::from(count > 0),
                        "Incorrect missing details"
                    );
                    ensure!(
                        w.find_all("Decades").len() == usize::from(count > 0),
                        "Incorrect statistics"
                    );
                    if count > 0 {
                        w.click("Link", cx);
                        w.render_frame(cx);
                        ensure!(shell.read(cx).inspector.review, "Review missing links");
                    }
                    w.press("e", cx);
                    w.render_frame(cx);
                    ensure!(
                        shell.read(cx).nav.current.selection.is_none(),
                        "Review left an album open"
                    );
                    ensure!(w.find_all("list-name").is_empty());
                }
                let view = shell.read(cx);
                let page = view.page.as_ref().context("missing page")?;
                ensure!(
                    page.route == *list && page.order.len() == count,
                    "wrong list count {count}"
                );
                ensure!(view.catalog.items[list].count == (count > 0).then_some(count));
                if count != 8 {
                    return Ok(());
                }
                ensure!(page.gatefold == gatefold);
                let name = &view.catalog.items[list].name;
                ensure!(name.starts_with("深夜") && name.contains("مساء"));
                let page = page.clone();
                for (i, key) in page.order.iter().enumerate() {
                    shell.update(cx, |v, cx| v.choose(i, cx));
                    w.render_frame(cx);
                    let id = if gatefold {
                        "active-sleeve".to_owned()
                    } else {
                        format!("sleeve-{key}")
                    };
                    let elements = w.find_all(id);
                    let tile = elements.first().context("album offscreen")?;
                    ensure!(tile.bounds().right() <= px(width) && tile.bounds().left() >= px(0.));
                    let album = &page.albums[key];
                    ensure!(
                        tile.label().is_some_and(
                            |s| s.contains(&album.title) && s.contains(&album.artist_credit)
                        ),
                        "missing accessible title or artist at {i}"
                    );
                }
                let first = page.order.first().context("missing first")?.clone();
                shell.update(cx, |v, cx| v.choose(0, cx));
                shell.update(cx, |v, cx| v.activate(&first, w, cx));
                w.render_frame(cx);
                ensure!(shell.read(cx).nav.current.selection.as_ref() == Some(&first));
                w.press("escape", cx);
                Ok(())
            })??;
        }
        Ok(())
    })
}
