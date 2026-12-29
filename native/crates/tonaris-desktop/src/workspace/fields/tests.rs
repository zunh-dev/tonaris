use super::super::tests::take_edits;
use super::*;
use crate::{backend::DemoBackend, startup::Library};
use anyhow::{Context as _, Error};
use gpui_kit::{TestAppContext, size, test::TestWindowExt as _};
use tokio::sync::mpsc;

#[gpui_kit::test]
fn native_custom_fields(cx: &mut TestAppContext) {
    let result = exercise(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn exercise(cx: &mut TestAppContext) -> anyhow::Result<()> {
    cx.update(crate::init)?;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let demo = DemoBackend::open()?;
    let mut entity = None;
    let window = cx.open_window(size(px(1280.), px(800.)), |w, cx| {
        let shell = cx.new(|cx| Workspace::new(Library::demo(&demo), tx, w, cx));
        entity = Some(shell.clone());
        gpui_kit::base::Root::new(shell, w, cx)
    });
    let shell = entity.context("shell")?;
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| -> anyhow::Result<()> {
        w.render_frame(cx);
        let fields = shell.read(cx).fields.data.fields.clone();
        let album = shell.read(cx).page.as_ref().context("list")?.order[0].clone();
        assert_eq!(fields.len(), 6);
        w.press("e", cx);
        shell.update(cx, |v, cx| v.activate(&album, w, cx));
        w.render_frame(cx);
        if !w.find_all("Add field").is_empty() {
            shell
                .read(cx)
                .inspector
                .scroll
                .set_offset(gpui_kit::point(px(0.), px(-3000.)));
            w.render_frame(cx);
            w.click("Add field", cx);
            w.render_frame(cx);
        }
        for f in &fields {
            assert_eq!(w.find_all(format!("edit-field-{}", f.id)).len(), 1);
            // Start blank on an album with no fields.
            let empty = id().map_err(Error::msg)?;
            shell.update(cx, |v, cx| {
                v.field_form(f.clone(), Mode::Album(empty), None, w, cx);
            });
            w.render_frame(cx);
            let fill = |s: &str, w: &mut Window, cx: &mut App| {
                shell
                    .update(cx, |v, cx| {
                        v.active_field(0).map(|e| e.type_value(s, w, cx))
                    })
                    .context("entry")
            };
            let expected = match f.r#type {
                FieldType::YesNo => {
                    w.click("option-0-1", cx);
                    json!(false)
                }
                FieldType::SingleChoice => {
                    w.click("option-0-1", cx);
                    json!(f.options[1].id)
                }
                FieldType::MultipleChoice => {
                    w.click("option-0-1", cx);
                    w.render_frame(cx);
                    w.click("option-0-0", cx);
                    json!([f.options[0].id, f.options[1].id])
                }
                FieldType::Text | FieldType::Number | FieldType::Date => {
                    let (bad, good) = match f.r#type {
                        FieldType::Number => ("3x", "-4.25"),
                        FieldType::Date => ("2023-02-29", "2024-02-29"),
                        _ => ("", "A note"),
                    };
                    let long = "x".repeat(2001);
                    fill(if bad.is_empty() { &long } else { bad }, w, cx)?;
                    w.click("Save field", cx);
                    assert!(
                        shell
                            .read(cx)
                            .fields
                            .form
                            .as_ref()
                            .context("form")?
                            .error
                            .is_some()
                    );
                    fill(good, w, cx)?;
                    json!(good)
                }
                FieldType::Unknown(_) => anyhow::bail!("unexpected type"),
            };
            w.render_frame(cx);
            w.click("Save field", cx);
            w.render_frame(cx);
            let items = take_edits(&mut rx)?;
            assert_eq!(json!(items[0])["name"], "fieldValue.apply");
            assert_eq!(json!(items[1])["base"], json!({"value":null}));
            assert_eq!(json!(items[1])["args"]["value"], expected);
        }
        shell.update(cx, |v, cx| v.go("settings", w, cx));
        Ok(())
    })??;
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| settings(&shell, &mut rx, w, cx))??;
    Ok(())
}

