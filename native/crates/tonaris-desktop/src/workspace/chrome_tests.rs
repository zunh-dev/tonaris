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

#[gpui_kit::test]
fn desktop_chrome_toggle_panel(cx: &mut TestAppContext) {
    let result = toggle_panel(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn toggle_panel(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use anyhow::Context as _;
    let (shell, window, mut rx) = demo_window_at(cx, false, 1280., 800.)?;
    cx.update_window(window, |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    let first = cx.update_window(window, |_, w, cx| -> anyhow::Result<String> {
        w.render_frame(cx);
        // View mode on a wide editable list starts docked with no Close button.
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        assert_eq!(w.find("Toggle panel").expanded(), Some(true));
        assert!(w.find_all("Close panel").is_empty());
        assert_eq!(w.find_all("Decades").len(), 1);

        // Toggle panel hides and reopens the docked List panel in View mode.
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        assert!(shell.read(cx).device.panel_hidden);
        assert_eq!(w.find("Toggle panel").expanded(), Some(false));
        assert!(w.find_all("Decades").is_empty());
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        assert!(!shell.read(cx).device.panel_hidden);
        assert_eq!(w.find("Toggle panel").expanded(), Some(true));
        assert_eq!(w.find_all("Decades").len(), 1);

        // Edit mode with an open album: Toggle panel collapses the entire panel.
        let first = shell.read(cx).page.as_ref().context("list page")?.order[0].clone();
        w.press("e", cx);
        w.render_frame(cx);
        shell.update(cx, |v, cx| v.activate(&first, w, cx));
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.selection.as_ref(), Some(&first));
        assert_eq!(w.find_all("edit-title").len(), 1);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        assert!(shell.read(cx).device.panel_hidden);
        assert!(shell.read(cx).nav.current.selection.is_none());
        assert!(w.find_all("edit-title").is_empty());
        assert!(w.find_all("list-name").is_empty());

        // Reopening restores the docked List panel in Edit mode.
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        assert!(!shell.read(cx).device.panel_hidden);
        assert_eq!(w.find_all("list-name").len(), 1);
        Ok(first)
    })??;
    toggle_panel_dismiss(&shell, window, &first, cx)?;
    toggle_panel_drafts(&shell, window, &first, &mut rx, cx)?;
    toggle_panel_scopes(cx)?;
    toggle_panel_restore(cx)
}

fn toggle_panel_dismiss(
    shell: &gpui_kit::Entity<Workspace>,
    window: gpui_kit::AnyWindowHandle,
    first: &str,
    cx: &mut TestAppContext,
) -> anyhow::Result<()> {
    cx.update_window(window, |_, w, cx| {
        // Close panel (X) and Esc return to the docked List without hiding the column.
        shell.update(cx, |v, cx| v.activate(first, w, cx));
        w.render_frame(cx);
        w.click("Close panel", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).nav.current.selection.is_none());
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        assert!(!shell.read(cx).device.panel_hidden);
        shell.update(cx, |v, cx| v.activate(first, w, cx));
        w.render_frame(cx);
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).nav.current.selection.is_none());
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);

        // When hidden, opening an album shows it on demand and Close/Esc/Toggle dismiss it.
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        for dismiss in ["close", "escape", "toggle"] {
            shell.update(cx, |v, cx| v.activate(first, w, cx));
            w.render_frame(cx);
            assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
            assert_eq!(w.find_all("edit-title").len(), 1);
            match dismiss {
                "close" => w.click("Close panel", cx),
                "escape" => w.press("escape", cx),
                _ => w.click("Toggle panel", cx),
            }
            w.render_frame(cx);
            assert!(shell.read(cx).nav.current.selection.is_none());
            assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        }
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
    })
}

