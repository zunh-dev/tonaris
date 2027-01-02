use super::*;
use crate::{backend::DemoBackend, navigation::Inbox};
use anyhow::Context as _;
use gpui_kit::{TestAppContext, size, test::TestWindowExt as _};

#[gpui_kit::test]
fn desktop_tree_and_input(cx: &mut TestAppContext) {
    let result = exercise_tree(cx);
    assert!(result.is_ok(), "{result:?}");
}

#[gpui_kit::test]
fn desktop_tree_after_click(cx: &mut TestAppContext) {
    let result = click_then_navigate(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn click_then_navigate(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, _events) = demo_window(cx, false)?;
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        cx.set_reduce_motion(false);
        w.render_frame(cx);
        let view = shell.read(cx);
        let list = view.nav.current.id.clone();
        let folder = view.catalog.items[&list].parent.clone().context("folder")?;
        let sibling = view.catalog.items[&folder].children[1].clone();
        let cursor = |cx: &gpui_kit::App| {
            let v = shell.read(cx);
            v.rows[v.cursor].id.clone()
        };

        // A click should be enough to start navigating. F6 is optional.
        w.click(format!("location-{folder}"), cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.id, folder);
        w.press("right", cx);
        w.render_frame(cx);
        assert_eq!(cursor(cx), list);
        assert_eq!(shell.read(cx).nav.current.id, folder);
        w.press("down", cx);
        assert_eq!(cursor(cx), sibling);
        w.press("up", cx);
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.id, list);
        assert!(shell.read(cx).sidebar.is_focused(w));
        w.press("home", cx);
        w.press("right", cx);
        assert_eq!(cursor(cx), "root");
        w.press("down", cx);
        w.press("down", cx);
        assert_eq!(cursor(cx), "trash");
        w.press("down", cx);
        assert_eq!(cursor(cx), folder);

        w.click(format!("location-{sibling}"), cx);
        w.render_frame(cx);
        w.press("up", cx);
        assert_eq!(cursor(cx), list);
        w.press("left", cx);
        assert_eq!(cursor(cx), folder);
        w.press("left", cx);
        w.render_frame(cx);
        assert!(!shell.read(cx).nav.expanded.contains(&folder));
        assert_eq!(shell.read(cx).nav.current.id, sibling);

        w.press("f6", cx);
        w.render_frame(cx);
        w.click(format!("fold-{folder}"), cx);
        w.render_frame(cx);
        w.press("down", cx);
        assert_eq!(cursor(cx), list);
        w.press("enter", cx);
        w.render_frame(cx);
        w.press("f6", cx);
        assert!(shell.read(cx).focus.is_focused(w));
        Ok(())
    })??;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        let second = shell.read(cx).page.as_ref().context("list page")?.order[1].clone();
        w.press("right", cx);
        assert_eq!(shell.read(cx).cursor_id.as_ref(), Some(&second));
        Ok(())
    })?
}

#[gpui_kit::test]
fn keyboard_shortcuts_scroll_in_a_small_window(cx: &mut TestAppContext) {
    let run = check_shortcuts_scroll(cx);
    assert!(run.is_ok(), "{run:?}");
}

fn check_shortcuts_scroll(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, _events) = demo_window_at(cx, false, 760., 560.)?;
    cx.update_window(window, |_, w, cx| {
        shell.update(cx, |v, cx| v.open(Dialog::Shortcuts, w, cx));
        w.render_frame(cx);
        w.press("end", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog_scroll.offset().y < px(0.));
        w.press("home", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).dialog_scroll.offset().y, px(0.));
    })
}

#[gpui_kit::test]
fn tree_type_ahead_and_activity_keep_the_current_album(cx: &mut TestAppContext) {
    let run = check_tree_and_activity(cx);
    assert!(run.is_ok(), "{run:?}");
}

fn check_tree_and_activity(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, _events) = demo_window(cx, false)?;
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        let view = shell.read(cx);
        let list = view.nav.current.id.clone();
        let album = view.page.as_ref().context("list")?.order[0].clone();
        let cursor = |cx: &gpui_kit::App| {
            let v = shell.read(cx);
            v.catalog.items[&v.rows[v.cursor].id].name.clone()
        };
        w.click(format!("location-{list}"), cx);
        w.render_frame(cx);
        w.press("r", cx);
        assert_eq!(cursor(cx), "Rainy Sundays");
        w.press("r", cx);
        assert_eq!(cursor(cx), "Road trips");
        w.press("home", cx);
        w.press("r", cx);
        w.press("a", cx);
        assert_eq!(cursor(cx), "Rainy Sundays");
        w.press("j", cx);
        assert_eq!(cursor(cx), "Rainy Sundays");
        w.press("home", cx);
        w.press("j", cx);
        assert_eq!(cursor(cx), "Jazz");
        assert_eq!(shell.read(cx).nav.current.id, list);
        w.press("f6", cx);
        shell.update(cx, |v, cx| v.activate(&album, w, cx));
        w.render_frame(cx);
        let offset = shell.read(cx).scroll.offset();
        w.click("location-activity", cx);
        w.render_frame(cx);
        let v = shell.read(cx);
        assert!(v.dialog == Some(Dialog::Activity));
        assert_eq!(v.nav.current.id, list);
        assert_eq!(v.nav.current.selection.as_ref(), Some(&album));
        w.press("escape", cx);
        w.render_frame(cx);
        let v = shell.read(cx);
        assert!(v.dialog.is_none());
        assert_eq!(v.scroll.offset(), offset);
        assert_eq!(v.nav.current.selection.as_ref(), Some(&album));
        Ok(())
    })?
}

#[test]
fn recording_range_and_release_fallback_are_distinct() -> anyhow::Result<()> {
    let mut album: tonaris_sync::core::wire::Album = serde_json::from_value(serde_json::json!({
        "id":"a","title":"Concert","artistCredit":"Band","isLive":true,"originalYear":2006,
        "recordingYearStart":1970,"recordingYearEnd":1971,"releaseType":"album","artworkUrl":null,"description":null
    }))?;
    assert_eq!(content::year(&album), "rec. 1970–1971");
    assert_eq!(content::recording(&album).as_deref(), Some("1970–1971"));
    album.recording_year_start = None;
    assert_eq!(content::year(&album), "rel. 2006");
    assert!(content::sort_hint(false, true).contains("unknown"));
    album.is_live = Some(false);
    assert_eq!(content::year(&album), "2006");
    Ok(())
}

#[gpui_kit::test]
fn desktop_tree_drawer_returns_focus(cx: &mut TestAppContext) {
    let result = drawer_focus(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn drawer_focus(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, _events) = demo_window_at(cx, false, 720., 680.)?;
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.press("f6", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).sidebar.is_focused(w));
        w.press("up", cx);
        w.press("enter", cx);
        w.render_frame(cx);
        assert!(!shell.read(cx).drawer);
        assert!(shell.read(cx).focus.is_focused(w));
        w.click("Toggle sidebar", cx);
        w.render_frame(cx);
        w.click("location-unsorted", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.id, "unsorted");
        assert!(!shell.read(cx).drawer);
        assert!(shell.read(cx).focus.is_focused(w));
    })
}

