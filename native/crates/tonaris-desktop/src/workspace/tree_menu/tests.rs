use super::Command;
use crate::workspace::tests::demo_window;
use gpui_kit::{AppContext as _, TestAppContext, point, px, test::TestWindowExt as _};
use std::time::Duration;

#[gpui_kit::test]
fn desktop_row_hover(cx: &mut TestAppContext) {
    let result = exercise_hover(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn exercise_hover(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, _events) = demo_window(cx, false)?;
    cx.update_window(window, |_, w, cx| {
        cx.set_reduce_motion(false);
        w.render_frame(cx);
        let id = shell.read(cx).nav.current.id.clone();
        let row = format!("location-{id}");
        w.hover(row.clone(), cx);
        w.render_frame(cx);
        w.click(format!("actions-{id}"), cx);
        w.render_frame(cx);
        assert!(shell.read(cx).row_menu.dropdown);
        w.press("escape", cx);
        w.render_frame(cx);
        w.right_click(row, cx);
        w.render_frame(cx);
        assert!(!shell.read(cx).row_menu.dropdown);
        w.hover("row-Color", cx);
        w.render_frame(cx);
        w.hover("row-Green", cx);
        w.render_frame(cx);

        // Coming back from the flyout must work on the very next frame.
        w.hover("row-Rename", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).row_menu.command == Some(Command::Rename));
        assert!(w.find_all("row-colors").is_empty());

        w.hover("row-Color", cx);
        w.render_frame(cx);
        w.hover("row-Icon…", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).row_menu.command == Some(Command::Icon));
        assert!(w.find_all("row-colors").is_empty());

        // Cross Icon diagonally on the way to a swatch.
        w.hover("row-Color", cx);
        w.render_frame(cx);
        let icon = w.find_all("row-Icon…")[0].bounds();
        w.simulate_mouse_move(point(icon.right() - px(16.), icon.center().y), cx);
        w.render_frame(cx);
        assert!(shell.read(cx).row_menu.command == Some(Command::Icon));
        assert_eq!(w.find_all("row-colors").len(), 1);
        w.hover("row-Green", cx);
        w.render_frame(cx);
    })?;
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(shell.read(cx).row_menu.command == Some(Command::Color));
        assert_eq!(w.find_all("row-colors").len(), 1);
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.find_all("row-colors").is_empty());
        assert_eq!(w.find_all("tree-actions").len(), 1);

        w.hover("row-Rename", cx);
        w.hover("row-Color", cx);
        w.render_frame(cx);
        let icon = w.find_all("row-Icon…")[0].bounds();
        w.simulate_mouse_move(point(icon.right() - px(16.), icon.center().y), cx);
        w.render_frame(cx);
        assert_eq!(w.find_all("row-colors").len(), 1);
    })?;
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(120));
    cx.update_window(window, |_, w, cx| {
        w.hover("row-Delete…", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).row_menu.command == Some(Command::Delete));
    })?;
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.find_all("row-colors").is_empty());
        assert!(shell.read(cx).row_menu.command == Some(Command::Delete));
    })?;
    Ok(())
}

#[gpui_kit::test]
fn owner_row_menu_works_while_viewing_share(cx: &mut TestAppContext) {
    let result = exercise_owner_from_share(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn exercise_owner_from_share(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use anyhow::Context as _;
    let (shell, window, mut events) = demo_window(cx, false)?;
    let (owned, shared) = cx.update_window(window, |_, w, cx| -> anyhow::Result<_> {
        w.render_frame(cx);
        let view = shell.read(cx);
        let owned = view.nav.current.id.clone();
        let shared = view
            .catalog
            .items
            .keys()
            .find(|id| id.starts_with("shared/"))
            .cloned()
            .context("demo share")?;
        shell.update(cx, |v, cx| v.go(&shared, w, cx));
        Ok((owned, shared))
    })??;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.id, shared);
        assert!(shell.read(cx).row_editable(&owned));
        w.right_click(format!("location-{owned}"), cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog == Some(crate::workspace::Dialog::Tree));
        w.hover("row-Color", cx);
        w.render_frame(cx);
        w.click("row-Green", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).nav.current.id, shared);
        let edits = crate::workspace::tests::take_edits(&mut events)?;
        assert_eq!(edits.len(), 1);
        assert_eq!(serde_json::json!(edits[0])["name"], "container.setColor");
        Ok(())
    })?
}

#[gpui_kit::test]
fn row_menu_closes_when_inspector_draft_is_invalid(cx: &mut TestAppContext) {
    let result = exercise_invalid_draft(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn exercise_invalid_draft(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use anyhow::Context as _;
    let (shell, window, _events) = demo_window(cx, false)?;
    cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        let owned = shell.read(cx).nav.current.id.clone();
        w.press("e", cx);
        w.render_frame(cx);
        w.press("enter", cx);
        w.render_frame(cx);
        shell.update(cx, |v, cx| -> anyhow::Result<()> {
            let edit = v.inspector.editor.as_ref().context("album editor")?;
            edit.set("title", String::new(), w, cx);
            Ok(())
        })?;
        w.right_click(format!("location-{owned}"), cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog == Some(crate::workspace::Dialog::Tree));
        w.click("row-Rename", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog.is_none());
        assert!(
            shell
                .read(cx)
                .inspector
                .editor
                .as_ref()
                .is_some_and(|e| e.error.is_some())
        );
        Ok(())
    })?
}