fn toggle_panel_drafts(
    shell: &gpui_kit::Entity<Workspace>,
    window: gpui_kit::AnyWindowHandle,
    first: &str,
    rx: &mut tokio::sync::mpsc::UnboundedReceiver<crate::startup::Action>,
    cx: &mut TestAppContext,
) -> anyhow::Result<()> {
    use anyhow::Context as _;
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        // Invalid drafts block Toggle panel and keep the error visible.
        let select_all = if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        };
        w.click("list-name", cx);
        w.press(select_all, cx);
        w.press("backspace", cx);
        w.render_frame(cx);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        assert!(!shell.read(cx).device.panel_hidden);
        w.press("escape", cx);
        w.render_frame(cx);

        shell.update(cx, |v, cx| v.activate(first, w, cx));
        w.render_frame(cx);
        shell
            .update(cx, |v, cx| {
                v.inspector
                    .editor
                    .as_ref()
                    .map(|e| e.set("title", String::new(), w, cx))
            })
            .context("album editor")?;
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        assert_eq!(shell.read(cx).nav.current.selection.as_deref(), Some(first));
        assert!(!shell.read(cx).device.panel_hidden);
        assert_eq!(
            shell
                .read(cx)
                .inspector
                .editor
                .as_ref()
                .and_then(|e| e.error.map(|(k, _)| k)),
            Some("title")
        );

        // Valid edits commit before Toggle panel hides the panel.
        shell
            .update(cx, |v, cx| {
                v.inspector
                    .editor
                    .as_ref()
                    .map(|e| e.set("title", "Renamed before hide".into(), w, cx))
            })
            .context("album editor")?;
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        assert!(shell.read(cx).device.panel_hidden);
        assert!(shell.read(cx).nav.current.selection.is_none());

        // Toolbar Share appears while the docked List panel is hidden on an owned list.
        shell.update(cx, |v, cx| {
            v.library.demo = None;
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find_all("Share").len(), 1);
        assert!(w.find_all("Share list").is_empty());
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert!(w.find_all("Share").is_empty());
        assert_eq!(w.find_all("Share list").len(), 1);
        Ok(())
    })??;
    let mut actions = Vec::new();
    while let Ok(action) = rx.try_recv() {
        actions.push(action);
    }
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, crate::startup::Action::Remember(d) if d.panel_hidden))
    );
    let edit = actions
        .into_iter()
        .find_map(|a| {
            if let crate::startup::Action::Edit(items) = a {
                Some(items)
            } else {
                None
            }
        })
        .context("title edit")?;
    assert_eq!(
        serde_json::to_value(&edit[0])?["args"]["title"],
        "Renamed before hide"
    );
    Ok(())
}

fn toggle_panel_scopes(cx: &mut TestAppContext) -> anyhow::Result<()> {
    // Non-dockable views (Collection root and read-only shared lists) toggle independently.
    let (shell, window, _events) = demo_window_at(cx, false, 1280., 800.)?;
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).device.panel_hidden);
        shell.update(cx, |v, cx| v.go("root", w, cx));
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        assert_eq!(w.find_all("Close panel").len(), 1);
        assert!(shell.read(cx).device.panel_hidden);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        let shared = shell.read(cx).catalog.items["shared"].children[0].clone();
        shell.update(cx, |v, cx| v.go(&shared, w, cx));
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        assert_eq!(w.find_all("Close panel").len(), 1);
        w.click("Close panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
    })?;

    // Small window (< 760 px) toggles the overlay via More actions -> Toggle panel.
    let (shell, window, _events) = demo_window_at(cx, false, 680., 640.)?;
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(680.).panel, 0.);
        w.click("More actions", cx);
        w.render_frame(cx);
        w.click("Panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(680.).panel, 380.);
        assert!(!shell.read(cx).device.panel_hidden);
        w.click("Close panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(680.).panel, 0.);
    })?;
    Ok(())
}