fn settings(
    shell: &Entity<Workspace>,
    rx: &mut mpsc::UnboundedReceiver<Action>,
    w: &mut Window,
    cx: &mut App,
) -> anyhow::Result<()> {
    w.render_frame(cx);
    w.click("Custom fields", cx);
    w.render_frame(cx);
    w.click("New field", cx);
    w.render_frame(cx);
    w.click("Number", cx);
    let name = shell
        .read(cx)
        .fields
        .form
        .as_ref()
        .context("new")?
        .name
        .clone();
    name.update(cx, |v, cx| v.set_value("rating", w, cx));
    w.click("Save field", cx);
    assert!(
        shell
            .read(cx)
            .fields
            .form
            .as_ref()
            .context("duplicate")?
            .error
            .is_some()
    );
    name.update(cx, |v, cx| v.set_value("Price", w, cx));
    w.render_frame(cx);
    w.click("Save field", cx);
    assert_eq!(json!(take_edits(rx)?[0])["args"]["type"], "number");
    confirmations(shell, rx, w, cx)
}
fn confirmations(
    shell: &Entity<Workspace>,
    rx: &mut mpsc::UnboundedReceiver<Action>,
    w: &mut Window,
    cx: &mut App,
) -> anyhow::Result<()> {
    let field = shell
        .read(cx)
        .fields
        .data
        .fields
        .iter()
        .find(|f| f.name == "Rating")
        .context("Rating")?
        .clone();
    shell.update(cx, |v, cx| {
        v.field_form(field.clone(), Mode::Definition, None, w, cx);
    });
    w.render_frame(cx);
    assert!(w.find_all("Date").is_empty());
    assert!(
        shell
            .read(cx)
            .fields
            .count(&field.id)
            .context("usage")?
            .used()
    );
    w.press("escape", cx);
    shell.update(cx, |v, cx| {
        v.field_form(field.clone(), Mode::Destroy(None), None, w, cx);
    });
    w.render_frame(cx);
    assert!(
        shell
            .read(cx)
            .fields
            .form
            .as_ref()
            .context("confirm")?
            .scope
            .as_ref()
            .context("impact")?
            .counts
            .used()
    );
    assert!(
        shell
            .read(cx)
            .fields
            .form
            .as_ref()
            .context("safe")?
            .cancel
            .is_focused(w)
    );
    w.press("ctrl-enter", cx);
    assert!(take_edits(rx).is_err());
    w.click("Save field", cx);
    let envelope = json!(take_edits(rx)?[0]);
    assert_eq!(envelope["name"], "field.delete");
    assert_eq!(envelope["args"]["scopeHash"], "demo");
    let chosen = field
        .options
        .iter()
        .find(|o| {
            shell
                .read(cx)
                .fields
                .data
                .count(&field.id, Some(&o.id))
                .is_some_and(Counts::used)
        })
        .context("chosen")?;
    shell.update(cx, |v, cx| {
        v.field_form(
            field.clone(),
            Mode::Destroy(Some(chosen.id.clone())),
            None,
            w,
            cx,
        );
    });
    w.render_frame(cx);
    w.click("Save field", cx);
    let envelope = json!(take_edits(rx)?[0]);
    assert_eq!(envelope["name"], "field.removeOption");
    assert_eq!(envelope["args"]["scopeHash"], "demo");
    Ok(())
}
#[test]
fn trash_keeps_applied_empty_and_loses_the_deleted_definition() -> anyhow::Result<()> {
    use crate::sleeves;
    let mut demo =
        tonaris_sync::Sample::new(sleeves::OWNER, include_bytes!("../../../assets/owned.json"))?;
    let before = demo.snapshot()?;
    let fields = Definitions::read(&before, true, &[])?;
    let f = fields
        .fields
        .iter()
        .find(|f| f.name == "Rating")
        .context("Rating")?;
    let rows = before.all("fieldValue")?;
    let row = rows
        .iter()
        .find(|r| r["fieldId"] == f.id && !r["value"].is_null())
        .context("chosen")?;
    let album = &row["albumId"];
    let key = format!("{}:{}", album.as_str().context("album")?, f.id);
    let add = |name, args| command(name, args).map_err(Error::msg);
    let unit = id().map_err(Error::msg)?;
    let delete = add("album.delete", json!({"id":album,"unitId":unit}))?;
    let restore = add("trash.recover", json!({"unitId":unit}))?;
    demo.edit(&[
        delete.clone(),
        add(
            "field.removeOption",
            json!({"fieldId":f.id,"optionId":row["value"],"scopeHash":"demo"}),
        )?,
    ])?;
    let copy = demo.snapshot()?;
    let usage = Definitions::read(&copy, true, &[])?
        .count(&f.id, None)
        .context("usage")?;
    assert_eq!(usage.in_trash, 1);
    demo.edit(std::slice::from_ref(&restore))?;
    let applied = demo
        .snapshot()?
        .record::<Value>("fieldValue", &key)?
        .context("restored")?;
    assert_eq!(display(f, applied.get("value")), "Empty");
    demo.edit(&[
        delete,
        add("field.delete", json!({"id":f.id,"scopeHash":"demo"}))?,
        restore,
    ])?;
    assert!(
        demo.snapshot()?
            .record::<Value>("fieldValue", &key)?
            .is_none()
    );
    assert_eq!(display(f, None), "Unused");
    Ok(())
}
#[gpui_kit::test]
fn shared_album_fields(cx: &mut TestAppContext) {
    let result = shared(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn shared(cx: &mut TestAppContext) -> anyhow::Result<()> {
    use crate::{active_share::SharedCopy, sleeves};
    use std::sync::Arc;
    use tonaris_sync::{Paths, Status, Store};
    cx.update(crate::init)?;
    let (tx, mut rx) = mpsc::unbounded_channel();
    let demo = DemoBackend::open()?;
    let mut library = Library::demo(&demo);
    let mut snapshot = json!(demo.shared);
    let root = demo.shared.root_id.clone();
    let field = id().map_err(Error::msg)?;
    let album = demo.shared.albums[0].id.clone();
    snapshot["role"] = json!("edit");
    snapshot["fields"] = json!([{"id":field,"name":"Shared opinion","type":"yes_no","options":[]}]);
    snapshot["fieldValues"] = json!([{"fieldId":field,"albumId":album,"value":false}]);
    let temp = tempfile::tempdir()?;
    let paths = Paths::at(temp.path(), temp.path(), "https://a.test", sleeves::OWNER)?;
    let mut store = Store::open(paths, Some(&root))?;
    store.shared(&serde_json::from_value(snapshot.clone())?)?;
    let exposed = |store: &Store| {
        let mut copy = store.snapshot();
        Arc::make_mut(&mut copy).status = Status::Live;
        Some(SharedCopy {
            root: root.clone(),
            copy,
        })
    };
    library.share = exposed(&store);
    let mut entity = None;
    let window = cx.open_window(size(px(1280.), px(800.)), |w, cx| {
        let shell = cx.new(|cx| Workspace::new(library.clone(), tx, w, cx));
        entity = Some(shell.clone());
        gpui_kit::base::Root::new(shell, w, cx)
    });
    let shell = entity.context("shell")?;
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        shell.update(cx, |v, cx| v.go(&format!("shared/{root}/{root}"), w, cx));
    })?;
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| -> anyhow::Result<()> {
        shell.update(cx, |v, cx| {
            v.toggle_edit(w, cx);
            v.activate(&album, w, cx);
        });
        w.render_frame(cx);
        let definitions = shell
            .read(cx)
            .visible_definitions()
            .context("shared fields")?;
        assert_eq!(definitions.fields.len(), 1);
        assert_eq!(definitions.fields[0].id, field);
        assert_eq!(w.find_all(format!("edit-field-{field}")).len(), 1);
        let owner = definitions.fields[0].clone();
        shell.update(cx, |v, cx| {
            v.field_form(owner, Mode::Album(album.clone()), None, w, cx);
        });
        w.render_frame(cx);
        w.click("option-0-0", cx);
        w.render_frame(cx);
        w.click("Save field", cx);
        let (target, edits) = std::iter::from_fn(|| rx.try_recv().ok())
            .find_map(|e| {
                if let Action::EditShare(r, e) = e {
                    Some((r, e))
                } else {
                    None
                }
            })
            .context("share queue")?;
        assert_eq!(root, target);
        assert_eq!(json!(edits[0])["base"]["value"], false);
        assert_eq!(json!(edits[0])["args"]["value"], true);
        check_editor(&shell, &root, &mut rx, w, cx)?;
        Ok(())
    })??;
    round_trip_draft(cx, window.into(), &shell, &root)?;
    snapshot["role"] = json!("view");
    snapshot["fields"] = json!([]);
    snapshot["fieldValues"] = json!([]);
    store.shared(&serde_json::from_value(snapshot)?)?;
    library.share = exposed(&store);
    cx.update(|cx| shell.update(cx, |v, cx| v.receive(library, cx)));
    cx.run_until_parked();
    cx.update_window(window.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(shell.read(cx).visible_definitions().is_none());
        assert!(
            shell
                .read(cx)
                .recovered
                .iter()
                .any(|s| s.contains("my-unsaved-text"))
        );
        assert!(shell.read(cx).share_notice.is_some());
        assert!(!shell.read(cx).can_add());
        assert!(w.find_all("Edit album").is_empty());
        assert!(w.find_all("Share").is_empty());
    })?;
    Ok(())
}

