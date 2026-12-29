use crate::workspace::{
    Dialog,
    tests::{demo_window_at, take_edits},
};
use anyhow::Context as _;
use gpui_kit::{AppContext as _, TestAppContext, test::TestWindowExt as _};
use serde_json::{json, to_value};

const SELECT: &str = if cfg!(target_os = "macos") {
    "cmd-a"
} else {
    "ctrl-a"
};

#[gpui_kit::test]
fn album_focus(cx: &mut TestAppContext) {
    let result = focus(cx);
    assert!(result.is_ok(), "{result:?}");
}
fn focus(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut events) = demo_window_at(cx, false, 1280., 1050.)?;
    cx.update_window(window, |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.press("home", cx);
        w.press("enter", cx);
        w.render_frame(cx);
        assert!(w.find_all("edit-title").is_empty());
        w.press("e", cx);
        w.render_frame(cx);
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("edit-title", cx);
        w.press(SELECT, cx);
        w.input("Before midnight", cx);
        w.render_frame(cx);
        assert_eq!(w.find_all("edit-title")[0].value(), Some("Before midnight"));
    })?;
    cx.run_until_parked();
    assert!(take_edits(&mut events).is_err());
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("edit-artistCredit", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).inspector.editor.as_ref().is_some_and(|e| {
            gpui_kit::Focusable::focus_handle(e.fields["artistCredit"].read(cx), cx).is_focused(w)
        }));
    })?;
    cx.run_until_parked();
    let update = to_value(take_edits(&mut events).context("blur")?)?;
    assert_eq!(update[0]["base"], json!({"title":"Blue Hour Sessions"}));
    assert_eq!(update[0]["args"]["title"], "Before midnight");
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("edit-title", cx);
        w.press(SELECT, cx);
        w.input("After midnight", cx);
        w.press("enter", cx);
    })?;
    cx.run_until_parked();
    let update = to_value(take_edits(&mut events).context("enter")?)?;
    assert_eq!(update[0]["base"], json!({"title":"Before midnight"}));
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("description", cx);
        w.input("Line one", cx);
        w.press("enter", cx);
        w.input("Line two", cx);
    })?;
    cx.run_until_parked();
    assert!(take_edits(&mut events).is_err());
    cx.update_window(window, |_, w, cx| {
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-enter"
            } else {
                "ctrl-enter"
            },
            cx,
        );
        w.click("Next album", cx);
        w.render_frame(cx);
        assert_eq!(w.find_all("edit-title")[0].value(), Some("Saltwater Radio"));
        w.click("Close panel", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).nav.current.selection.is_none());
        assert!(w.find_all("edit-title").is_empty());
    })?;
    cx.run_until_parked();
    let update = to_value(take_edits(&mut events).context("description")?)?;
    assert_eq!(update[0]["name"], "album.describe");
    assert_eq!(update[0]["args"]["description"], "Line one\nLine two");
    assert!(take_edits(&mut events).is_err());
    Ok(())
}

#[gpui_kit::test]
fn album_links_and_lists(cx: &mut TestAppContext) {
    let result = relations(cx);
    assert!(result.is_ok(), "{result:?}");
}
fn relations(cx: &mut TestAppContext) -> anyhow::Result<()> {
    let (shell, window, mut events) = demo_window_at(cx, false, 960., 680.)?;
    cx.update_window(window, |_, w, _| w.activate_window())?;
    cx.run_until_parked();
    let link = "https://tidal.com/album/123";
    cx.update_window(window, |_, w, cx| {
        w.press("home", cx);
        w.press("enter", cx);
        w.press("e", cx);
        w.render_frame(cx);
        shell.update(cx, |v, cx| {
            assert!(v.paste_album_links(&format!("{link}\n{link}"), w, cx));
        });
        assert!(take_edits(&mut events).is_err());
        shell.update(cx, |v, cx| assert!(v.paste_album_links(link, w, cx)));
        w.render_frame(cx);
        assert_eq!(w.find_all("remove-tidal").len(), 1);
        w.press("l", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog == Some(Dialog::Destinations));
        w.input("Jazz", cx);
    })?;
    cx.run_until_parked();
    let update = to_value(take_edits(&mut events).context("paste")?)?;
    assert_eq!(update[0]["name"], "link.set");
    assert_eq!(update[0]["args"]["service"], "tidal");
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find_all("edit-filter")[0].value(), Some("Jazz"));
        w.press("down", cx);
        w.press("enter", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).dialog.is_none());
    })?;
    let add = to_value(take_edits(&mut events).context("list add")?)?;
    assert_eq!(add[0]["name"], "membership.add");
    let list = add[0]["args"]["listId"].as_str().context("list")?;
    cx.update_window(window, |_, w, cx| {
        shell.read(cx).inspector.scroll.scroll_to_bottom();
        w.render_frame(cx);
        w.click(format!("unlist-{list}"), cx);
    })?;
    let remove = to_value(take_edits(&mut events).context("list remove")?)?;
    assert_eq!(remove[0]["name"], "membership.remove");
    assert_eq!(remove[0]["args"], add[0]["args"]);
    Ok(())
}
