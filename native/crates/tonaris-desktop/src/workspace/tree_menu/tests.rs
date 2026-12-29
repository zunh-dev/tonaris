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