#[gpui_kit::test]
fn desktop_accessibility(cx: &mut TestAppContext) {
    let result = check_focus(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_focus(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, _events) = demo_window(cx, false)?;
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        let view = shell.read(cx);
        let id = &view.nav.current.id;
        let parent = view.catalog.items[id].parent.as_ref().context("folder")?;
        let current = w.find_all(format!("location-{id}"));
        let row = current.first().context("missing list")?;
        assert_eq!(row.role(), Some(gpui_kit::Role::TreeItem));
        assert_eq!(row.label(), Some("List, Late night, 8 albums"));
        assert_eq!(row.selected(), Some(true));
        let folders = w.find_all(format!("location-{parent}"));
        assert_eq!(
            folders
                .first()
                .and_then(gpui_kit::test::ElementSnapshot::expanded),
            Some(true)
        );
        w.click("Search", cx);
        w.render_frame(cx);
        for key in ["tab", "tab", "shift-tab", "shift-tab"] {
            w.press(key, cx);
            w.render_frame(cx);
            assert!(shell.read(cx).dialog_focus.contains_focused(w, cx));
        }
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog.is_none());
        assert!(!shell.read(cx).dialog_focus.contains_focused(w, cx));
        Ok(())
    })?
}

fn exercise_tree(cx: &mut TestAppContext) -> anyhow::Result<()> {
    cx.update(crate::init)?;
    let (actions, mut events) = mpsc::unbounded_channel();
    let demo = DemoBackend::open()?;
    let data = Library::demo(&demo);
    let mut entity = None;
    let window = cx.open_window(size(px(1280.), px(800.)), |w, cx| {
        let shell = cx.new(|cx| Workspace::new(data, actions, w, cx));
        entity = Some(shell.clone());
        gpui_kit::base::Root::new(shell, w, cx)
    });
    let shell = entity.context("shell")?;
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        let view = shell.read(cx);
        let id = view.nav.current.id.clone();
        let list = view.catalog.items.get(&id).context("demo list")?;
        assert_eq!(list.name, "Late night");
        let parent = list.parent.clone().context("folder")?;
        assert_eq!(list.color, view.catalog.items[&parent].color);
        assert_eq!(list.count, Some(8));
        assert_eq!(view.catalog.items["unsorted"].count, Some(2));
        assert!(!view.catalog.items.contains_key("admin"));
        assert_eq!(w.find_all(format!("location-{id}")).len(), 1);
        w.click(format!("fold-{parent}"), cx);
        w.render_frame(cx);
        assert!(w.find_all(format!("location-{id}")).is_empty());
        assert_eq!(shell.read(cx).nav.current.id, id);
        w.click(format!("fold-{parent}"), cx);
        w.render_frame(cx);
        assert_eq!(w.find_all(format!("location-{id}")).len(), 1);
        if shell.read(cx).sidebar.is_focused(w) {
            w.press("f6", cx);
        }
        assert!(!shell.read(cx).sidebar.is_focused(w));
        w.press("f6", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).sidebar.is_focused(w));
        w.press("up", cx);
        w.press("left", cx);
        assert!(!shell.read(cx).nav.expanded.contains(&parent));
        w.press("right", cx);
        assert!(shell.read(cx).nav.expanded.contains(&parent));
        w.press("[", cx);
        w.render_frame(cx);
        assert!(w.find_all(format!("location-{id}")).is_empty());
        w.press("[", cx);
        w.render_frame(cx);
        assert_eq!(w.find_all(format!("location-{id}")).len(), 1);
        w.click("Search", cx);
        w.render_frame(cx);
        assert_eq!(w.find_all("find").len(), 1);
        assert!(!shell.read(cx).sidebar.is_focused(w));
        w.press("left", cx);
        w.press("e", cx);
        w.press("[", cx);
        assert!(shell.read(cx).nav.expanded.contains(&parent));
        assert!(!shell.read(cx).device.editing && !shell.read(cx).device.sidebar_hidden);
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog.is_none());
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-l"
            } else {
                "ctrl-l"
            },
            cx,
        );
        assert!(shell.read(cx).dialog == Some(Dialog::Path));
        w.press("up", cx);
        w.press("enter", cx);
        assert_eq!(shell.read(cx).nav.current.id, parent);
        w.click("location-unsorted", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.id, "unsorted");
        w.click("Back", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.id, parent);
        w.click("Forward", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.id, "unsorted");
        check_destinations(&shell, &id, w, cx);
        Ok(())
    })??;
    let mut actions_sent = Vec::new();
    while let Ok(a) = events.try_recv() {
        actions_sent.push(a);
    }
    assert!(actions_sent.iter().any(|a| matches!(a, Action::Terms)));
    assert!(!actions_sent.iter().any(|a| matches!(a, Action::Edit(_))));
    assert!(
        actions_sent
            .iter()
            .any(|a| matches!(a,Action::Remember(d) if d.last_view.as_deref()==Some("unsorted")))
    );
    Ok(())
}

#[test]
fn location_restores_scroll_and_selection_and_discards_lost_access() -> anyhow::Result<()> {
    let demo = DemoBackend::open()?;
    let data = Library::demo(&demo);
    let catalog = Catalog::read(&data.copy, &Inbox::default(), data.demo.as_deref(), true)?;
    assert!(catalog.items.contains_key("admin"));
    let shared = catalog.items["shared"]
        .children
        .first()
        .context("share")?
        .clone();
    let mut nav = Navigation::restore(
        &Device {
            selected_album: Some("album".into()),
            scroll_offset: -320,
            last_view: Some(shared.clone()),
            ..Device::default()
        },
        &catalog,
    );
    assert_eq!(nav.current.id, shared);
    assert_eq!(nav.current.selection.as_deref(), Some("album"));
    assert!((nav.current.scroll + 320.).abs() < f32::EPSILON);
    nav.open("trash".into(), false);
    nav.step(false);
    assert!(nav.current.panel);
    assert_eq!(nav.current.selection.as_deref(), Some("album"));
    assert!((nav.current.scroll + 320.).abs() < f32::EPSILON);
    let owned = Catalog::read(&data.copy, &Inbox::default(), None, false)?;
    nav.reconcile(&owned);
    assert_eq!(nav.current.id, "root");
    let restored = Navigation::restore(
        &Device {
            last_view: Some(shared),
            ..Device::default()
        },
        &owned,
    );
    assert_eq!(restored.current.id, "root");
    Ok(())
}

