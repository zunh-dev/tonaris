use super::*;
use crate::{backend::DemoBackend, navigation::Inbox};
use anyhow::Context as _;
use gpui_kit::{TestAppContext, size, test::TestWindowExt as _};

#[gpui_kit::test]
fn desktop_tree_and_input(cx: &mut TestAppContext) {
    let result = exercise_tree(cx);
    assert!(result.is_ok(), "{result:?}");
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
    nav.open("trash".into());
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
    let inbox = crate::backend::inbox(api).await;
    anyhow::ensure!(inbox.shared.is_some(), "missing shared outline");
    let data = Library {
        copy: session.snapshot(),
        name: user.name.clone(),
        creator: user.creator,
        inbox: Some(Arc::new(inbox)),
        demo: None,
        offline: false,
    };
    let device = check_routes(data)?;
    let saved = device.clone();
    session.local(move |s| s.remember(&saved)).await?;
    session.stop().await;
    let copy = Store::open(paths, None)?.snapshot();
    assert_eq!(copy.device, device);
    Ok(())
}
fn check_routes(data: Library) -> anyhow::Result<Device> {
    let dispatcher = gpui_kit::TestDispatcher::new(0);
    let scheduler = dispatcher.scheduler().clone();
    let mut cx = TestAppContext::build(dispatcher, None);
    cx.update(crate::init)?;
    let mut entity = None;
    let (actions, _) = mpsc::unbounded_channel();
    let window = cx.open_window(size(px(960.), px(680.)), |w, cx| {
        let shell = cx.new(|cx| Workspace::new(data, actions, w, cx));
        entity = Some(shell.clone());
        gpui_kit::base::Root::new(shell, w, cx)
    });
    let shell = entity.context("shell")?;
    cx.run_until_parked();
    let device = cx.update_window(window.into(), |_, w, cx| {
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
    })?;
    drop(shell);
    cx.run_until_parked();
    cx.update(|app| {
        app.background_executor().forbid_parking();
        app.quit();
    });
    cx.run_until_parked();
    drop(cx);
    scheduler.end_test();
    Ok(device)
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
            copy,
            name: "Robin".into(),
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
        v.form.fill(w, cx);
        v.catalog.items.remove(id);
        v.nav.reconcile(&v.catalog);
        v.add(w, cx);
    });
}