fn toggle_panel_restore(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use crate::{backend::DemoBackend, startup::Library};
    use anyhow::Context as _;
    use gpui_kit::{AppContext as _, size};

    let demo = DemoBackend::open()?;
    let mut data = Library::demo(&demo);
    Arc::make_mut(&mut data.copy).device.panel_hidden = true;
    let (actions, _) = tokio::sync::mpsc::unbounded_channel();
    let mut entity = None;
    let window = cx.open_window(size(px(1280.), px(800.)), |w, cx| {
        let shell = cx.new(|cx| Workspace::new(data, actions, w, cx));
        entity = Some(shell.clone());
        gpui_kit::base::Root::new(shell, w, cx)
    });
    let shell = entity.context("shell")?;
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(shell.read(cx).device.panel_hidden);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert!(!shell.read(cx).device.panel_hidden);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
    })?;
    Ok(())
}

#[gpui_kit::test]
fn desktop_chrome_toggle_panel_motion(cx: &mut TestAppContext) {
    let result = toggle_panel_motion(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn toggle_panel_motion(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use super::motion;
    use anyhow::Context as _;
    use gpui_kit::AppContext as _;

    // Wide editable list slides out cleanly without flashing Close panel or List underneath Album.
    let (shell, window, _events) = demo_window_at(cx, false, 1280., 800.)?;
    cx.update_window(window, |_, w, cx| {
        cx.set_reduce_motion(false);
        w.render_frame(cx);
        assert_eq!(w.find_all("Decades").len(), 1);
        assert!(w.find_all("Close panel").is_empty());
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        assert!(w.find_all("Close panel").is_empty());
    })?;
    cx.executor().advance_clock(motion::PANEL / 2);
    cx.update_window(window, |_, w, cx| {
        w.simulate_next_frame(cx);
        w.render_frame(cx);
        assert_eq!(w.find_all("Decades").len(), 1);
        assert!(w.find_all("Close panel").is_empty());
    })?;
    cx.executor().advance_clock(motion::PANEL);
    cx.update_window(window, |_, w, cx| {
        w.simulate_next_frame(cx);
        w.render_frame(cx);
        assert!(w.find_all("Decades").is_empty());
        assert_eq!(w.simulate_next_frame(cx), 0);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
    })?;
    cx.executor().advance_clock(motion::PANEL);
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.simulate_next_frame(cx);
        w.render_frame(cx);
        assert_eq!(w.simulate_next_frame(cx), 0);
        let first = shell.read(cx).page.as_ref().context("list page")?.order[0].clone();
        w.press("e", cx);
        shell.update(cx, |v, cx| v.activate(&first, w, cx));
        w.render_frame(cx);
        assert_eq!(w.find_all("edit-title").len(), 1);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(w.find_all("edit-title").len(), 1);
        assert!(w.find_all("list-name").is_empty());
        Ok(())
    })??;
    cx.executor().advance_clock(motion::PANEL);
    cx.update_window(window, |_, w, cx| {
        w.simulate_next_frame(cx);
        w.render_frame(cx);
        assert!(w.find_all("edit-title").is_empty());
        assert!(w.find_all("list-name").is_empty());
        assert_eq!(w.simulate_next_frame(cx), 0);
    })?;

    // Compact window toggles the overlay without mutating the docked preference.
    let (shell, window, _events) = demo_window_at(cx, false, 960., 680.)?;
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 0.);
        assert!(!shell.read(cx).device.panel_hidden);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 380.);
        assert!(!shell.read(cx).device.panel_hidden);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 0.);
        assert!(!shell.read(cx).device.panel_hidden);
    })?;
    Ok(())
}