/// Runs inside the real OAuth, Mailpit and passkey exercise.
pub async fn live(
    origin: &str,
    api: &tonaris_sync::Client,
    user: &crate::auth::Identity,
    browser: &reqwest::Client,
) -> anyhow::Result<()> {
    use tonaris_sync::{Paths, Session, Status, Store};
    let temp = tempfile::tempdir()?;
    let paths = Paths::at(temp.path(), temp.path(), origin, &user.id)?;
    let store = Store::open(paths.clone(), None)?;
    let session = Session::start(api.clone(), store)?;
    let mut watch = session.subscribe();
    tokio::time::timeout(
        std::time::Duration::from_secs(8),
        watch.wait_for(|copy| copy.status == Status::Live),
    )
    .await??;
    crate::browse::shared(api, "Anchor").await?;
    let inbox = crate::backend::inbox(api).await;
    anyhow::ensure!(inbox.shared.is_some(), "missing shared outline");
    let data = Library {
        share: None,
        refused: None,
        copy: session.snapshot(),
        name: user.name.clone(),
        avatar_hue: user.avatar_hue,
        artwork: None,
        creator: user.creator,
        inbox: Some(Arc::new(inbox)),
        demo: None,
        offline: false,
    };
    let other = tempfile::tempdir()?;
    sync_positions(
        &session,
        api,
        &data,
        Paths::at(other.path(), other.path(), origin, &user.id)?,
        browser,
    )
    .await?;
    super::capture::live(api, origin, &user.id).await?;
    let device = check_routes(data)?;
    let saved = device.clone();
    session.local(move |s| s.remember(&saved)).await?;
    session.stop().await;
    let copy = Store::open(paths, None)?.snapshot();
    assert_eq!(copy.device, device);
    Ok(())
}
// The non-macro tests share one dispatcher lifetime, even on an assertion error.
pub(super) fn with_window<T>(
    data: Library,
    width: f32,
    height: f32,
    run: impl FnOnce(
        &mut TestAppContext,
        gpui_kit::AnyWindowHandle,
        &Entity<Workspace>,
    ) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let dispatcher = gpui_kit::TestDispatcher::new(0);
    let scheduler = dispatcher.scheduler().clone();
    let mut cx = TestAppContext::build(dispatcher, None);
    let result = (|| {
        cx.update(crate::init)?;
        let mut entity = None;
        let (actions, _) = mpsc::unbounded_channel();
        let window = cx.open_window(size(px(width), px(height)), |w, cx| {
            let shell = cx.new(|cx| Workspace::new(data, actions, w, cx));
            entity = Some(shell.clone());
            gpui_kit::base::Root::new(shell, w, cx)
        });
        let shell = entity.context("shell")?;
        cx.run_until_parked();
        run(&mut cx, window.into(), &shell)
    })();
    cx.run_until_parked();
    cx.update(|app| {
        app.background_executor().forbid_parking();
        app.quit();
    });
    cx.run_until_parked();
    drop(cx);
    scheduler.end_test();
    result
}

fn check_routes(data: Library) -> anyhow::Result<Device> {
    with_window(data, 960., 680., |cx, window, shell| {
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            let routes = shell
                .read(cx)
                .catalog
                .items
                .keys()
                .cloned()
                .collect::<Vec<_>>();
            assert!(routes.len() >= 11);
            for id in routes {
                shell.update(cx, |v, cx| v.go(&id, w, cx));
                w.render_frame(cx);
                assert_eq!(shell.read(cx).nav.current.id, id);
                assert_eq!(w.find_all("Search").len(), 1);
            }
            shell.read(cx).device.clone()
        })
    })
}

fn local_store() -> anyhow::Result<(tempfile::TempDir, tonaris_sync::Store)> {
    let temp = tempfile::tempdir()?;
    let paths = tonaris_sync::Paths::at(
        temp.path(),
        temp.path(),
        "https://a.test",
        crate::sleeves::OWNER,
    )?;
    let mut store = tonaris_sync::Store::open(paths, None)?;
    store.bootstrap(include_bytes!("../../assets/owned.json").as_slice())?;
    Ok((temp, store))
}

#[test]
fn shared_root_has_owner_symbols_and_requires_current_reference() -> anyhow::Result<()> {
    use serde_json::json;
    let (_temp, mut store) = local_store()?;
    let id = store.snapshot().all("reference")?[0]["containerId"]
        .as_str()
        .context("reference")?
        .to_owned();
    let mut entry = json!({"containerId":id,"kind":"list","available":true,"name":"Summer","role":"view","owner":{"id":"a","displayName":"Mira","avatarHue":null},"via":{"invitation":true,"link":false},"containers":[]});
    let read =
        |store: &tonaris_sync::Store, entry: &serde_json::Value| -> anyhow::Result<Catalog> {
            let inbox = Inbox {
                shared: Some(serde_json::from_value(json!({"entries":[entry]}))?),
                ..Inbox::default()
            };
            Catalog::read(&store.snapshot(), &inbox, None, false)
        };
    let direct = read(&store, &entry)?;
    let key = direct.items["shared"]
        .children
        .first()
        .context("shared list")?
        .clone();
    assert_eq!(direct.items[&key].owner.as_deref(), Some("Mira"));
    assert!(direct.items[&key].albums());
    entry["kind"] = "folder".into();
    entry["color"] = "blue".into();
    entry["containers"] =
        json!([{"id":"child","kind":"list","parentId":id,"name":"Child","icon":"guitar"}]);
    let folder = read(&store, &entry)?;
    let child = &folder.items[&key].children[0];
    assert_eq!(folder.items[child].icon, "guitar");
    assert_eq!(folder.items[child].color, folder.items[&key].color);
    assert_eq!(folder.path(child).len(), 3);
    let mut nav = Navigation::restore(
        &Device {
            last_view: Some(child.clone()),
            ..Device::default()
        },
        &folder,
    );
    store.apply(&[serde_json::from_value(
        json!({"entity":"reference","op":"delete","seq":1,"id":id,"data":null,"mutationId":null}),
    )?])?;
    let lost = read(&store, &entry)?;
    assert_eq!(lost.items["shared"].children, Vec::<String>::new());
    nav.reconcile(&lost);
    assert_eq!(nav.current.id, "root");
    Ok(())
}

