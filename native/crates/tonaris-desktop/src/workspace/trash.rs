//! The server owns retention, release identity and which memberships can return.
use super::{
    Workspace,
    capture::{command, id},
    content::{note, units},
    organize::{Form, Mode, check_site, reason},
    toolbar::button,
};
use crate::{
    navigation::Catalog,
    startup::Action,
    style::{self, icon},
};
use gpui_kit::{
    App, Context, Div, Focusable as _, TestSupportExt as _, Window, div, prelude::*, px, rgb,
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use tonaris_sync::{
    Save, Stage,
    core::{
        tables::MAX_PURGE_UNITS,
        tree::Tree,
        wire::{Command, Mutation, TrashUnit, TrashUnitKind},
    },
};

pub(super) struct Filter {
    input: gpui_kit::Entity<gpui_cn::InputState>,
    query: String,
    visible: Vec<usize>,
}
impl Filter {
    pub fn new(w: &mut Window, cx: &mut Context<'_, Workspace>) -> Self {
        let input = cx.new(|cx| gpui_cn::InputState::new(w, cx).placeholder("Filter by name"));
        cx.subscribe(&input, |v, field, event: &gpui_cn::InputEvent, cx| {
            if matches!(event, gpui_cn::InputEvent::Change) {
                v.trash.query = tonaris_sync::core::normalize::latin_key(&field.read(cx).value());
                v.filter_trash();
                v.scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
                cx.notify();
            }
        })
        .detach();
        Self {
            input,
            query: String::new(),
            visible: Vec::new(),
        }
    }
    fn place(catalog: &Catalog, unit: &TrashUnit) -> String {
        if unit.kind == TrashUnitKind::Album {
            return "—".into();
        }
        let Some(id) = &unit.parent_id else {
            return "Collection".into();
        };
        if let Some(item) = catalog.items.get(id) {
            return item.name.clone();
        }
        catalog.trash_folders.get(id).map_or_else(
            || "A deleted folder".into(),
            |name| format!("{name} (in Trash)"),
        )
    }
}
pub(super) struct Operation {
    id: String,
    unit: String,
    stage: Stage,
    answer: Value,
    args: Value,
    kind: &'static str,
    count: usize,
}
pub(super) fn operations(saves: &[Save]) -> Vec<Operation> {
    saves
        .iter()
        .filter_map(|s| {
            let (kind, unit, count) = match &s.mutation.command {
                Command::TrashRecover(c) => ("Restore", c.args.unit_id.clone(), 1),
                Command::TrashPurge(c) => ("Purge", s.batch.clone(), c.args.unit_ids.len()),
                Command::AlbumDelete(c) => ("Delete", c.args.unit_id.clone(), 1),
                Command::ContainerDelete(c) => ("Delete", c.args.unit_id.clone(), 1),
                _ => return None,
            };
            Some(Operation {
                id: s.mutation.mutation_id.clone(),
                unit,
                stage: s.stage,
                answer: json!(s.outcome),
                args: if let Command::TrashRecover(c) = &s.mutation.command {
                    json!(c.args)
                } else {
                    Value::Null
                },
                kind,
                count,
            })
        })
        .collect()
}
pub(super) fn height(base: &Value) -> usize {
    let Some(rows) = base["members"].as_array() else {
        return 1;
    };
    let mut children = HashMap::<&str, Vec<&str>>::new();
    for row in rows {
        if let (Some(parent), Some(key)) = (row["parentId"].as_str(), row["id"].as_str()) {
            children.entry(parent).or_default().push(key);
        }
    }
    let mut stack = vec![(base["rootId"].as_str().unwrap_or_default(), 1)];
    let mut depth = 1;
    while let Some((id, d)) = stack.pop() {
        depth = depth.max(d);
        if let Some(items) = children.remove(id) {
            stack.extend(items.into_iter().map(|key| (key, d + 1)));
        }
    }
    depth
}
fn recovery(f: &Form, c: &Catalog, cx: &App) -> Result<Mutation, String> {
    if !c.trash.iter().any(|unit| unit.id == f.key) {
        return Err("This item is no longer in Trash.".into());
    }
    let mut args = json!({"unitId":f.key});
    if f.base["kind"] != "album" {
        let name = f.title(cx);
        let location = f
            .destination
            .as_deref()
            .ok_or("Choose a destination first.")?;
        check_site(c, location, height(&f.base))?;
        Tree::new(&c.owned)
            .check_name(f.parent(), &name, None)
            .map_err(|e| reason(&e))?;
        args["parentId"] = json!(f.parent());
        args["name"] = json!(name);
    }
    command("trash.recover", args)
}
fn purge(ids: &[String]) -> Result<Vec<Mutation>, String> {
    ids.chunks(MAX_PURGE_UNITS)
        .map(|items| command("trash.purge", json!({"unitIds":items})))
        .collect()
}
fn delete(key: &str, album: bool, unit: &str) -> Result<Mutation, String> {
    command(
        if album {
            "album.delete"
        } else {
            "container.delete"
        },
        json!({"id":key,"unitId":unit}),
    )
}
fn skipped(item: &Value, c: &Catalog) -> String {
    let title = item["title"].as_str().unwrap_or("Album");
    let artist = item["artist"].as_str().unwrap_or_default();
    let list = item["listName"].as_str().or_else(|| {
        item["listId"]
            .as_str()
            .and_then(|id| c.items.get(id).map(|p| p.name.as_str()))
    });
    let text = match item["reason"].as_str() {
        Some("album_in_trash") => "Album in Trash",
        Some("album_deleted") => "Album permanently deleted",
        Some("list_in_trash") => "List in Trash",
        Some("list_deleted") => "List permanently deleted",
        _ => "Not restored",
    };
    let path = list.map_or_else(String::new, |name| format!(" · was in ‘{name}’"));
    format!("{title} · {artist} · {text}{path}")
}
fn date(value: &str) -> &str {
    value.get(..10).unwrap_or(value)
}

const CONTENTS: f32 = 126.;
const STAMP: f32 = 84.;
const PLACE: f32 = 134.;
const RESTORE: f32 = 106.;
const DELETE: f32 = 134.;

fn folder_contents(unit: &TrashUnit) -> String {
    let mut parts = Vec::new();
    if unit.folders > 0 {
        parts.push(format!(
            "{} {}",
            unit.folders,
            if unit.folders == 1 {
                "folder"
            } else {
                "folders"
            }
        ));
    }
    if unit.lists > 0 {
        parts.push(format!(
            "{} {}",
            unit.lists,
            if unit.lists == 1 { "list" } else { "lists" }
        ));
    }
    if parts.is_empty() {
        "Empty folder".into()
    } else {
        parts.join(" · ")
    }
}

fn trash_column(text: impl Into<String>, width: f32) -> Div {
    note(text)
        .text_size(px(12.))
        .w(px(width))
        .flex_shrink_0()
        .truncate()
}

fn trash_columns() -> Div {
    super::controls::line()
        .gap(px(10.))
        .pb(px(8.))
        .border_b_1()
        .border_color(rgb(style::BORDER_SUBTLE))
        .child(
            note("Name")
                .flex_1()
                .min_w_0()
                .pl(px(58.))
                .text_size(px(12.)),
        )
        .child(trash_column("Contents", CONTENTS))
        .child(trash_column("Deleted", STAMP))
        .child(trash_column("Expires", STAMP))
        .child(trash_column("Was in", PLACE))
        .child(div().w(px(RESTORE + DELETE + 10.)).flex_shrink_0())
}

impl Form {
    fn album_label(&self, cx: &App) -> String {
        if self.ids.len() == 1 {
            self.title(cx)
        } else {
            format!("{} albums", self.ids.len())
        }
    }
}
impl Workspace {
    pub(super) fn trash_key_input(&self, w: &Window, cx: &App) -> bool {
        self.trash.input.read(cx).focus_handle(cx).is_focused(w)
    }
    fn filter_trash(&mut self) {
        let filter = &mut self.trash;
        if filter.query.is_empty() {
            filter.visible = (0..self.catalog.trash.len()).collect();
        } else {
            filter.visible = (0..self.catalog.trash.len())
                .filter(|&i| {
                    self.catalog
                        .trash_search
                        .get(i)
                        .is_some_and(|text| text.tier(&filter.query).is_some())
                })
                .collect();
        }
        if !self.organize.selected.is_empty() {
            let units = filter
                .visible
                .iter()
                .map(|&i| &self.catalog.trash[i].id)
                .collect::<HashSet<_>>();
            self.organize.selected.retain(|key| units.contains(key));
        }
    }
    pub(super) fn observe_trash(&mut self, operations: Vec<Operation>) {
        if self.catalog.trash_search.len() != self.catalog.trash.len() {
            self.catalog.index_trash();
        }
        self.filter_trash();
        if self.organize.undo.as_ref().is_some_and(|(key, _, _)| {
            operations
                .iter()
                .any(|op| op.unit == *key && op.kind == "Delete" && op.stage == Stage::Failed)
        }) {
            self.organize.undo = None;
        }
        self.organize.operations = operations;
    }
    pub(super) fn trash_key(
        &mut self,
        key: &str,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let mut visible = self.trash.visible.iter().map(|&i| &self.catalog.trash[i]);
        let Some(unit) = visible
            .clone()
            .find(|t| self.organize.selected.contains(&t.id))
            .or_else(|| visible.next())
        else {
            return false;
        };
        let id = unit.id.clone();
        match key {
            "r" => self.restore(&id, w, cx),
            "backspace" if !self.organize.selected.is_empty() => {
                self.ask_purge(self.organize.selected.iter().cloned().collect(), w, cx);
            }
            _ => return false,
        }
        true
    }
    pub(super) fn delete_list(
        &mut self,
        key: &str,
        share: Option<&str>,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Ok(unit) = id()
            && let Ok(edit) = delete(key, false, &unit)
        {
            let name = self
                .catalog
                .for_share(share)
                .items
                .get(key)
                .map_or_else(String::new, |item| item.name.clone());
            self.organize.undo_entries = None;
            self.organize.undo = Some((unit, name, share.map(str::to_owned)));
            self.action_for(share, Action::Edit(vec![edit]));
            self.close(w, cx);
            cx.notify();
        }
    }
    pub(super) fn ask_album(
        &mut self,
        include_checked: bool,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_add() || !self.finish_editor(w, cx) {
            return;
        }
        let Some(p) = &self.page else {
            return;
        };
        let mut ids = self
            .inspector
            .checked
            .iter()
            .filter(|id| include_checked && p.albums.contains_key(*id))
            .cloned()
            .collect::<Vec<_>>();
        if ids.is_empty()
            && let Some(key) = self
                .nav
                .current
                .selection
                .as_ref()
                .or(self.cursor_id.as_ref())
                .or_else(|| p.order.get(self.active_index(p)))
        {
            ids.push(key.clone());
        }
        let Some(first) = ids.first().and_then(|k| p.albums.get(k)) else {
            return;
        };
        let mut form = Form::new(
            Mode::Album,
            first.id.clone(),
            json!({"name":first.title}),
            w,
            cx,
        );
        form.share_root = self.shared_root().map(str::to_owned);
        form.ids = ids;
        self.show_manage(form, w, cx);
    }
    fn ask_purge(&mut self, ids: Vec<String>, w: &mut Window, cx: &mut Context<'_, Self>) {
        if ids.is_empty() {
            return;
        }
        let mut form = Form::new(Mode::Purge, String::new(), Value::Null, w, cx);
        form.ids = ids;
        self.show_manage(form, w, cx);
    }
    pub(super) fn restore(&mut self, key: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(t) = self.catalog.trash.iter().find(|u| u.id == key) else {
            return;
        };
        let mut f = Form::new(Mode::Restore, key.into(), json!(t), w, cx);
        let pending = self.organize.operations.iter().rev().find(|s| {
            s.kind == "Restore"
                && s.unit == key
                && matches!(s.stage, Stage::NeedsInput | Stage::Failed)
        });
        let answer = json!(pending.map(|s| &s.answer));
        f.waiting = pending.map(|s| s.id.clone());
        if let Some(op) = pending {
            if let Some(name) = op.args["name"].as_str() {
                f.name
                    .update(cx, |v, cx| v.set_value(name.to_owned(), w, cx));
            }
            if let Some(parent) = op.args.get("parentId") {
                f.destination = Some(parent.as_str().unwrap_or("root").to_owned());
            }
        }
        if answer["need"] == "match" {
            if let Some(active) = answer["candidates"].as_array().and_then(|items| {
                items.iter().find(|item| {
                    item["albumId"].as_str().is_some_and(|id| {
                        self.library
                            .copy
                            .record::<Value>("album", id)
                            .ok()
                            .flatten()
                            .is_some()
                    })
                })
            }) {
                f.base["active"] = active.clone();
            }
        } else if t.kind != TrashUnitKind::Album {
            if answer["need"] == "destination"
                || f.parent()
                    .is_some_and(|id| !self.catalog.items.contains_key(id))
            {
                f.destination = None;
                f.error = Some("The original folder is unavailable. Choose a destination.".into());
                f.picking = true;
            } else if answer["need"] == "name"
                || Tree::new(&self.catalog.owned)
                    .check_name(f.parent(), &f.title(cx), None)
                    .is_err()
            {
                f.error =
                    Some("That name is taken. Enter a new name or choose another folder.".into());
            }
        }
        self.show_manage(f, w, cx);
    }
    fn album_deletion(&self, key: &str) -> Result<Mutation, String> {
        let Some(root) = self.shared_root() else {
            return delete(key, true, &id()?);
        };
        let capabilities = self.library.inbox.as_ref().and_then(|i| i.shared.as_ref());
        if capabilities.is_none_or(|s| s.scoped_album_delete != Some(true)) {
            return Err("Update the server before deleting an album from a share.".into());
        }
        command(
            "album.delete",
            json!({"id":key,"unitId":id()?,"shareRootId":root}),
        )
    }
    pub(super) fn submit_trash(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(f) = &self.organize.form else {
            return;
        };
        if f.busy() {
            return;
        }
        let mut original = None;
        let share = f.share_root.clone();
        let result = match f.mode {
            Mode::Album => f.ids.iter().map(|key| self.album_deletion(key)).collect(),
            Mode::Remove => {
                if share.as_deref() == Some(&f.key)
                    || !self.form_catalog(f).owned.iter().any(|c| c.id == f.key)
                {
                    self.organize_error("This folder is unavailable.".into(), cx);
                    return;
                }
                id().and_then(|unit| delete(&f.key, false, &unit))
                    .map(|m| vec![m])
            }
            Mode::Purge => purge(&f.ids),
            Mode::Restore => {
                let next = match recovery(f, &self.catalog, cx) {
                    Ok(m) => m,
                    Err(e) => {
                        self.organize_error(e, cx);
                        return;
                    }
                };
                if let Some(active) = f.base["active"]["albumId"].as_str() {
                    if !f.confirm {
                        return;
                    }
                    let (Some(old), Ok(unit)) = (f.waiting.clone(), id()) else {
                        return;
                    };
                    let Ok(edit) = delete(active, true, &unit) else {
                        return;
                    };
                    original = Some(old);
                    if self
                        .library
                        .copy
                        .record::<Value>("album", active)
                        .ok()
                        .flatten()
                        .is_some()
                    {
                        Ok(vec![edit, next])
                    } else {
                        Ok(vec![next])
                    }
                } else {
                    original.clone_from(&f.waiting);
                    Ok(vec![next])
                }
            }
            _ => return,
        };
        match result {
            Ok(items) => {
                if let Some(old) = original {
                    self.send(Action::ReplaceAttempt(old, Some(items)));
                } else {
                    if share.is_some()
                        && f.mode == Mode::Remove
                        && let Some(Command::ContainerDelete(del)) =
                            items.first().map(|m| &m.command)
                    {
                        self.organize.undo =
                            Some((del.args.unit_id.clone(), f.title(cx), share.clone()));
                    }
                    self.action_for(share.as_deref(), Action::Edit(items));
                }
                self.inspector.checked.clear();
                self.close(w, cx);
                cx.notify();
            }
            Err(error) => self.organize_error(error, cx),
        }
    }
}
impl Workspace {
    fn trash_summary(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let mut pending = 0;
        let mut removed = 0;
        let mut failed = 0;
        let mut gone = 0;
        let latest_report = self
            .organize
            .operations
            .iter()
            .rev()
            .find(|op| op.kind == "Purge")
            .map(|op| &op.unit);
        for op in &self.organize.operations {
            if op.kind == "Purge" {
                if Some(&op.unit) != latest_report {
                    continue;
                }
                match op.stage {
                    Stage::Confirmed => {
                        let outcome = &op.answer["result"];
                        removed += outcome["purged"].as_array().map_or(0, Vec::len);
                        gone += outcome["gone"].as_array().map_or(0, Vec::len);
                    }
                    Stage::Failed | Stage::Skipped | Stage::Conflict => failed += op.count,
                    _ => pending += op.count,
                }
            }
            if op.stage == Stage::Failed {
                body = body.child(note(format!(
                    "{} · {}",
                    op.kind,
                    op.answer["problem"]["detail"]
                        .as_str()
                        .unwrap_or("Couldn’t save. Check Activity.")
                )));
            }
            if op.stage == Stage::Confirmed
                && let Some(items) = op.answer["result"]["skipped"]
                    .as_array()
                    .filter(|s| !s.is_empty())
            {
                let list = op.answer["result"]["skipped"].clone();
                body = body.child(
                    div().id(format!("skips-{}", op.id)).child(
                        button("Skipped memberships")
                            .px(px(8.))
                            .child(format!(
                                "Restored · {} memberships skipped · Details",
                                items.len()
                            ))
                            .on_click(cx.listener(move |v, _, w, cx| {
                                let form = Form::new(
                                    Mode::Skipped,
                                    String::new(),
                                    json!({"skipped":list}),
                                    w,
                                    cx,
                                );
                                v.show_manage(form, w, cx);
                            })),
                    ),
                );
            }
        }
        if pending + removed + failed + gone > 0 {
            body = body.child(note(format!(
                "{removed} permanently deleted · {gone} already gone · {pending} pending · {failed} failed"
            )));
        }
        body
    }

    pub(super) fn trash_header(&self, cx: &Context<'_, Self>) -> Div {
        use super::controls::line;
        let mut bar = line()
            .h(px(52.))
            .px(px(20.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .child(super::content::heading("Trash"))
            .child(super::sidebar::hint(self.trash.visible.len().to_string()))
            .child(div().flex_1())
            .child(
                div().w(px(208.)).min_w_0().child(
                    style::input(&self.trash.input)
                        .id("trash-filter")
                        .accessibility_label("Filter by name"),
                ),
            );
        if !self.trash.input.read(cx).value().is_empty() {
            bar = bar.child(
                button("Clear Trash filter")
                    .child(icon("X", style::FG_SECONDARY))
                    .tooltip(|_, cx| gpui_cn::Tooltip::build("Clear filter", cx))
                    .on_click(cx.listener(|v, _, w, cx| {
                        v.trash.query.clear();
                        v.filter_trash();
                        v.scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
                        cx.notify();
                        v.trash.input.update(cx, |field, cx| {
                            field.set_value("", w, cx);
                            field.focus(w, cx);
                        });
                    }))
                    .test_support(),
            );
        }
        bar
    }
    pub(super) fn trash_body(&self, width: f32, height: f32, cx: &Context<'_, Self>) -> Div {
        let body = super::controls::column().p(px(20.)).gap(px(12.));
        let mut body = self.trash_summary(body, cx);
        let visible = &self.trash.visible;
        let wide = width >= 960.;
        let selected = self.organize.selected.len();
        if self.catalog.trash.is_empty() {
            return body.child(note(
                "Trash is empty. Deleted albums, folders and lists stay here for 30 days.",
            ));
        }
        let mut line = div()
            .flex()
            .gap(px(8.))
            .items_center()
            .flex_wrap()
            .child(note("Items expire after 30 days."))
            .child(div().flex_1());
        if selected > 0 {
            line = line.child(
                button("Purge selection")
                    .px(px(6.))
                    .child(format!("Delete {selected} permanently"))
                    .on_click(cx.listener(|v, _, w, cx| {
                        v.ask_purge(v.organize.selected.iter().cloned().collect(), w, cx);
                    }))
                    .test_support(),
            );
        }
        if self.trash.query.is_empty() {
            line = line.child(
                button("Clear all Trash")
                    .px(px(6.))
                    .child("Clear all Trash")
                    .on_click(cx.listener(|v, _, w, cx| {
                        v.ask_purge(
                            v.catalog.trash.iter().map(|t| t.id.clone()).collect(),
                            w,
                            cx,
                        );
                    }))
                    .test_support(),
            );
        }
        body = body.child(line);
        if visible.is_empty() {
            return body.child(note("No items in Trash match this name."));
        }
        // Keep only the visible rows plus overscan sized to the viewport height.
        let stride = if wide { 56. } else { 98. };
        if wide {
            body = body.child(trash_columns());
        }
        let overscan = 12_usize;
        let count = super::content::count((height / stride).ceil()).max(1) + overscan * 2;
        let top = super::content::count((f32::from(-self.scroll.offset().y) / stride).floor())
            .saturating_sub(overscan);
        let first = top.min(visible.len().saturating_sub(count));
        let mut list = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .pt(px(units(first) * stride));
        for &i in visible.iter().skip(first).take(count) {
            list = list.child(self.trash_row(&self.catalog.trash[i], wide, stride, cx));
        }
        let rest = visible.len().saturating_sub(first + count);
        body.child(list.pb(px(units(rest) * stride)))
    }

    fn trash_choice(&self, t: &TrashUnit, cx: &Context<'_, Self>) -> impl IntoElement {
        let key = t.id.clone();
        let checked = self.organize.selected.contains(&key);
        div()
            .id(format!("unit-{key}"))
            .role(gpui_kit::Role::Button)
            .aria_label(format!("Select {}", t.name))
            .aria_selected(checked)
            .focusable()
            .tab_stop(true)
            .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .size(px(22.))
            .child(super::controls::checkmark(checked))
            .on_click(cx.listener(move |v, _, _, cx| {
                if !v.organize.selected.remove(&key) {
                    v.organize.selected.insert(key.clone());
                }
                cx.notify();
            }))
            .test_support()
    }
    fn trash_actions(&self, t: &TrashUnit, wide: bool, cx: &Context<'_, Self>) -> Div {
        let restore = t.id.clone();
        let purge = t.id.clone();
        let prompt = self
            .organize
            .operations
            .iter()
            .any(|s| s.unit == t.id && s.stage == Stage::NeedsInput);
        super::controls::line()
            .gap(px(10.))
            .flex_shrink_0()
            .child(
                div()
                    .id(format!("restore-{}", t.id))
                    .when(wide, |d| {
                        d.w(px(RESTORE)).flex_shrink_0().flex().justify_end()
                    })
                    .child(
                        button("Restore")
                            .px(px(8.))
                            .aria_label(format!("Restore {}", t.name))
                            .child(if prompt { "Review restore" } else { "Restore" })
                            .on_click(cx.listener(move |v, _, w, cx| v.restore(&restore, w, cx)))
                            .test_support(),
                    ),
            )
            .child(
                div()
                    .id(format!("purge-{}", t.id))
                    .when(wide, |d| {
                        d.w(px(DELETE)).flex_shrink_0().flex().justify_end()
                    })
                    .child(
                        button("Delete permanently")
                            .aria_label(format!("Delete {} permanently", t.name))
                            .px(px(8.))
                            .when(wide, |d| d.child("Delete permanently"))
                            .when(!wide, |d| {
                                d.child(icon("Trash2", style::FG_SECONDARY))
                                    .tooltip(|_, cx| {
                                        gpui_cn::Tooltip::build("Delete permanently", cx)
                                    })
                            })
                            .on_click(cx.listener(move |v, _, w, cx| {
                                v.ask_purge(vec![purge.clone()], w, cx);
                            }))
                            .test_support(),
                    ),
            )
    }
    fn trash_row(&self, t: &TrashUnit, wide: bool, stride: f32, cx: &Context<'_, Self>) -> Div {
        let place = Filter::place(&self.catalog, t);
        let tooltip = place.clone();
        let location = div()
            .id(format!("former-{}", t.id))
            .min_w_0()
            .tooltip(move |_, cx| gpui_cn::Tooltip::build(tooltip.clone(), cx));
        let (glyph, summary) = match t.kind {
            TrashUnitKind::Album => ("Disc3", t.artist.clone().unwrap_or_default()),
            TrashUnitKind::Folder => ("folder", folder_contents(t)),
            _ => ("list", "List".to_owned()),
        };
        let row_id = t.id.clone();
        let line = div()
            .id(format!("trash-item-{row_id}"))
            .on_key_down(cx.listener(move |v, e: &gpui_kit::KeyDownEvent, w, cx| {
                if e.keystroke.key == "r" && !e.keystroke.modifiers.modified() && v.dialog.is_none()
                {
                    cx.stop_propagation();
                    v.restore(&row_id, w, cx);
                }
            }))
            .flex()
            .items_center()
            .h(px(stride))
            .flex_shrink_0()
            .gap(px(10.))
            .border_b_1()
            .border_color(rgb(style::BORDER_SUBTLE));
        div().child(
            line.child(self.trash_choice(t, cx))
                .child(icon(glyph, style::FG_SECONDARY))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(t.name.clone()))
                        .when(!wide || t.kind == TrashUnitKind::Album, |d| {
                            d.child(note(summary.clone()).truncate().text_size(px(12.)))
                        })
                        .when(!wide, |d| {
                            d.child(
                                note(format!(
                                    "Deleted {} · Expires {}",
                                    date(&t.deleted_at),
                                    date(&t.expires_at)
                                ))
                                .text_size(px(11.))
                                .truncate(),
                            )
                            .when(
                                t.kind != TrashUnitKind::Album,
                                |d| {
                                    d.child(
                                        note(format!("Was in  {place}"))
                                            .text_size(px(12.))
                                            .truncate(),
                                    )
                                },
                            )
                        }),
                )
                .when(wide, |d| {
                    d.child(trash_column(
                        if t.kind == TrashUnitKind::Album {
                            "Album".to_owned()
                        } else {
                            summary
                        },
                        CONTENTS,
                    ))
                    .child(trash_column(date(&t.deleted_at), STAMP))
                    .child(trash_column(date(&t.expires_at), STAMP))
                    .child(
                        location
                            .w(px(PLACE))
                            .flex_shrink_0()
                            .child(note(place).text_size(px(12.)).truncate()),
                    )
                })
                .child(self.trash_actions(t, wide, cx)),
        )
    }
}

impl Form {
    fn action_label(&self, label: &str) -> String {
        if self.mode == Mode::Purge {
            format!(
                "Permanently delete {} {}",
                self.ids.len(),
                if self.ids.len() == 1 { "item" } else { "items" }
            )
        } else {
            label.to_owned()
        }
    }
}
impl Workspace {
    fn restore_details(
        &self,
        mut body: Div,
        f: &Form,
        safe: &mut &'static str,
        cx: &Context<'_, Self>,
    ) -> (Div, &'static str) {
        let label = if f.base["kind"] == "album" {
            body = body.child(format!(
                "{} · {}",
                f.title(cx),
                f.base["artist"].as_str().unwrap_or_default()
            ));
            if f.base["active"]["title"].is_string() {
                let title = f.base["active"]["title"].as_str().unwrap_or_default();
                let active = &f.base["active"];
                body = body
                    .child(note("The same release is already in your collection."))
                    .child(format!(
                        "{title} · {} · {}",
                        active["artistCredit"].as_str().unwrap_or_default(),
                        active["originalYear"]
                            .as_u64()
                            .map_or_else(String::new, |v| v.to_string())
                    ));
                if f.confirm {
                    body=body.child(note("Move the active album out of every list and sharing into Trash for 30 days, then restore this copy? No details will be merged."));
                    "Delete and restore"
                } else {
                    *safe = "Keep the active album";
                    "Delete the active album, then restore"
                }
            } else {
                "Restore"
            }
        } else {
            body = body
                .child(self.destination_choice(f, cx))
                .child(note("Name"))
                .child(
                    style::input(&f.name)
                        .id("restore-name")
                        .accessibility_label("Name"),
                );
            if let Some(rows) = f.base["members"].as_array().filter(|m| !m.is_empty()) {
                let mut contents = div()
                    .id("restore-members")
                    .max_h(px(120.))
                    .overflow_y_scroll();
                for row in rows {
                    if let Some(name) = row["name"].as_str() {
                        contents = contents.child(note(name.to_owned()));
                    }
                }
                body = body.child("Restored together").child(contents);
            }
            "Restore"
        };
        (body, label)
    }
    pub(super) fn trash_prompt(&self, mut body: Div, f: &Form, cx: &Context<'_, Self>) -> Div {
        let mut safe = "Cancel";
        let label = match f.mode {
            Mode::Album => {
                body = body.child(f.album_label(cx));
                if self.shared_root().is_some() {
                    body=body.child(note("Remove from every list in this share? Only the owner can restore albums from Trash."));
                    "Delete from share"
                } else {
                    body=body.child(note("This removes the selection from every list, Unsorted and sharing. You can restore it from Trash for 30 days."));
                    "Move to Trash"
                }
            }
            Mode::Remove => {
                let tree = Tree::new(&self.form_catalog(f).owned);
                let mut stack = vec![f.key.as_str()];
                let mut inside = vec![];
                while let Some(parent) = stack.pop() {
                    for row in tree.children(Some(parent)) {
                        stack.push(&row.id);
                        inside.push(row.name.as_str());
                    }
                }
                let names = inside
                    .iter()
                    .take(3)
                    .copied()
                    .collect::<Vec<_>>()
                    .join(", ");
                body=body.child(f.title(cx)).child(note(format!("{} folders and lists inside · {names}",inside.len())))
                     .child(note(if f.share_root.is_some(){"Everything inside moves to the owner’s Trash. You can undo this deletion here."}else{"Sharing pauses for this folder and everything inside it. Albums stay in their other lists or appear in Unsorted. You can restore the whole folder for 30 days."}));
                "Move to Trash"
            }
            Mode::Purge => {
                let selection = f.ids.iter().collect::<HashSet<_>>();
                let names = self
                    .catalog
                    .trash
                    .iter()
                    .filter(|unit| selection.contains(&unit.id))
                    .take(3)
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                body=body.child(format!("{} selected · {names}",f.ids.len())).child(note("This permanently removes the selected items and all folders and lists inside them. Active albums stay in your collection. You can’t undo this."));
                "Delete permanently"
            }
            Mode::Restore => {
                let (new_body, label) = self.restore_details(body, f, &mut safe, cx);
                body = new_body;
                label
            }
            Mode::Skipped => {
                if let Some(items) = f.base["skipped"].as_array() {
                    for item in items {
                        body = body.child(note(skipped(item, &self.catalog)));
                    }
                }
                return body;
            }
            _ => return body,
        };
        for text in &f.effect {
            body = body.child(note(text.clone()));
        }
        let mut actions = div().flex().gap(px(8.)).justify_end().child(
            button("Cancel action")
                .aria_label(safe)
                .track_focus(&f.safe)
                .h(px(32.))
                .px(px(8.))
                .bg(rgb(style::BG_SELECTED))
                .child(safe)
                .on_click(cx.listener(|v, _, w, cx| v.close(w, cx)))
                .test_support(),
        );
        if !f.busy() {
            let action = f.action_label(label);
            actions = actions.child(
                button("Confirm action")
                    .aria_label(action.clone())
                    .h(px(32.))
                    .px(px(10.))
                    .child(action)
                    .on_click(cx.listener(|v, _, w, cx| {
                        if let Some(f) = &mut v.organize.form
                            && f.base["active"].is_object()
                            && !f.confirm
                        {
                            f.confirm = true;
                            cx.notify();
                            return;
                        }
                        v.submit_trash(w, cx);
                    }))
                    .test_support(),
            );
        }
        body.child(actions)
    }
}

#[cfg(test)]
pub(super) async fn live(
    session: &tonaris_sync::Session,
    reader: &tonaris_sync::Session,
    api: &tonaris_sync::Client,
) -> anyhow::Result<()> {
    use super::{page::edit, tests::commit};
    use anyhow::{Context as _, Error};
    let fresh = || id().map_err(Error::msg);
    let add = |name, args| command(name, args).map_err(Error::msg);
    let folder = fresh()?;
    let list = fresh()?;
    let album = fresh()?;
    let unit = fresh()?;
    let record = fresh()?;
    let create = initial(&folder, &list, &album)?;
    commit(session, reader, create).await?;
    let effect =
        crate::backend::read::<Value>(api, &format!("/v1/sharing/impact?move={list}&to={folder}"))
            .await?;
    assert_eq!(effect["added"], json!([]));
    let moved = edit(
        "container.move",
        json!({"id":list,"parentId":folder}),
        json!({"parentId":null}),
    )
    .context("move")?;
    commit(session, reader, vec![moved]).await?;
    let copy = reader.snapshot();
    let catalog = Catalog::read(&copy, &crate::navigation::Inbox::default(), None, false)?;
    assert_eq!(catalog.items[&folder].color, catalog.items[&list].color);
    assert_eq!(catalog.items[&folder].icon, "skull");
    commit(
        session,
        reader,
        vec![delete(&folder, false, &unit).map_err(Error::msg)?],
    )
    .await?;
    let stored = reader
        .snapshot()
        .record::<TrashUnit>("trashUnit", &unit)?
        .context("missing folder")?;
    assert_eq!(stored.lists, 1);
    assert_eq!(stored.members[0].id, list);
    assert!(
        reader
            .snapshot()
            .record::<Value>("album", &album)?
            .is_some()
    );
    commit(
        session,
        reader,
        vec![delete(&album, true, &record).map_err(Error::msg)?],
    )
    .await?;
    let recovered = commit(
        session,
        reader,
        vec![add(
            "trash.recover",
            json!({"unitId":unit,"parentId":null,"name":"Sessions"}),
        )?],
    )
    .await?;
    assert_eq!(recovered[0]["skipped"][0]["reason"], "album_in_trash");
    assert!(
        reader
            .snapshot()
            .record::<Value>("container", &list)?
            .is_some()
    );
    commit(
        session,
        reader,
        vec![add("trash.recover", json!({"unitId":record}))?],
    )
    .await?;
    assert_eq!(reader.snapshot().count("membership", &list)?, 1);
    let again = fresh()?;
    commit(
        session,
        reader,
        vec![delete(&folder, false, &again).map_err(Error::msg)?],
    )
    .await?;
    commit(
        session,
        reader,
        purge(std::slice::from_ref(&again)).map_err(Error::msg)?,
    )
    .await?;
    assert!(
        reader
            .snapshot()
            .record::<Value>("trashUnit", &again)?
            .is_none()
    );
    Ok(())
}

#[cfg(test)]
fn initial(folder: &str, list: &str, album: &str) -> anyhow::Result<Vec<Mutation>> {
    use super::page::edit;
    use anyhow::Context as _;
    let add = |name, args| command(name, args).map_err(anyhow::Error::msg);
    Ok(vec![
        add(
            "container.create",
            json!({"kind":"folder","name":"Sessions","id":folder,"parentId":null}),
        )?,
        add(
            "container.create",
            json!({"kind":"list","name":"Rehearsals","id":list,"parentId":null}),
        )?,
        edit(
            "container.setColor",
            json!({"id":folder,"color":"amber"}),
            json!({"color":null}),
        )
        .context("color")?,
        edit(
            "container.setIcon",
            json!({"id":folder,"icon":"skull"}),
            json!({"icon":null}),
        )
        .context("icon")?,
        edit(
            "container.describe",
            json!({"id":folder,"description":"**Notes**"}),
            json!({"description":null}),
        )
        .context("description")?,
        add(
            "album.create",
            json!({"id":album,"title":"Studio","artistCredit":"One","originalYear":1990,"recordingYearStart":null,"recordingYearEnd":null,"releaseType":null,"isLive":null,"listId":list}),
        )?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{backend::DemoBackend, startup::Library};
    use anyhow::Context as _;
    use gpui_kit::{TestAppContext, size, test::TestWindowExt as _};
    use tokio::sync::mpsc;
    use tonaris_sync::core::{icons, tree::MoveError};

    #[test]
    fn purge_by_unit_and_report_missing_memberships() -> anyhow::Result<()> {
        let keys = (0..5001).map(|i| i.to_string()).collect::<Vec<_>>();
        let chunks = purge(&keys).map_err(anyhow::Error::msg)?;
        assert_eq!(chunks.len(), 2);
        assert_eq!(json!(chunks[1])["args"]["unitIds"], json!(["5000"]));
        assert_eq!(
            height(
                &json!({"rootId":"top","members":[{"id":"a","parentId":"top"},{"id":"b","parentId":"a"}]})
            ),
            3
        );
        assert!(
            skipped(
                &json!({"title":"Gone","reason":"album_deleted"}),
                &Catalog::default()
            )
            .contains("permanently deleted")
        );
        assert_eq!(
            super::super::organize::effects(
                &json!({"withheld":true,"added":[{"name":"Private"}]}),
                false
            ),
            ["Who can see it changes"]
        );
        Ok(())
    }

    #[test]
    fn demo_memberships_return_in_either_order() -> anyhow::Result<()> {
        use anyhow::Error;
        for list_first in [true, false] {
            let mut sample = tonaris_sync::Sample::new(
                crate::sleeves::OWNER,
                include_bytes!("../../assets/owned.json"),
            )?;
            let membership = sample.snapshot()?.all("membership")?[0].clone();
            let list = membership["listId"].as_str().context("list")?;
            let album = membership["albumId"].as_str().context("album")?;
            let l = delete(list, false, "list").map_err(Error::msg)?;
            let a = delete(album, true, "album").map_err(Error::msg)?;
            sample.edit(&if list_first { [l, a] } else { [a, l] })?;
            assert_eq!(sample.snapshot()?.all("trashUnit")?.len(), 2);
            for unit in if list_first {
                ["list", "album"]
            } else {
                ["album", "list"]
            } {
                sample.edit(&[
                    command("trash.recover", json!({"unitId":unit})).map_err(Error::msg)?
                ])?;
            }
            assert!(
                sample
                    .snapshot()?
                    .memberships(album)?
                    .iter()
                    .any(|m| m["listId"] == list)
            );
        }
        Ok(())
    }

    #[gpui_kit::test]
    fn trash_filter_limits_selection_and_keyboard_actions(cx: &mut TestAppContext) {
        let result = check_filter(cx);
        assert!(result.is_ok(), "{result:?}");
    }
    fn check_filter(cx: &mut TestAppContext) -> anyhow::Result<()> {
        let (shell, window, mut events) = super::super::tests::demo_window(cx, false)?;
        cx.update_window(window, |_, w, cx| {
            shell.update(cx, |v, cx| v.go("trash", w, cx));
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
            let filter = shell.update(cx, |v, cx| -> anyhow::Result<_> {
                v.catalog.trash.clear();
                for (id, name, parent) in [("one", "Jazz", None), ("two", "Öxabäck", Some("one"))]
                {
                    let unit = json!({
                        "id": id, "rootId": id, "name": name, "kind": "folder", "parentId": parent,
                        "members": [], "lists": 0, "folders": 0, "artist": null,
                        "deletedAt": "2026-12-01", "expiresAt": "2026-12-31"
                    });
                    v.catalog.trash.push(serde_json::from_value(unit)?);
                }
                v.observe_trash(Vec::new());
                assert_eq!(Filter::place(&v.catalog, &v.catalog.trash[0]), "Collection");
                assert_eq!(
                    Filter::place(&v.catalog, &v.catalog.trash[1]),
                    "Jazz (in Trash)"
                );
                cx.notify();
                Ok(v.trash.input.clone())
            })?;
            w.render_frame(cx);
            w.click("unit-one", cx);
            assert!(shell.read(cx).organize.selected.contains("one"));
            filter.update(cx, |f, cx| f.focus(w, cx));
            w.render_frame(cx);
            w.input("oexa", cx);
            Ok(())
        })??;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
            w.render_frame(cx);
            let v = shell.read(cx);
            assert_eq!(v.trash.visible, [1]);
            assert!(v.organize.selected.is_empty());
            assert!(w.find_all("Clear all Trash").is_empty());
            assert!(w.find_all("unit-one").is_empty());
            w.press("r", cx);
            assert!(shell.read(cx).dialog.is_none());
            w.input("absent", cx);
            Ok(())
        })??;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
            w.render_frame(cx);
            assert_eq!(shell.read(cx).trash.visible.len(), 0);
            shell.update(cx, |v, cx| assert!(!v.trash_key("r", w, cx)));
            w.click("Clear Trash filter", cx);
            Ok(())
        })??;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
            w.render_frame(cx);
            assert_eq!(shell.read(cx).trash.visible, [0, 1]);
            Ok(())
        })??;
        assert!(super::super::tests::take_edits(&mut events).is_err());
        Ok(())
    }

    #[gpui_kit::test]
    fn container_and_trash_dialogs(cx: &mut TestAppContext) {
        let run = exercise(cx);
        assert!(run.is_ok(), "{run:?}");
    }
    fn exercise(cx: &mut TestAppContext) -> anyhow::Result<()> {
        cx.update(crate::init)?;
        let demo = DemoBackend::open()?;
        let (sender, mut actions) = mpsc::unbounded_channel();
        let mut shell = None;
        let win = cx.open_window(size(px(1280.), px(840.)), |w, cx| {
            let view = cx.new(|cx| Workspace::new(Library::demo(&demo), sender, w, cx));
            shell = Some(view.clone());
            gpui_kit::base::Root::new(view, w, cx)
        });
        let shell = shell.context("shell")?;
        cx.run_until_parked();
        cx.update_window(win.into(), |_, w, cx| -> anyhow::Result<()> {
            w.render_frame(cx);
            w.press("n", cx);
            w.render_frame(cx);
            shell.update(cx, |v, cx| -> anyhow::Result<()> {
                let f = v.organize.form.as_ref().context("new list")?;
                let parent = f.parent().context("folder")?;
                assert_eq!(
                    Tree::new(&v.catalog.owned).check_move(parent, Some(parent)),
                    Err(MoveError::Cycle)
                );
                f.name.update(cx, |n, cx| n.set_value("Metal", w, cx));
                Ok(())
            })?;
            w.click("Choose icon", cx);
            w.render_frame(cx);
            assert!(icons::suggestions(&["Moods", "Metal"]).contains(&"skull"));
            w.click("suggestion-skull", cx);
            w.render_frame(cx);
            w.click("violet", cx);
            w.render_frame(cx);
            w.click("Apply details", cx);
            Ok(())
        })??;
        let edits = super::super::tests::take_edits(&mut actions)?;
        assert_eq!(edits.len(), 3);
        assert_eq!(json!(edits[2])["args"]["icon"], "skull");
        assert_eq!(json!(edits[1])["args"]["color"], "violet");
        cx.update_window(win.into(),|_,w,cx|->anyhow::Result<()>{
            shell.update(cx,|v,cx|->anyhow::Result<()>{
                let unit=serde_json::from_value(json!({"id":"unit","rootId":"missing","name":"Moods","kind":"folder","parentId":"gone","members":[],"lists":0,"folders":0,"artist":null,"deletedAt":"2026-12-01","expiresAt":"2026-12-31"}))?;
                v.catalog.trash.push(unit);
                v.restore("unit",w,cx);
                let f=v.organize.form.as_ref().context("restore")?;
                assert!(f.picking && f.destination.is_none());
                Ok(())
            })?;
            w.render_frame(cx);
            w.click("place-root",cx);
            w.render_frame(cx);
            w.click("Confirm action",cx);
            let f=shell.read(cx).organize.form.as_ref().context("collision")?;
            assert!(f.error.as_deref().is_some_and(|e|e.contains("taken")));
            w.render_frame(cx);
            w.click("Cancel action",cx);
            shell.update(cx,|v,cx|v.ask_purge(vec!["unit".into()],w,cx));
            w.render_frame(cx);
            w.click("Cancel action",cx);
            assert!(shell.read(cx).organize.form.is_none());
            shell.update(cx,|v,cx|v.ask_purge(vec!["unit".into()],w,cx));
            w.render_frame(cx);
            w.click("Confirm action",cx);
            Ok(())
        })??;
        let submitted = super::super::tests::take_edits(&mut actions)?;
        assert_eq!(json!(submitted[0])["name"], "trash.purge");
        Ok(())
    }

    #[gpui_kit::test]
    fn tall_trash_fills_viewport(cx: &mut TestAppContext) {
        let result = check_tall(cx);
        assert!(result.is_ok(), "{result:?}");
    }
    fn check_tall(cx: &mut TestAppContext) -> anyhow::Result<()> {
        let (shell, window, _events) =
            super::super::tests::demo_window_at(cx, false, 1280., 1600.)?;
        cx.update_window(window, |_, w, cx| {
            shell.update(cx, |v, cx| v.go("trash", w, cx));
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
            shell.update(cx, |v, cx| -> anyhow::Result<()> {
                v.catalog.trash.clear();
                for i in 0..60_usize {
                    let unit = json!({
                        "id": format!("u{i}"), "rootId": format!("u{i}"), "name": format!("Album {i}"),
                        "kind": "album", "parentId": null, "members": [], "lists": 0, "folders": 0,
                        "artist": "Artist", "deletedAt": "2026-12-01", "expiresAt": "2026-12-31"
                    });
                    v.catalog.trash.push(serde_json::from_value(unit)?);
                }
                v.observe_trash(Vec::new());
                // Scroll past the 12-row top overscan on a 1,600 px tall window (stride = 56 px -> ~29 visible rows).
                v.scroll.set_offset(gpui_kit::point(px(0.), px(-15. * 56.)));
                cx.notify();
                Ok(())
            })?;
            w.render_frame(cx);
            // Hardcoded 36 rows stopped at index 38; viewport-sized slicing must include row 45.
            assert_eq!(w.find_all("unit-u45").len(), 1);
            Ok(())
        })??;
        Ok(())
    }
}
