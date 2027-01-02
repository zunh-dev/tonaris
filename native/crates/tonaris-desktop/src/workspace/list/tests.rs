use super::super::tests::{demo_window, demo_window_at, take_edits};
use super::*;
use anyhow::Context as _;
use gpui_cn::SliderEvent;
use gpui_kit::{TestAppContext, test::TestWindowExt as _};

#[gpui_kit::test]
fn list_panel_edit(cx: &mut TestAppContext) {
    let result = edit_list(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn edit_list(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut rx) = demo_window(cx, false)?;
    // GPUI only delivers focus changes to the active window.
    cx.update_window(window, |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        assert!(w.is_window_active());
        w.render_frame(cx);
        assert!(w.find_all("list-name").is_empty());
        w.press("e", cx);
        w.render_frame(cx);
        for id in [
            "list-name",
            "list-description",
            "List actions",
            "Auto",
            "Decades",
            "decade-chart",
        ] {
            assert_eq!(w.find_all(id).len(), 1, "{id}");
        }
        for id in [
            "Edit header",
            "Edit list details",
            "missing-details",
            "Share list",
        ] {
            assert!(w.find_all(id).is_empty(), "{id}");
        }
        w.click("List actions", cx);
        w.render_frame(cx);
        w.press("down", cx);
        w.press("enter", cx);
        w.render_frame(cx);
        let list = shell
            .read(cx)
            .inspector
            .list
            .as_ref()
            .context("list after Rename")?;
        assert!(list.focused(w, cx) == Some(Field::Name), "Name focused");
        w.input("Evening music", cx);
        assert_eq!(
            shell
                .read(cx)
                .inspector
                .list
                .as_ref()
                .context("typed")?
                .text(Field::Name, cx),
            "Evening music"
        );
        Ok(())
    })??;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.press("tab", cx);
        assert!(
            shell
                .read(cx)
                .inspector
                .list
                .as_ref()
                .is_some_and(|s| s.focused(w, cx) != Some(Field::Name)),
            "Tab moved"
        );
    })?;
    cx.run_until_parked();
    let changes = serde_json::to_value(take_edits(&mut rx).context("after Tab")?)?;
    assert_eq!(changes[0]["name"], "container.rename");
    assert_eq!(changes[0]["args"]["name"], "Evening music");
    assert_eq!(changes[0]["base"], json!({"name":"Late night"}));
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        w.click("Expand description", cx);
        w.render_frame(cx);
        assert!(
            shell
                .read(cx)
                .inspector
                .list
                .as_ref()
                .context("fields")?
                .expanded
        );
        let fields = shell.read(cx).inspector.list.as_ref().context("fields")?;
        let description = fields.description.clone();
        description.update(cx, |v, cx| v.set_value("Short note", w, cx));
        shell.update(cx, |v, cx| v.toggle_edit(w, cx));
        w.render_frame(cx);
        assert!(!shell.read(cx).device.editing);
        Ok(())
    })??;
    let changes = serde_json::to_value(take_edits(&mut rx)?)?;
    assert_eq!(changes[0]["name"], "container.describe");
    assert_eq!(changes[0]["args"]["description"], "Short note");
    assert_eq!(changes.as_array().map(Vec::len), Some(1));
    Ok(())
}

#[gpui_kit::test]
fn list_panel_header(cx: &mut TestAppContext) {
    let result = change_header(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn change_header(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut rx) = demo_window_at(cx, false, 1728., 1080.)?;
    let id = cx.update_window(window, |_, w, cx| -> anyhow::Result<_> {
        w.render_frame(cx);
        w.press("e", cx);
        w.render_frame(cx);
        let p = shell.read(cx).page.as_ref().context("list")?.clone();
        let id = p.candidates[1].clone();
        let key = format!("header-{id}");
        w.click(key.clone(), cx);
        w.render_frame(cx);
        assert_eq!(w.find_all(key)[0].selected(), Some(true));
        w.click("Decades", cx);
        w.render_frame(cx);
        assert!(w.find_all("decade-chart").is_empty());
        assert_eq!(w.find_all("Decades")[0].expanded(), Some(false));
        w.click("Decades", cx);
        w.render_frame(cx);
        w.click("decade-1990", cx);
        assert_eq!(shell.read(cx).cursor_id.as_ref(), p.order.get(2));
        Ok(id)
    })??;
    let changes = serde_json::to_value(take_edits(&mut rx)?)?;
    assert_eq!(changes[0]["name"], "view.set");
    assert_eq!(changes[0]["args"]["headerAlbumId"], id);
    assert!(changes[0]["args"].get("layout").is_none());
    let crop = cx
        .update(|cx| {
            shell
                .read(cx)
                .inspector
                .list
                .as_ref()
                .map(|l| l.covers.crop.clone())
        })
        .context("crop")?;
    cx.update(|cx| crop.update(cx, |_, cx| cx.emit(SliderEvent::Change(72_f32.into()))));
    cx.run_until_parked();
    assert!(take_edits(&mut rx).is_err());
    cx.update(|cx| -> anyhow::Result<()> {
        let v = shell.read(cx);
        assert_eq!(
            v.header_preview(v.page.as_ref().context("preview")?)["headerPosition"],
            72
        );
        crop.update(cx, |_, cx| cx.emit(SliderEvent::Release(72_f32.into())));
        Ok(())
    })?;
    cx.run_until_parked();
    let changes = serde_json::to_value(take_edits(&mut rx)?)?;
    assert_eq!(changes[0]["args"]["headerPosition"], 72);
    assert_eq!(changes[0]["base"], json!({"headerPosition":null}));
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("Auto", cx);
    })?;
    let changes = serde_json::to_value(take_edits(&mut rx)?)?;
    assert_eq!(
        changes[0]["base"],
        json!({"headerPosition":72,"headerAlbumId":id})
    );
    assert!(changes[0]["args"]["headerPosition"].is_null());
    Ok(())
}