#[gpui_kit::test]
fn reset_closes_workspace(cx: &mut TestAppContext) {
    let result = exercise_reset(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn exercise_reset(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use crate::{
        startup::{Screen, WindowState},
        welcome::Desktop,
    };
    let (_temp, mut store) = local_store()?;
    let screen = |copy| {
        Screen::Library(Library {
            share: None,
            refused: None,
            copy,
            name: "Robin".into(),
            avatar_hue: None,
            artwork: None,
            creator: false,
            inbox: None,
            demo: None,
            offline: false,
        })
    };
    cx.update(crate::init)?;
    let (actions, _) = mpsc::unbounded_channel();
    let (tx, screens) = tokio::sync::watch::channel(screen(store.snapshot()));
    let window = cx.open_window(size(px(1280.), px(800.)), |w, cx| {
        let shell = cx.new(|cx| Desktop::new(WindowState { actions, screens }, w, cx));
        gpui_kit::base::Root::new(shell, w, cx)
    });
    let count = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update_window(window.into(), |_, w, cx| {
            w.render_frame(cx);
            w.find_all("location-root").len()
        })
    };
    assert_eq!(count(cx)?, 1);
    store.reset(false)?;
    tx.send_replace(screen(store.snapshot()));
    assert_eq!(count(cx)?, 0);
    store.bootstrap(include_bytes!("../../assets/owned.json").as_slice())?;
    tx.send_replace(screen(store.snapshot()));
    assert_eq!(count(cx)?, 1);
    Ok(())
}

fn check_destinations(shell: &Entity<Workspace>, id: &str, w: &mut Window, cx: &mut gpui_kit::App) {
    w.click("account", cx);
    w.render_frame(cx);
    assert_eq!(w.find_all("Privacy").len(), 1);
    w.click("Terms", cx);
    let shared = shell.read(cx).catalog.items["shared"].children[0].clone();
    shell.update(cx, |v, cx| v.go(&shared, w, cx));
    w.press("c", cx);
    assert!(shell.read(cx).dialog.is_none());
    shell.update(cx, |v, cx| v.go(id, w, cx));
    w.press("c", cx);
    assert!(shell.read(cx).dialog == Some(Dialog::Add));
    shell.update(cx, |v, cx| {
        v.catalog.items.remove(id);
        v.nav.reconcile(&v.catalog);
        v.close(w, cx);
    });
}

#[test]
fn presentation_uses_original_fields_and_one_personal_order() -> anyhow::Result<()> {
    use serde_json::{json, to_value};
    let (_temp, mut store) = local_store()?;
    let mut data = Library::demo(&DemoBackend::open()?);
    let catalog = Catalog::read(&data.copy, &Inbox::default(), None, false)?;
    let list = catalog
        .items
        .values()
        .find(|i| i.name == "Late night")
        .context("list")?;
    let p = page::Page::read(&data, list)?;
    assert_eq!(p.order.len(), 8);
    let first = p.header(&json!({})).context("first")?;
    assert_eq!(first.title, "Night Bus Hymns");
    assert_eq!(p.header(&json!({"headerAlbumId":"lost"})), Some(first));
    let mut h = display::Header::new(&p);
    h.draft["headerPosition"] = json!(0);
    let edit = h.save().context("header")?;
    let envelope = to_value(&edit)?;
    assert_eq!(envelope["base"], json!({"headerPosition":null}));
    assert_eq!(
        envelope["args"],
        json!({"viewKey":list.id,"headerPosition":0})
    );
    let manual = p
        .update(json!({"sortMode":"manual","sortDir":"asc","grouped":true}))
        .context("manual")?;
    store.enqueue(&[edit, manual])?;
    data.copy = store.snapshot();
    let grouped = page::Page::read(&data, list)?;
    assert_eq!(grouped.saved["headerPosition"], 0);
    assert_eq!(grouped.order.len(), 8);
    let span = grouped.group(0).context("Albums")?;
    assert!(span.len() > 1 && span.len() < 8);
    assert!(grouped.move_item(0, span.end, true).is_none());
    let movement = grouped.move_item(0, 1, true).context("move")?;
    let wire = to_value(&movement)?;
    assert_eq!(wire["name"], "order.set");
    let keys = wire["args"]["keys"].as_object().context("keys")?;
    assert!(keys.contains_key(&grouped.order[0]));
    for id in keys.keys() {
        assert!(wire["base"].get(id).is_some());
    }
    store.enqueue(&[movement])?;
    data.copy = store.snapshot();
    let after = page::Page::read(&data, list)?;
    assert_eq!(after.order[1], grouped.order[0]);
    assert_eq!(after.sequence.len(), p.order.len());
    assert_eq!(after.albums, p.albums);
    let combined = after.update(json!({"grouped":false})).context("combined")?;
    store.enqueue(&[combined])?;
    data.copy = store.snapshot();
    assert_eq!(page::Page::read(&data, list)?.order, after.sequence);
    let root = page::Page::read(&data, &catalog.items["root"])?;
    assert_eq!(root.layout, "grid");
    assert!(root.move_item(1, 0, false).is_some());
    let inbox = page::Page::read(&data, &catalog.items["unsorted"])?;
    assert_eq!(inbox.order.len(), 2);
    for id in inbox.order {
        assert!(data.copy.memberships(&id)?.is_empty());
    }
    Ok(())
}

#[gpui_kit::test]
fn presentation_controls(cx: &mut TestAppContext) {
    let result = exercise_display(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn exercise_display(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use crate::backend::DesktopBackend as _;
    cx.update(crate::init)?;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut demo = DemoBackend::open()?;
    let mut entity = None;
    let window = cx.open_window(size(px(1280.), px(800.)), |w, cx| {
        let shell = cx.new(|cx| Workspace::new(Library::demo(&demo), tx, w, cx));
        entity = Some(shell.clone());
        gpui_kit::base::Root::new(shell, w, cx)
    });
    let shell = entity.context("shell")?;
    cx.run_until_parked();
    for (control, field, value) in [
        ("Rows", "layout", "rows"),
        ("Name", "sortMode", "name"),
        ("Release type", "grouped", "true"),
        ("Gatefold", "gatefold", "true"),
        ("Manual", "sortMode", "manual"),
    ] {
        cx.update_window(window.into(), |_, w, cx| {
            w.render_frame(cx);
            if !matches!(control, "Rows" | "Gatefold") {
                w.press("v", cx);
                w.render_frame(cx);
            }
            assert!(!w.find_all(control).is_empty(), "missing {control}");
            w.click(control, cx);
            if !matches!(control, "Rows" | "Gatefold") {
                assert!(shell.read(cx).dialog == Some(Dialog::Display));
                w.press("escape", cx);
            }
        })?;
        let updates = std::iter::from_fn(|| rx.try_recv().ok())
            .find_map(|e| {
                if let Action::Edit(items) = e {
                    Some(items)
                } else {
                    None
                }
            })
            .context("expected edit")?;
        let args = &serde_json::to_value(&updates[0])?["args"];
        assert_eq!(
            args[field]
                .as_str()
                .map_or_else(|| args[field].to_string(), str::to_owned),
            value
        );
        tokio::runtime::Builder::new_current_thread()
            .build()?
            .block_on(demo.edit(updates))?;
        cx.update(|cx| shell.update(cx, |v, cx| v.receive(Library::demo(&demo), cx)));
        cx.run_until_parked();
    }
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find_all("active-sleeve").len(), 1);
        assert_eq!(w.find_all("location-root").len(), 1);
        w.press("right", cx);
        let view = shell.read(cx);
        let Some(p) = &view.page else { return false };
        assert_eq!(view.active_index(p), 1);
        w.press("alt-up", cx);
        true
    })?
    .then_some(())
    .context("Gatefold unavailable")?;
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|a| matches!(a, Action::Edit(_))));
    Ok(())
}