#[gpui_kit::test]
fn desktop_chrome_toggle_panel_overlay_anchor(cx: &mut TestAppContext) {
    let result = toggle_panel_overlay_anchor(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn toggle_panel_overlay_anchor(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use anyhow::Context as _;
    for (width, height) in [(1100., 800.), (1280., 800.), (1728., 1080.)] {
        let (shell, window, _events) = demo_window_at(cx, false, width, height)?;
        cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
            w.render_frame(cx);
            w.press("e", cx);
            w.render_frame(cx);
            w.click("Toggle panel", cx);
            w.render_frame(cx);
            let layout = shell.read(cx).layout(width);
            assert_eq!(layout.panel, 0.);
            assert!(layout.overlay);
            let columns = shell.read(cx).columns;
            let fifth = shell.read(cx).page.as_ref().context("list page")?.order[4].clone();
            let sleeve = format!("sleeve-{fifth}");
            let before = w.find(sleeve.clone()).bounds();

            for dismiss in ["close", "escape"] {
                w.click(sleeve.clone(), cx);
                w.render_frame(cx);
                let open = shell.read(cx).layout(width);
                assert_eq!(open.panel, 380.);
                assert!(open.overlay);
                assert_eq!(shell.read(cx).columns, columns);
                assert_eq!(w.find(sleeve.clone()).bounds(), before);
                assert_eq!(w.find_all("edit-title").len(), 1);
                if dismiss == "close" {
                    w.click("Close panel", cx);
                } else {
                    w.press("escape", cx);
                }
                w.render_frame(cx);
                assert_eq!(shell.read(cx).layout(width).panel, 0.);
                assert_eq!(shell.read(cx).columns, columns);
                assert_eq!(w.find(sleeve.clone()).bounds(), before);
            }
            Ok(())
        })??;
    }
    Ok(())
}

#[gpui_kit::test]
fn desktop_chrome_toggle_panel_history(cx: &mut TestAppContext) {
    let result = toggle_panel_history(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn toggle_panel_history(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use anyhow::Context as _;
    let (shell, window, _events) = demo_window_at(cx, false, 1280., 800.)?;
    let (late_night, rainy, road_trips) =
        cx.update_window(window, |_, w, cx| -> anyhow::Result<_> {
            w.render_frame(cx);
            let v = shell.read(cx);
            let late_night = v.nav.current.id.clone();
            let find = |name: &str| {
                v.catalog
                    .items
                    .values()
                    .find(|i| i.name == name)
                    .map(|i| i.id.clone())
            };
            Ok((
                late_night,
                find("Rainy Sundays").context("Rainy Sundays")?,
                find("Road trips").context("Road trips")?,
            ))
        })??;
    cx.update_window(window, |_, w, cx| {
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        shell.update(cx, |v, cx| v.go(&rainy, w, cx));
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.id, rainy);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        assert!(shell.read(cx).device.panel_hidden);
        w.click("Back", cx);
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        // Going Back restores Late night's docked 380 px panel.
        assert_eq!(shell.read(cx).nav.current.id, late_night);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        // Hide then reopen Late night so device.panel_hidden is false, then go Forward.
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        assert!(!shell.read(cx).device.panel_hidden);
        w.click("Forward", cx);
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        // Going Forward restores Rainy Sundays's hidden 0 px panel.
        assert_eq!(shell.read(cx).nav.current.id, rainy);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        // New visits follow the device preference (currently false -> 380 px).
        shell.update(cx, |v, cx| v.go(&road_trips, w, cx));
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.id, road_trips);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).device.panel_hidden);
        shell.update(cx, |v, cx| v.go(&late_night, w, cx));
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.id, late_night);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
    })?;
    Ok(())
}