#[gpui_kit::test]
fn list_panel_compact(cx: &mut TestAppContext) {
    let result = compact(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn compact(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut rx) = demo_window_at(cx, true, 960., 680.)?;
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        w.press("e", cx);
        shell.update(cx, |v, cx| v.toggle_panel(false, w, cx));
        w.render_frame(cx);
        let field = shell
            .read(cx)
            .inspector
            .list
            .as_ref()
            .context("list")?
            .name
            .clone();
        field.update(cx, |v, cx| v.set_value("", w, cx));
        w.click("Close panel", cx);
        w.render_frame(cx);
        let view = shell.read(cx);
        assert!(view.nav.current.panel);
        assert!(
            view.inspector
                .list
                .as_ref()
                .context("list")?
                .error
                .is_some()
        );
        assert!(view.has_drafts(cx));
        w.press("escape", cx);
        w.render_frame(cx);
        assert_eq!(field.read(cx).value().as_ref(), "Late night");
        w.click("Close panel", cx);
        w.render_frame(cx);
        assert!(w.find_all("list-name").is_empty());
        Ok(())
    })??;
    assert!(take_edits(&mut rx).is_err());
    Ok(())
}

#[gpui_kit::test]
fn list_panel_removal(cx: &mut TestAppContext) {
    let result = removed_list(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn removed_list(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut rx) = demo_window(cx, false)?;
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        w.press("e", cx);
        w.render_frame(cx);
        shell.update(cx, |v, cx| -> anyhow::Result<()> {
            let fields = v.inspector.list.as_ref().context("missing list")?;
            fields.set(Field::Description, "Unsent note".into(), w, cx);
            let mut catalog = std::mem::take(&mut v.catalog);
            catalog.items.remove(&v.nav.current.id);
            v.install(catalog, cx);
            assert!(v.inspector.list.is_none());
            assert_eq!(v.recovered, ["Unsent note"]);
            assert!(v.share_notice.is_some());
            Ok(())
        })
    })??;
    assert!(take_edits(&mut rx).is_err());
    Ok(())
}

#[gpui_kit::test]
fn list_panel_keyboard_covers(cx: &mut TestAppContext) {
    let result = keyboard_covers(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn keyboard_covers(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut rx) = demo_window_at(cx, true, 960., 680.)?;
    cx.update_window(window, |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        w.press("e", cx);
        shell.update(cx, |v, cx| v.toggle_panel(false, w, cx));
        w.render_frame(cx);
        let ids = shell
            .read(cx)
            .page
            .as_ref()
            .context("list")?
            .candidates
            .clone();
        w.click(format!("header-{}", ids[0]), cx);
        take_edits(&mut rx)?;
        for id in ids.iter().skip(1) {
            w.press("tab", cx);
            w.render_frame(cx);
            let targets = w.find_all(format!("header-{id}"));
            let tile = targets.first().context("cover")?;
            assert!(
                tile.visible() && tile.bounds().right() <= px(960.),
                "{tile:?}"
            );
        }
        w.press("enter", cx);
        let changes = serde_json::to_value(take_edits(&mut rx)?)?;
        assert_eq!(
            changes[0]["args"]["headerAlbumId"],
            *ids.last().context("cover")?
        );
        Ok(())
    })?
}