/// A second live reader must observe an actual committed position, including
/// the null base for a previously unplaced album. Never use a real library.
async fn sync_positions(
    session: &tonaris_sync::Session,
    api: &tonaris_sync::Client,
    data: &Library,
    paths: tonaris_sync::Paths,
    browser: &reqwest::Client,
) -> anyhow::Result<()> {
    use serde_json::json;
    use tokio::time::{Duration, timeout};
    use tonaris_sync::{Session, Status, Store, core::ids::Ids};
    let limit = Duration::from_secs(10);
    let art = tonaris_sync::Artwork::new(api.clone(), &paths, 1024 * 1024)?;
    let reader = Session::start(api.clone(), Store::open(paths.clone(), None)?)?;
    let mut snapshots = reader.subscribe();
    timeout(limit, snapshots.wait_for(|s| s.status == Status::Live)).await??;
    let mut ids = Ids::default();
    let mut next = || {
        ids.generate()
            .map(|id| id.to_string())
            .map_err(anyhow::Error::msg)
    };
    let list = next()?;
    let mut edits = vec![serde_json::from_value(
        json!({"name":"container.create","mutationId":next()?,"args":{"name":"Desktop order","id":list,"parentId":null,"kind":"list"}}),
    )?];
    for title in ["Anchor", "Second"] {
        edits.push(serde_json::from_value(json!({"name":"album.create","mutationId":next()?,"args":{"id":next()?,"title":title,"artistCredit":"Example","originalYear":2004,"recordingYearStart":null,"recordingYearEnd":null,"releaseType":null,"isLive":null,"listId":list}}))?);
    }
    edits.push(
        page::patch(
            Some(&list),
            &json!({}),
            json!({"sortMode":"manual","sortDir":"asc","layout":"grid","gatefold":false}),
        )
        .context("display")?,
    );
    session.local(move |s| s.enqueue(&edits)).await?;
    timeout(
        limit,
        snapshots.wait_for(|s| {
            s.count("membership", &list).ok() == Some(2)
                && s.record::<serde_json::Value>("view", &list)
                    .is_ok_and(|v| v.is_some())
        }),
    )
    .await??;
    let read = || -> anyhow::Result<_> {
        let mut current = data.clone();
        current.copy = reader.snapshot();
        let catalog = Catalog::read(&current.copy, &Inbox::default(), None, false)?;
        page::Page::read(&current, &catalog.items[&list])
    };
    let before = read()?;
    timeout(
        limit,
        browser
            .post("http://localhost/order")
            .body(list.clone())
            .send(),
    )
    .await??
    .error_for_status()?;
    let command = before.move_item(1, 0, false).context("move to top")?;
    session.local(move |s| s.enqueue(&[command])).await?;
    timeout(
        limit,
        snapshots.wait_for(|s| s.count("position", &list).ok() == Some(1)),
    )
    .await??;
    let after = read()?;
    assert_eq!(after.order[0], before.order[1]);
    assert_eq!(before.albums, after.albums);
    let id = &after.order[0];
    let cover = picker::signed(api, &art, &after.albums[id]).await?;
    let commands=[
        page::edit("album.setArtwork",json!({"id":id,"artworkUrl":cover}),json!({"artworkUrl":null})).context("artwork")?,
        page::edit("album.update",json!({"id":id,"recordingYearStart":2001,"isLive":true}),json!({"recordingYearStart":null,"isLive":null})).context("metadata")?,
        page::edit("link.set",json!({"albumId":id,"service":"spotify","url":"https://open.spotify.com/playlist/42xxsfm4FFyeL8ncoCEXQk"}),json!({"url":null})).context("playlist")?,
        page::edit("album.describe",json!({"id":id,"description":"**Notes**"}),json!({"description":null})).context("description")?,
    ];
    session.local(move |s| s.enqueue(&commands)).await?;
    timeout(
        limit,
        snapshots.wait_for(|s| {
            s.record::<serde_json::Value>("album", id)
                .ok()
                .flatten()
                .is_some_and(|a| a["description"] == "**Notes**")
        }),
    )
    .await??;
    let updated = read()?;
    assert_eq!(updated.albums[id].artwork_url.as_ref(), Some(&cover));
    assert_eq!(updated.albums[id].recording_year_start, Some(2001));
    assert_eq!(updated.links[id].len(), 1);
    super::fields::live(session, &reader, api, id).await?;
    super::trash::live(session, &reader, api).await?;
    super::history::live(session, &reader, api, id, &after.order[1]).await?;
    super::stress::exercise(session, &reader, data).await?;
    reader.stop().await;
    super::activity::live(session, api, paths, id).await?;
    Ok(())
}

#[test]
fn layout_compares_both_fields_and_preserves_markdown_literals() -> anyhow::Result<()> {
    use serde_json::json;
    let start = json!({"gatefold":null,"layout":null});
    let edit = page::patch(Some("unsorted"), &start, json!({"gatefold":true})).context("fold")?;
    let body = serde_json::to_value(edit)?;
    assert_eq!(body["base"], start);
    assert_eq!(
        body["args"],
        json!({"viewKey":"unsorted","gatefold":true,"layout":null})
    );
    let defaults = json!({"layout":"rows","gatefold":false});
    let body = serde_json::to_value(page::patch(None, &defaults, json!({"layout":"grid"})))?;
    assert_eq!(body["base"], defaults);
    assert_eq!(body["args"], json!({"layout":"grid","gatefold":false}));
    assert_eq!(content::plain("A*Teens and **B**"), "A*Teens and B");
    Ok(())
}

#[test]
fn hidden_group_is_absent_from_navigation_but_keeps_manual_positions() -> anyhow::Result<()> {
    use serde_json::json;
    let mut data = Library::demo(&DemoBackend::open()?);
    let (_temp, mut store) = local_store()?;
    let catalog = Catalog::read(&data.copy, &Inbox::default(), None, false)?;
    let list = catalog
        .items
        .values()
        .find(|i| i.name == "Late night")
        .context("list")?;
    let edit = page::patch(
        Some(&list.id),
        &json!({}),
        json!({"grouped":true,"sortMode":"manual","sortDir":"asc"}),
    )
    .context("choice")?;
    store.enqueue(&[edit])?;
    data.copy = store.snapshot();
    let mut p = page::Page::read(&data, list)?;
    let full = p.sequence.clone();
    let count = p.counts["album"];
    p.collapse(&std::collections::HashSet::from(["album"]));
    assert_eq!(p.order.len(), full.len() - count);
    assert_eq!(p.sequence, full);
    assert!(
        p.order
            .iter()
            .all(|id| tonaris_sync::core::order::group(&p.albums[id]) != "album")
    );
    Ok(())
}