fn check_editor(
    shell: &Entity<Workspace>,
    root: &str,
    rx: &mut mpsc::UnboundedReceiver<Action>,
    w: &mut Window,
    cx: &mut App,
) -> anyhow::Result<()> {
    use super::super::organize::Mode as Manage;
    assert!(shell.read(cx).can_add());
    w.render_frame(cx);
    assert!(w.find_all("Share").is_empty());
    shell.update(cx, |v, cx| v.start_editor(None, w, cx));
    shell.update(cx, |v, cx| -> anyhow::Result<()> {
        v.inspector.editor.as_ref().context("shared editor")?.set(
            "title",
            "Editor title".into(),
            w,
            cx,
        );
        Ok(())
    })?;
    shell.update(cx, |v, cx| {
        assert!(v.save_editor(w, cx));
    });
    let next = std::iter::from_fn(|| rx.try_recv().ok())
        .find_map(|e| {
            if let Action::ForShare(r, op) = e {
                Some((r, op))
            } else {
                None
            }
        })
        .context("edit routed to share")?;
    assert_eq!(next.0, root);
    let Action::Edit(edits) = *next.1 else {
        anyhow::bail!("missing edit")
    };
    assert_eq!(json!(edits[0])["args"]["title"], "Editor title");
    shell.update(cx, |v, cx| {
        v.manage(root, Manage::Remove, None, w, cx);
        assert!(v.dialog.is_none());
        v.manage(root, Manage::Edit, None, w, cx);
    });
    w.render_frame(cx);
    assert!(w.find_all("Move to").is_empty());
    assert!(w.find_all("Move to Trash").is_empty());
    shell.update(cx, |v, cx| v.close(w, cx));
    Ok(())
}

fn round_trip_draft(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    shell: &Entity<Workspace>,
    root: &str,
) -> anyhow::Result<()> {
    cx.update_window(window, |_, w, cx| {
        shell.update(cx, |v, cx| {
            v.pasted("https://example.com/my-unsaved-text", w, cx);
            v.close(w, cx);
            v.go("root", w, cx);
            assert!(v.has_drafts(cx));
            v.go(&format!("shared/{root}/{root}"), w, cx);
            v.open(super::super::Dialog::Add, w, cx);
            assert!(v.form.has_drafts(cx));
        });
    })?;
    cx.run_until_parked();

    Ok(())
}
