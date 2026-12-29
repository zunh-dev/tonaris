use super::{Dialog, Workspace, settings::Area, tests::demo_window_at};
use gpui_kit::prelude::*;
use gpui_kit::{TestAppContext, px, test::TestWindowExt as _};
use std::sync::Arc;

fn deep_path(v: &mut Workspace) {
    let current = v.nav.current.id.clone();
    let mut parent = String::from("root");
    for id in ["Jazz", "Free", "The New Texturalists"] {
        let mut item = v.catalog.items["root"].clone();
        item.id = id.to_owned();
        item.name = id.to_owned();
        item.parent = Some(parent);
        item.children.clear();
        v.catalog.items.insert(id.into(), item);
        parent = id.to_owned();
    }
    if let Some(item) = v.catalog.items.get_mut(&current) {
        item.name = "Ikue Mori".into();
        item.parent = Some(parent);
    }
}

#[gpui_kit::test]
fn desktop_chrome_path(cx: &mut TestAppContext) {
    let result = path(cx);
    assert!(result.is_ok(), "{result:?}");
}
fn path(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, _events) = demo_window_at(cx, false, 1728., 1080.)?;
    cx.update_window(window, |_, w, cx| {
        shell.update(cx, |v, cx| {
            deep_path(v);
            v.library.demo = None;
            Arc::make_mut(&mut v.library.copy).status = tonaris_sync::Status::Live;
            cx.notify();
        });
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.find_all("Sync status").is_empty());
        assert!(w.find_all("Show path").is_empty());
        for id in ["root", "Jazz", "Free", "The New Texturalists"] {
            assert!(w.find_all(format!("crumb-{id}"))[0].visible());
        }
        assert_eq!(
            w.find_all("path")[0].label(),
            Some("Collection / Jazz / Free / The New Texturalists / Ikue Mori")
        );
        shell.update(cx, |v, cx| {
            if let Some(item) = v.catalog.items.get_mut("Free") {
                item.name = "Very long folder ".repeat(32);
            }
            v.library.offline = true;
            cx.notify();
        });
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(
            w.find_all("Sync status")[0]
                .label()
                .is_some_and(|s| s.contains("Offline"))
        );
        assert!(w.find_all("crumb-Free").is_empty());
        assert!(w.find_all("crumb-The New Texturalists")[0].visible());
        w.click("Show path", cx);
        w.render_frame(cx);
        assert!(w.find_all("path-Free")[0].visible());
        w.press("escape", cx);
        w.render_frame(cx);
        w.click("crumb-root", cx);
        assert_eq!(shell.read(cx).nav.current.id, "root");
    })?;
    Ok(())
}

#[gpui_kit::test]
fn desktop_chrome_menus(cx: &mut TestAppContext) {
    let result = menus(cx);
    assert!(result.is_ok(), "{result:?}");
}
fn menus(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, _events) = demo_window_at(cx, false, 960., 680.)?;
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("Display", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog == Some(Dialog::Display));
        assert!(w.find_all("display-Gatefold")[0].bounds().right() <= px(960.));
        assert!(w.find_all("Year")[0].bounds().top() > w.find_all("Display")[0].bounds().bottom());
        w.click("account", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog.is_none());
        w.click("Sort", cx);
        w.render_frame(cx);
        assert!(w.find_all("Year")[0].bounds().top() > w.find_all("Sort")[0].bounds().bottom());
        w.press("escape", cx);
        w.render_frame(cx);
        w.click("account", cx);
        w.render_frame(cx);
        assert!(w.find_all("Admin").is_empty());
        assert_eq!(w.find_all("account")[0].expanded(), Some(true));
        let settings = w.find_all("Open settings")[0].bounds();
        assert!(settings.top() > w.find_all("account")[0].bounds().bottom());
        assert_eq!(settings.left(), w.find_all("Terms")[0].bounds().left());
        w.click("Keyboard shortcuts", cx);
        w.render_frame(cx);
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog == Some(Dialog::Account));
        assert!(shell.read(cx).shortcut_focus.is_focused(w));
        w.press("up", cx);
        w.render_frame(cx);
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).settings.area, Some(Area::Preferences));
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find_all("Display").is_empty());
        assert_eq!(
            w.find_all("Preferences")[0].role(),
            Some(gpui_kit::Role::Tab)
        );
        let grid = w.find_all("layout-Grid")[0].bounds();
        let rows = w.find_all("layout-Rows")[0].bounds();
        assert_eq!(grid.top(), rows.top());
        assert!((f32::from(grid.size.width) - f32::from(rows.size.width)).abs() <= 1.);
        w.click("Profile", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).settings.area, Some(Area::Profile));
        w.press("left", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).settings.area, Some(Area::Preferences));
    })?;
    Ok(())
}