#[gpui_kit::test]
fn album_inspector(cx: &mut TestAppContext) {
    let result = inspect(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn inspect(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use crate::backend::DesktopBackend as _;
    use serde_json::json;
    cx.update(crate::init)?;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut demo = DemoBackend::open()?;
    let mut view = None;
    let window = cx.open_window(size(px(1280.), px(800.)), |w, cx| {
        let shell = cx.new(|cx| Workspace::new(Library::demo(&demo), tx, w, cx));
        view = Some(shell.clone());
        gpui_kit::base::Root::new(shell, w, cx)
    });
    let shell = view.context("shell")?;
    cx.update_window(window.into(), |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    let id = cx.update_window(window.into(), |_, w, cx| -> anyhow::Result<_> {
        w.render_frame(cx);
        let page = shell.read(cx).page.clone().context("page")?;
        let first = page.order[0].clone();
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        w.click("decade-1980", cx);
        assert_eq!(shell.read(cx).cursor_id.as_ref(), page.order.get(1));
        w.press("home", cx);
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.selection.as_ref(), Some(&first));
        assert!(w.find_all("Edit album").is_empty());
        w.press("o", cx);
        assert!(shell.read(cx).dialog == Some(Dialog::Services));
        w.press("escape", cx);
        w.render_frame(cx);
        w.click("Close panel", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).nav.current.selection.is_none());
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        w.press("e", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).device.editing);
        w.click(format!("check-{first}"), cx);
        assert!(shell.read(cx).inspector.checked.contains(&first));
        w.press("enter", cx);
        w.render_frame(cx);
        let edit = shell.read(cx).inspector.editor.as_ref().context("inline")?;
        assert_eq!(edit.inline, Some("title"));
        shell
            .update(cx, |v, cx| {
                v.inspector
                    .editor
                    .as_ref()
                    .map(|edit| edit.set("title", String::new(), w, cx))
            })
            .context("editor")?;
        shell.update(cx, |v, cx| v.toggle_edit(w, cx));
        assert!(shell.read(cx).device.editing);
        let edit = shell.read(cx).inspector.editor.as_ref().context("draft")?;
        assert_eq!(edit.error.map(|e| e.0), Some("title"));
        shell
            .update(cx, |v, cx| {
                v.inspector
                    .editor
                    .as_ref()
                    .map(|edit| edit.set("title", "New name".into(), w, cx))
            })
            .context("editor")?;
        assert!(w.find_all("Save edit").is_empty());
        w.press("enter", cx);
        w.render_frame(cx);
        assert!(!w.find_all("edit-title").is_empty());
        Ok(first)
    })??;
    let updates = take_edits(&mut rx)?;
    let saved = serde_json::to_value(&updates[0])?;
    assert_eq!(updates.len(), 1);
    assert_eq!(saved["base"], json!({"title":"Blue Hour Sessions"}));
    assert_eq!(saved["args"], json!({"id":id,"title":"New name"}));
    let runtime = tokio::runtime::Builder::new_current_thread().build()?;
    runtime.block_on(demo.edit(updates))?;
    cx.update(|cx| shell.update(cx, |v, cx| v.receive(Library::demo(&demo), cx)));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| w.render_frame(cx))?;
    cx.run_until_parked();
    form_changes(&shell, window.into(), cx)?;
    let mut commands = Vec::new();
    while let Ok(batch) = take_edits(&mut rx) {
        commands.extend(batch);
    }
    assert_eq!(commands.len(), 4);
    verify_form(&mut demo, &runtime, &id, commands)
}
fn verify_form(
    demo: &mut DemoBackend,
    runtime: &tokio::runtime::Runtime,
    id: &str,
    commands: Vec<tonaris_sync::core::wire::Mutation>,
) -> anyhow::Result<()> {
    use crate::backend::DesktopBackend as _;
    use serde_json::json;
    let records = serde_json::to_value(&commands)?;
    let command = |name: &str| -> anyhow::Result<_> {
        records
            .as_array()
            .context("commands")?
            .iter()
            .find(|row| row["name"] == name)
            .context("command missing")
    };
    assert_eq!(
        command("album.update")?["base"],
        json!({"recordingYearStart":null,"recordingYearEnd":null})
    );
    assert_eq!(records[1]["base"], json!({"isLive":false}));
    assert_eq!(
        command("album.setArtwork")?["base"],
        json!({"artworkUrl":"https://covers.tonaris.test/bluehour.png"})
    );
    assert_eq!(command("link.set")?["base"], json!({"url":null}));
    assert_eq!(
        command("link.set")?["args"]["url"],
        "https://open.spotify.com/playlist/42xxsfm4FFyeL8ncoCEXQk"
    );
    runtime.block_on(demo.edit(commands))?;
    let copy = Library::demo(demo).copy;
    let album = copy
        .record::<serde_json::Value>("album", id)?
        .context("saved album")?;
    assert_eq!(album["recordingYearEnd"], 1965);
    assert_eq!(album["title"], "New name");
    assert_eq!(
        album["artworkUrl"],
        command("album.setArtwork")?["args"]["artworkUrl"]
    );
    Ok(())
}
pub(super) fn take_edits(
    rx: &mut mpsc::UnboundedReceiver<Action>,
) -> anyhow::Result<Vec<tonaris_sync::core::wire::Mutation>> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .find_map(|e| {
            if let Action::Edit(items) = e {
                Some(items)
            } else {
                None
            }
        })
        .context("edit")
}
fn form_changes(
    shell: &Entity<Workspace>,
    window: gpui_kit::AnyWindowHandle,
    cx: &mut TestAppContext,
) -> anyhow::Result<()> {
    let select_all = if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    for (key, bad, good) in [
        ("originalYear", "", ""),
        ("recordingYearStart", "1964–1962", "1964–1965"),
        (
            "spotify",
            "https://example.org/",
            "spotify:playlist:42xxsfm4FFyeL8ncoCEXQk",
        ),
    ] {
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            assert!(w.find_all("Edit album").is_empty());
            assert!(w.find_all("Save edit").is_empty());
            assert_eq!(w.find_all("edit-title")[0].value(), Some("New name"));
            if key == "spotify" {
                w.click("Live", cx);
                shell
                    .read(cx)
                    .inspector
                    .scroll
                    .set_offset(gpui_kit::point(px(0.), px(-600.)));
                w.render_frame(cx);
                w.click("replace-spotify", cx);
                w.render_frame(cx);
            }
            w.click(format!("edit-{key}"), cx);
            w.press(select_all, cx);
            w.press("backspace", cx);
            if !bad.is_empty() {
                w.input(bad, cx);
            }
            w.render_frame(cx);
            w.press("enter", cx);
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
            w.render_frame(cx);
            let edit = shell
                .read(cx)
                .inspector
                .editor
                .as_ref()
                .context("validation")?;
            assert_eq!(
                edit.error.map(|e| e.0),
                Some(key),
                "value {:?} focus {}",
                edit.value(key, cx),
                edit.focused(w, cx)
            );
            w.click("Next album", cx);
            w.render_frame(cx);
            assert_eq!(w.find_all("edit-title")[0].value(), Some("New name"));
            if good.is_empty() {
                w.press("escape", cx);
                w.render_frame(cx);
                assert_eq!(w.find_all("edit-originalYear")[0].value(), Some("1961"));
            } else {
                w.press(select_all, cx);
                w.input(good, cx);
                w.press("enter", cx);
                w.render_frame(cx);
            }
            Ok(())
        })??;
        cx.run_until_parked();
    }
    cx.update_window(window, |_, w, cx| {
        shell
            .read(cx)
            .inspector
            .scroll
            .set_offset(gpui_kit::point(px(0.), px(0.)));
        w.render_frame(cx);
        w.click("Find artwork", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog == Some(Dialog::Artwork));
        w.click("candidate-3", cx);
        w.render_frame(cx);
        w.click("Use cover", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog.is_none());
        shell.update(cx, |v, cx| v.toggle_edit(w, cx));
        assert!(!shell.read(cx).device.editing);
        Ok(())
    })?
}