#[gpui_kit::test]
fn desktop_chrome_toggle_panel_focus(cx: &mut TestAppContext) {
    let result = toggle_panel_focus(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn toggle_panel_focus(cx: &mut TestAppContext) -> anyhow::Result<()> {
    // Compact overlay: F6 -> Shift+Tab x2 -> Enter opens, Esc restores focus to Toggle panel.
    let (shell, window, _events) = demo_window_at(cx, false, 960., 680.)?;
    cx.update_window(window, |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.press("f6", cx);
        w.press("shift-tab", cx);
        w.press("shift-tab", cx);
        assert!(shell.read(cx).panel_toggle.is_focused(w));
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 380.);
        assert!(shell.read(cx).panel_toggle.is_focused(w));
        w.press("escape", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 0.);
        assert!(shell.read(cx).panel_toggle.is_focused(w));
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 380.);
        assert!(shell.read(cx).nav.current.selection.is_none());
        // Closing via the panel Close button also restores focus to Toggle panel.
        w.click("Close panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 0.);
        assert!(shell.read(cx).panel_toggle.is_focused(w));
        // Pointer activation at 960 px also returns focus to Toggle panel on Esc.
        shell.update(cx, |v, cx| v.focus.focus(w, cx));
        w.render_frame(cx);
        assert!(!shell.read(cx).panel_toggle.is_focused(w));
        w.click("Toggle panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 380.);
        w.press("escape", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 0.);
        assert!(shell.read(cx).panel_toggle.is_focused(w));
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 380.);
        assert!(shell.read(cx).nav.current.selection.is_none());
    })?;

    // Wide dock: closing with Enter keeps focus on Toggle panel so next Enter reopens it.
    let (shell, window, _events) = demo_window_at(cx, false, 1280., 800.)?;
    cx.update_window(window, |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.press("f6", cx);
        w.press("shift-tab", cx);
        w.press("shift-tab", cx);
        assert!(shell.read(cx).panel_toggle.is_focused(w));
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
        assert!(shell.read(cx).panel_toggle.is_focused(w));
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(1280.).panel, 380.);
        assert!(shell.read(cx).nav.current.selection.is_none());
        assert!(shell.read(cx).panel_toggle.is_focused(w));
    })?;

    // Settings does not support the panel and hides the Toggle panel control.
    cx.update_window(window, |_, w, cx| {
        shell.update(cx, |v, cx| v.go("settings", w, cx));
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(!shell.read(cx).supports_panel());
        assert!(w.find_all("Toggle panel").is_empty());
        shell.update(cx, |v, cx| v.toggle_panel(false, w, cx));
        assert_eq!(shell.read(cx).layout(1280.).panel, 0.);
    })?;
    Ok(())
}

#[gpui_kit::test]
fn desktop_chrome_toggle_panel_resize_focus(cx: &mut TestAppContext) {
    let result = toggle_panel_resize_focus(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn toggle_panel_resize_focus(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use gpui_kit::size;

    // 960 -> 680 px: Toggle panel swaps to More actions without detaching focus.
    let (shell, window, _events) = demo_window_at(cx, false, 960., 680.)?;
    cx.update_window(window, |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.press("f6", cx);
        w.press("shift-tab", cx);
        w.press("shift-tab", cx);
        assert!(shell.read(cx).panel_toggle.is_focused(w));
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 380.);
    })?;
    cx.simulate_window_resize(window, size(px(680.), px(680.)));
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find_all("Toggle panel").is_empty());
        assert_eq!(w.find_all("More actions").len(), 1);
        w.press("escape", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(680.).panel, 0.);
        assert!(shell.read(cx).panel_toggle.is_focused(w));
        w.press("e", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).device.editing);
    })?;
    // Reopen at 960, resize to 680, dismiss with Close panel: workspace shortcuts stay active.
    cx.simulate_window_resize(window, size(px(960.), px(680.)));
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("Toggle panel", cx);
        w.render_frame(cx);
    })?;
    cx.simulate_window_resize(window, size(px(680.), px(680.)));
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("Close panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(680.).panel, 0.);
        assert!(shell.read(cx).panel_toggle.is_focused(w));
        w.press("e", cx);
        w.render_frame(cx);
        assert!(!shell.read(cx).device.editing);
    })?;

    // Reverse 680 -> 960 px after opening via More actions -> Panel.
    let (shell, window, _events) = demo_window_at(cx, false, 680., 680.)?;
    cx.update_window(window, |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        shell.update(cx, |v, cx| v.panel_toggle.focus(w, cx));
        w.render_frame(cx);
        w.press("enter", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog == Some(Dialog::More));
        w.click("Panel", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(680.).panel, 380.);
    })?;
    cx.simulate_window_resize(window, size(px(960.), px(680.)));
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find_all("Toggle panel").len(), 1);
        w.press("escape", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 0.);
        assert!(shell.read(cx).panel_toggle.is_focused(w));
        w.press("e", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).device.editing);
        w.press("enter", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).layout(960.).panel, 380.);
        assert!(shell.read(cx).nav.current.selection.is_none());
    })?;
    Ok(())
}