#[gpui_kit::test]
fn desktop_chrome_compact_sections(cx: &mut TestAppContext) {
    let result = sections(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn sections(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, _events) = demo_window_at(cx, false, 540., 560.)?;
    cx.update_window(window, |_, w, cx| {
        shell.update(cx, |v, cx| {
            v.library.demo = None;
            v.library.offline = true;
            v.go("settings", w, cx);
        });
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find_all("Sync status")[0].visible());
        w.click("More actions", cx);
        w.render_frame(cx);
        w.click("Account", cx);
        w.render_frame(cx);
        w.click("Keyboard shortcuts", cx);
        w.render_frame(cx);
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).shortcut_focus.is_focused(w));
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).account_focus.is_focused(w));
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog.is_none());
        w.click("sections", cx);
        w.render_frame(cx);
        assert!(w.find_all("settings-tabs").is_empty());
        assert_eq!(w.find_all("Preferences")[0].selected(), Some(true));
        let trigger = w.find_all("sections")[0].bounds();
        let choice = w.find_all("Profile")[0].bounds();
        assert!((trigger.left()..trigger.right()).contains(&choice.left()));
        assert!(choice.top() > trigger.bottom());
        w.click("Profile", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog.is_none());
        assert_eq!(shell.read(cx).settings.area, Some(Area::Profile));
        w.press("ctrl-1", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).settings.area, Some(Area::Preferences));
    })?;
    Ok(())
}

#[gpui_kit::test]
fn desktop_chrome_keyboard(cx: &mut TestAppContext) {
    let result = keyboard(cx);
    assert!(result.is_ok(), "{result:?}");
}
fn keyboard(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut rx) = demo_window_at(cx, false, 540., 480.)?;
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("Sort", cx);
        w.render_frame(cx);
        w.press("shift-tab", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(
            w.find_all("Save as my default")[0].visible(),
            "footer must be in view"
        );
        w.press("escape", cx);
        w.render_frame(cx);
        w.press("v", cx);
        w.render_frame(cx);
        w.press("tab", cx);
        w.render_frame(cx);
        w.press("right", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog == Some(Dialog::Display));
        w.press("escape", cx);
        shell.update(cx, |v, cx| v.go("settings", w, cx));
    })?;
    let edits = super::tests::take_edits(&mut rx)?;
    assert_eq!(serde_json::json!(edits[0])["args"]["sortMode"], "name");
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("listSortMode-Year", cx);
        // Direction, grouping, layout, folder sort, folder layout, links.
        for _ in 0..6 {
            w.press("tab", cx);
            w.render_frame(cx);
            w.render_frame(cx);
        }
        assert!(w.find_all("linkTarget-App")[0].visible());
        assert!(shell.read(cx).scroll.offset().y < px(0.));
        w.press("end", cx);
        w.render_frame(cx);
    })?;
    let edits = super::tests::take_edits(&mut rx)?;
    assert_eq!(serde_json::json!(edits[0])["args"]["linkTarget"], "app");
    Ok(())
}