#[gpui_kit::test]
fn reconnect_while_typing(cx: &mut TestAppContext) {
    let result = preserve_draft(cx);
    assert!(result.is_ok(), "{result:?}");
}
fn preserve_draft(cx: &mut TestAppContext) -> anyhow::Result<()> {
    cx.update(crate::init)?;
    let (actions, mut events) = mpsc::unbounded_channel();
    let demo = DemoBackend::open()?;
    let data = Library::demo(&demo);
    let mut entity = None;
    let window = cx.open_window(size(px(1280.), px(800.)), |w, cx| {
        let shell = cx.new(|cx| Workspace::new(data.clone(), actions, w, cx));
        entity = Some(shell.clone());
        gpui_kit::base::Root::new(shell, w, cx)
    });
    let shell = entity.context("shell")?;
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        w.press("e", cx);
        w.render_frame(cx);
        w.press("enter", cx);
        w.render_frame(cx);
        shell.update(cx, |v, cx| -> anyhow::Result<()> {
            let edit = v.inspector.editor.as_ref().context("inline")?;
            edit.set("title", "Uncommitted".into(), w, cx);
            assert_eq!(edit.value("title", cx), "Uncommitted");
            assert_eq!(v.catalog.items[&v.nav.current.id].name, "Late night");
            let mut disconnected = data.clone();
            disconnected.inbox = None;
            disconnected.offline = true;
            assert!(v.has_drafts(cx));
            v.receive(disconnected, cx);
            Ok(())
        })
    })??;
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        let v = shell.read(cx);
        assert_eq!(v.catalog.items[&v.nav.current.id].name, "Late night");
        assert!(v.nav.current.selection.is_some());
        assert_eq!(
            v.inspector
                .editor
                .as_ref()
                .map(|edit| edit.value("title", cx)),
            Some("Uncommitted".into())
        );
        w.press("escape", cx);
        w.render_frame(cx);
        assert_eq!(
            w.find_all("edit-title")[0].value(),
            Some("Blue Hour Sessions")
        );
    })?;

    cx.update_window(window.into(), |_, w, cx| {
        shell.update(cx, |v, cx| -> anyhow::Result<()> {
            let page = Arc::get_mut(v.page.as_mut().context("page")?).context("page shared")?;
            let id = page.order[0].clone();
            page.albums.get_mut(&id).context("first")?.title = "Title with trailing space ".into();
            v.activate(&id, w, cx);
            v.start_editor(None, w, cx);
            let edit = v.inspector.editor.as_ref().context("form")?;
            edit.set("artworkUrl", "https://example.org/new.jpg".into(), w, cx);
            assert!(v.finish_editor(w, cx));
            v.start_editor(None, w, cx);
            let edit = v.inspector.editor.as_ref().context("form")?;
            edit.set(
                "qobuz",
                "https://open.qobuz.com/album/5rbab720xe8ei".into(),
                w,
                cx,
            );
            v.toggle_panel(false, w, cx);
            assert!(v.nav.current.selection.is_none());
            Ok(())
        })
    })??;
    let edits = take_edits(&mut events)?;
    assert_eq!(edits.len(), 1);
    assert_eq!(serde_json::to_value(&edits[0])?["name"], "album.setArtwork");
    let link = serde_json::to_value(take_edits(&mut events)?)?;
    assert_eq!(link[0]["name"], "link.set");
    assert_eq!(
        link[0]["args"]["url"],
        "https://open.qobuz.com/album/5rbab720xe8ei"
    );
    assert!(take_edits(&mut events).is_err());
    Ok(())
}

/// Submit to the disposable API. Wait for the stream to commit the result in both copies.
pub(super) async fn commit(
    session: &tonaris_sync::Session,
    reader: &tonaris_sync::Session,
    items: Vec<tonaris_sync::core::wire::Mutation>,
) -> anyhow::Result<Vec<serde_json::Value>> {
    use tokio::time::{Duration, timeout};
    use tonaris_sync::Stage;
    let ids = items
        .iter()
        .map(|m| m.mutation_id.clone())
        .collect::<Vec<_>>();
    session.local(move |s| s.enqueue(&items)).await?;
    let mut watch = session.subscribe();
    timeout(Duration::from_secs(12), async {
        loop {
            let saves = watch.borrow_and_update().saves()?;
            let batch = saves
                .iter()
                .filter(|s| ids.contains(&s.mutation.mutation_id))
                .collect::<Vec<_>>();
            if batch.len() == ids.len()
                && batch.iter().all(|s| {
                    !matches!(
                        s.stage,
                        Stage::Pending | Stage::Unconfirmed | Stage::Waiting
                    )
                })
            {
                let mut results = vec![];
                for item in batch {
                    let answer = serde_json::json!(item.outcome);
                    anyhow::ensure!(item.stage == Stage::Confirmed, "Unexpected {answer}");
                    reader
                        .await_seq(answer["seq"].as_u64().context("missing seq")?)
                        .await?;
                    results.push(answer["result"].clone());
                }
                return anyhow::Ok(results);
            }
            watch.changed().await?;
        }
    })
    .await?
}

pub(super) fn demo_window(
    cx: &mut TestAppContext,
    offline: bool,
) -> anyhow::Result<(
    Entity<Workspace>,
    gpui_kit::AnyWindowHandle,
    mpsc::UnboundedReceiver<Action>,
)> {
    demo_window_at(cx, offline, 1280., 800.)
}

pub(super) fn demo_window_at(
    cx: &mut TestAppContext,
    offline: bool,
    width: f32,
    height: f32,
) -> anyhow::Result<(
    Entity<Workspace>,
    gpui_kit::AnyWindowHandle,
    mpsc::UnboundedReceiver<Action>,
)> {
    cx.update(crate::init)?;
    cx.update(|app| app.set_reduce_motion(true));
    let (actions, events) = mpsc::unbounded_channel();
    let demo = DemoBackend::open()?;
    let mut data = Library::demo(&demo);
    data.offline = offline;
    let mut entity = None;
    let window = cx.open_window(size(px(width), px(height)), |w, cx| {
        let shell = cx.new(|cx| Workspace::new(data, actions, w, cx));
        entity = Some(shell.clone());
        gpui_kit::base::Root::new(shell, w, cx)
    });
    cx.run_until_parked();
    Ok((entity.context("shell")?, window.into(), events))
}

#[gpui_kit::test]
fn desktop_accessibility_enter(cx: &mut TestAppContext) {
    let run = account_by_keyboard(cx);
    assert!(run.is_ok(), "{run:?}");
}
fn account_by_keyboard(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, _events) = demo_window(cx, false)?;
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        w.press("f6", cx);
        w.render_frame(cx);
        anyhow::ensure!(shell.read(cx).sidebar.is_focused(w));
        // The Account button immediately precedes the tree.
        w.press("shift-tab", cx);
        w.press("enter", cx);
        w.render_frame(cx);
        let view = shell.read(cx);
        anyhow::ensure!(
            view.dialog == Some(Dialog::Account),
            "Enter must open the focused account button. Dialog opened {}, album selected {}",
            view.dialog.is_some(),
            view.nav.current.selection.is_some()
        );
        anyhow::ensure!(view.nav.current.selection.is_none());
        Ok(())
    })?
}