#[gpui_kit::test]
fn list_panel_remote_name(cx: &mut TestAppContext) {
    let result = remote_name(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn remote_name(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut rx) = demo_window(cx, false)?;
    cx.update_window(window, |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        w.press("e", cx);
        w.render_frame(cx);
        w.click("List actions", cx);
        w.render_frame(cx);
        w.click("Rename", cx);
        w.render_frame(cx);
        w.input("Mine", cx);
        shell.update(cx, |v, _| {
            v.catalog
                .items
                .get_mut(&v.nav.current.id)
                .context("item")
                .map(|item| item.name = "Theirs".into())
        })?;
        w.render_frame(cx);
        let list = shell.read(cx).inspector.list.as_ref().context("list")?;
        assert_eq!(list.text(Field::Name, cx), "Mine");
        list.name.clone().update(cx, |v, cx| v.select_all(w, cx));
        w.input("Late night", cx);
        w.press("tab", cx);
        Ok(())
    })??;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        let list = shell.read(cx).inspector.list.as_ref().context("list")?;
        assert_eq!(list.text(Field::Name, cx), "Theirs");
        assert_eq!(list.base["name"], "Theirs");
        assert!(take_edits(&mut rx).is_err());
        Ok(())
    })?
}

#[gpui_kit::test]
fn list_panel_permissions(cx: &mut TestAppContext) {
    let result = shared_list(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn shared_list(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use crate::{active_share::SharedCopy, sleeves};
    use std::sync::Arc;
    use tonaris_sync::{Paths, Status, Store};

    let (shell, window, mut rx) = demo_window(cx, false)?;
    let mut library = cx.update(|cx| shell.read(cx).library.clone());
    let mut snapshot = json!(library.demo);
    let demo = library.demo.as_ref().context("shared list")?;
    let root = demo.root_id.clone();
    let album = demo.albums[1].id.clone();
    snapshot["fields"] = json!([]);
    snapshot["fieldValues"] = json!([]);
    let temp = tempfile::tempdir()?;
    let paths = Paths::at(temp.path(), temp.path(), "https://a.test", sleeves::OWNER)?;
    let mut store = Store::open(paths, Some(&root))?;
    let mut publish = |role: &str, cx: &mut TestAppContext| -> anyhow::Result<()> {
        snapshot["role"] = json!(role);
        store.shared(&serde_json::from_value(snapshot.clone())?)?;
        let mut copy = store.snapshot();
        Arc::make_mut(&mut copy).status = Status::Live;
        library.share = Some(SharedCopy {
            root: root.clone(),
            copy,
        });
        cx.update(|cx| shell.update(cx, |v, cx| v.receive(library.clone(), cx)));
        cx.run_until_parked();
        Ok(())
    };
    publish("edit", cx)?;
    cx.update_window(window, |_, w, cx| {
        shell.update(cx, |v, cx| v.go(&format!("shared/{root}/{root}"), w, cx));
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        shell.update(cx, |v, cx| v.toggle_edit(w, cx));
        w.render_frame(cx);
        w.click("List actions", cx);
        w.render_frame(cx);
        assert!(w.find_all("Delete list").is_empty());
        assert_eq!(w.find_all("Color and icon…").len(), 1);
        w.click("Rename", cx);
        w.render_frame(cx);
        w.input("Summer 2027", cx);
        shell.update(cx, |v, cx| assert!(v.finish_list(w, cx)));
        w.render_frame(cx);
        w.click(format!("header-{album}"), cx);
        w.render_frame(cx);
        let (target, edits) = std::iter::from_fn(|| rx.try_recv().ok())
            .find_map(|e| {
                if let Action::ForShare(r, e) = e
                    && let Action::Edit(edits) = *e
                {
                    Some((r, edits))
                } else {
                    None
                }
            })
            .context("share edit")?;
        assert_eq!(target, root);
        assert_eq!(json!(edits[0])["name"], "container.rename");
        assert_eq!(json!(edits[0])["args"]["id"], root);
        let personal = take_edits(&mut rx)?;
        assert_eq!(json!(personal[0])["name"], "view.set");
        assert_eq!(json!(personal[0])["args"]["headerAlbumId"], album);
        assert_eq!(json!(personal[0])["args"]["viewKey"], root);
        let field = shell
            .read(cx)
            .inspector
            .list
            .as_ref()
            .context("list")?
            .description
            .clone();
        field.update(cx, |v, cx| v.set_value("unsubmitted", w, cx));
        Ok(())
    })??;
    publish("view", cx)?;
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(shell.read(cx).recovered.iter().any(|s| s == "unsubmitted"));
        assert!(shell.read(cx).inspector.list.is_none());
        assert!(w.find_all("list-name").is_empty());
        assert!(w.find_all("List actions").is_empty());
    })?;
    Ok(())
}