#[gpui_kit::test]
fn desktop_row_actions(cx: &mut TestAppContext) {
    let result = exercise_row_actions(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn exercise_row_actions(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut events) = demo_window(cx, false)?;
    cx.update_window(window, |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    let (folder, home) = cx.update_window(window, |_, w, cx| -> anyhow::Result<_> {
        w.render_frame(cx);
        let view = shell.read(cx);
        let home = view.nav.current.id.clone();
        let folder = view.catalog.items[&home].parent.clone().context("folder")?;
        let row = format!("location-{folder}");
        w.right_click(row.clone(), cx);
        w.render_frame(cx);
        assert_eq!(w.find_all("tree-actions").len(), 1);
        assert_eq!(shell.read(cx).nav.current.id, home);
        w.click("row-Color", cx);
        w.render_frame(cx);
        w.click("row-Violet", cx);
        w.render_frame(cx);
        let edits = take_edits(&mut events)?;
        assert_eq!(
            serde_json::json!(edits[0])["args"],
            serde_json::json!({"id":folder,"color":"violet"})
        );
        w.hover(row.clone(), cx);
        w.render_frame(cx);
        w.click(format!("actions-{folder}"), cx);
        w.render_frame(cx);
        w.click("row-New list", cx);
        w.render_frame(cx);
        assert_eq!(
            shell
                .read(cx)
                .organize
                .form
                .as_ref()
                .and_then(organize::Form::parent),
            Some(folder.as_str())
        );
        w.press("escape", cx);
        w.render_frame(cx);
        w.press("shift-f10", cx);
        w.render_frame(cx);
        assert_eq!(w.find_all("tree-actions").len(), 1);
        w.press("f2", cx);
        w.render_frame(cx);
        w.input("Free jazz", cx);
        w.press("enter", cx);
        w.render_frame(cx);
        let edits = take_edits(&mut events)?;
        assert_eq!(edits.len(), 1);
        assert_eq!(
            serde_json::json!(edits[0])["args"],
            serde_json::json!({"id":folder,"name":"Free jazz"})
        );
        w.right_click(row, cx);
        w.render_frame(cx);
        w.click("row-Icon…", cx);
        w.render_frame(cx);
        w.click("Browse by genre", cx);
        w.render_frame(cx);
        w.click("Jazz and blues", cx);
        w.render_frame(cx);
        w.input("free jazz", cx);
        Ok((folder, home))
    })??;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        assert_eq!(w.find_all("suggestion-spiral").len(), 1);
        // Jazz already uses the saxophone. Eye moves up to the second tile.
        assert_eq!(
            w.find_all("suggestion-saxophone")[0].label(),
            Some("Saxophone, Used by Jazz")
        );
        for key in ["down", "right", "enter"] {
            w.press(key, cx);
            w.render_frame(cx);
        }
        assert!(shell.read(cx).dialog.is_none());
        let edits = take_edits(&mut events)?;
        assert_eq!(edits.len(), 1);
        assert_eq!(
            serde_json::json!(edits[0])["args"],
            serde_json::json!({"id":folder,"icon":"eye"})
        );
        assert_eq!(shell.read(cx).nav.current.id, home);
        Ok(())
    })?
}

#[gpui_kit::test]
fn desktop_row_escape(cx: &mut TestAppContext) {
    let result = row_cancel(cx);
    assert!(result.is_ok(), "{result:?}");
}
fn row_cancel(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut events) = demo_window_at(cx, true, 960., 680.)?;
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        let view = shell.read(cx);
        let list = view.nav.current.id.clone();
        let parent = view.catalog.items[&list].parent.clone().context("parent")?;
        let row = format!("location-{list}");
        w.right_click(row.clone(), cx);
        w.render_frame(cx);
        w.click("row-New folder", cx);
        w.render_frame(cx);
        let f = shell
            .read(cx)
            .organize
            .form
            .as_ref()
            .context("new folder")?;
        assert!(f.mode == organize::Mode::Folder);
        assert_eq!(f.parent(), Some(parent.as_str()));
        w.press("escape", cx);
        w.render_frame(cx);
        w.right_click(row, cx);
        w.render_frame(cx);
        w.hover("row-Color", cx);
        w.render_frame(cx);
        assert_eq!(w.find_all("row-colors").len(), 1);
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.find_all("row-colors").is_empty());
        assert_eq!(w.find_all("tree-actions").len(), 1);
        w.click("row-Icon…", cx);
        w.render_frame(cx);
        assert!(w.find_all("No icon").is_empty());
        w.click("Browse by genre", cx);
        w.render_frame(cx);
        assert!(w.find_all("Browse by genre").is_empty());
        w.press("tab", cx);
        w.render_frame(cx);
        w.press("down", cx);
        w.render_frame(cx);
        w.press("tab", cx);
        w.render_frame(cx);
        w.press("escape", cx);
        w.render_frame(cx);
        assert_eq!(w.find_all("Browse by genre").len(), 1);
        assert!(shell.read(cx).dialog == Some(Dialog::Manage));
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog.is_none());
        assert!(shell.read(cx).sidebar.is_focused(w));
        assert!(take_edits(&mut events).is_err());
        w.right_click(format!("location-{parent}"), cx);
        w.render_frame(cx);
        w.click("row-Icon…", cx);
        w.render_frame(cx);
        w.click("No icon", cx);
        w.render_frame(cx);
        let change = take_edits(&mut events)?;
        assert_eq!(change.len(), 1);
        let item = serde_json::json!(change[0]);
        assert_eq!(item["args"], serde_json::json!({"id":parent,"icon":null}));
        assert_eq!(item["base"]["icon"], "moon");
        Ok(())
    })?
}

#[gpui_kit::test]
fn desktop_collection_context(cx: &mut TestAppContext) {
    let result = collection_context(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn collection_context(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut events) = demo_window(cx, false)?;
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("location-root", cx);
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        let view = shell.read(cx);
        let id = view
            .catalog
            .items
            .values()
            .find(|i| i.name == "Jazz")
            .context("Jazz")?
            .id
            .clone();
        let tile = format!("sleeve-{id}");
        w.right_click(tile.clone(), cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog == Some(Dialog::Tree));
        assert_eq!(shell.read(cx).row_menu.target, id);
        w.click("row-Delete…", cx);
        w.render_frame(cx);
        assert!(
            shell
                .read(cx)
                .organize
                .form
                .as_ref()
                .is_some_and(|f| f.key == id && f.mode == organize::Mode::Remove)
        );
        w.press("escape", cx);
        w.render_frame(cx);
        w.right_click(tile, cx);
        w.render_frame(cx);
        w.click("row-Move to…", cx);
        w.render_frame(cx);
        assert!(
            shell
                .read(cx)
                .organize
                .form
                .as_ref()
                .is_some_and(|f| f.key == id && f.mode == organize::Mode::Move && f.picking)
        );
        assert_eq!(shell.read(cx).nav.current.id, "root");
        assert!(take_edits(&mut events).is_err());
        Ok(())
    })?
}
