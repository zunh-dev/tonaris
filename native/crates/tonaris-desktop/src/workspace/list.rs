//! Inline list fields use the same permission checks and compare-and-set bases as the full editor.
mod header;
#[cfg(test)]
mod tests;
use super::{
    Dialog, Workspace,
    content::note,
    controls::{column, line},
    organize::{self, Mode},
    page::{self, Page},
    toolbar::button,
};
use crate::{
    navigation::Item,
    startup::Action,
    style::{self, icon},
};
use gpui_cn::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::{
    App, Div, Entity, Focusable as _, KeyDownEvent, TestSupportExt as _, Window, prelude::*, px,
    rgb,
};
use header::CoverStrip;
use serde_json::{Value, json};
use tonaris_sync::core::{description, normalize::space, wire::ContainerKind};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Name,
    Description,
}

pub(super) struct ListPanel {
    route: String,
    name: Entity<InputState>,
    description: Entity<TextareaState>,
    base: Value,
    observed: Value,
    error: Option<(Field, &'static str)>,
    expanded: bool,
    covers: CoverStrip,
}
const FIELDS: [(Field, &str); 2] = [(Field::Name, "name"), (Field::Description, "description")];

fn values(item: &Item) -> Value {
    json!({"name":item.name,"description":(!item.description.is_empty()).then_some(&item.description)})
}

impl ListPanel {
    fn new(item: &Item, p: &Page, w: &mut Window, cx: &mut Context<'_, Workspace>) -> Self {
        let name = cx.new(|cx| InputState::new(w, cx).default_value(item.name.clone()));
        let description = cx.new(|cx| {
            TextareaState::new(w, cx)
                .rows(2)
                .placeholder("Add a description")
                .default_value(item.description.clone())
        });
        cx.subscribe_in(&name, w, |v, input, event: &InputEvent, w, cx| {
            if v.inspector
                .list
                .as_ref()
                .is_some_and(|draft| draft.name == *input)
            {
                v.list_event(Field::Name, event, w, cx);
            }
        })
        .detach();
        cx.subscribe_in(&description, w, |v, input, event: &InputEvent, w, cx| {
            if v.inspector
                .list
                .as_ref()
                .is_some_and(|draft| draft.description == *input)
            {
                v.list_event(Field::Description, event, w, cx);
            }
        })
        .detach();
        let base = values(item);
        Self {
            route: item.id.clone(),
            name,
            description,
            observed: base.clone(),
            base,
            error: None,
            expanded: false,
            covers: CoverStrip::new(p, w, cx),
        }
    }
    fn text(&self, field: Field, cx: &App) -> String {
        match field {
            Field::Name => self.name.read(cx).value().to_string(),
            Field::Description => self.description.read(cx).value().to_string(),
        }
    }
    fn set(&self, field: Field, value: String, w: &mut Window, cx: &mut App) {
        match field {
            Field::Name => self.name.update(cx, |v, cx| v.set_value(value, w, cx)),
            Field::Description => self
                .description
                .update(cx, |v, cx| v.set_value(value, w, cx)),
        }
    }
    fn changed(&self, field: Field, key: &str, cx: &App) -> bool {
        self.text(field, cx) != self.base[key].as_str().unwrap_or_default()
    }
    pub(super) fn dirty(&self, cx: &App) -> bool {
        FIELDS.iter().any(|&(f, k)| self.changed(f, k, cx))
    }
    pub(super) fn recover(&self, cx: &App, lines: &mut Vec<String>) {
        for (f, key) in FIELDS {
            if self.changed(f, key, cx) {
                let s = self.text(f, cx);
                if !s.is_empty() {
                    lines.push(s);
                }
            }
        }
    }
    fn focus(&self, f: Field, w: &mut Window, cx: &mut App) {
        match f {
            Field::Name => self.name.update(cx, |v, cx| v.focus(w, cx)),
            Field::Description => self.description.update(cx, |v, cx| v.focus(w, cx)),
        }
    }
    fn focused(&self, w: &Window, cx: &App) -> Option<Field> {
        if self.name.read(cx).focus_handle(cx).is_focused(w) {
            Some(Field::Name)
        } else if self.description.read(cx).focus_handle(cx).is_focused(w) {
            Some(Field::Description)
        } else {
            None
        }
    }
    // Refresh untouched fields independently. A concurrent change to the field
    // being typed must still compare against the original value at submit time.
    fn refresh(&mut self, item: &Item, p: &Page, w: &mut Window, cx: &mut App) {
        if self.observed["name"] != item.name
            || self.observed["description"].as_str().unwrap_or_default() != item.description
        {
            let current = values(item);
            for (field, key) in FIELDS {
                // Keep a concurrent update pending until the local draft is committed or undone.
                if current[key] != self.observed[key]
                    && !self.changed(field, key, cx)
                    && self.focused(w, cx) != Some(field)
                {
                    self.observed[key] = current[key].clone();
                    if self.base[key] == current[key] {
                        continue;
                    }
                    self.base[key] = current[key].clone();
                    self.set(
                        field,
                        current[key].as_str().unwrap_or_default().into(),
                        w,
                        cx,
                    );
                }
            }
        }
        self.covers.refresh(p, w, cx);
    }
    pub(super) fn reload_covers(&mut self, p: &Page, cx: &App) {
        if self.route == p.route {
            self.covers.filter(p, cx);
        }
    }
    fn issue(&self, field: Field) -> Option<Div> {
        self.error.filter(|(f, _)| *f == field).map(|(_, message)| {
            note(message)
                .text_color(rgb(style::DANGER))
                .text_size(px(12.))
        })
    }
    fn form(&self, cx: &Context<'_, Workspace>) -> Div {
        let (label, key) = if self.expanded {
            ("Collapse description", "Minimize2")
        } else {
            ("Expand description", "Expand")
        };
        let name = column()
            .gap(px(5.))
            .child(note("Name").text_size(px(12.)))
            .child(
                Input::new(&self.name)
                    .id("list-name")
                    .bg(rgb(style::BG_FIELD))
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .accessibility_label("Name")
                    .h(px(32.)),
            )
            .children(self.issue(Field::Name));
        let description = column()
            .gap(px(4.))
            .child(
                line()
                    .justify_between()
                    .child(note("Description").text_size(px(12.)))
                    .child(
                        button(label)
                            .w(px(24.))
                            .h(px(22.))
                            .child(icon(key, style::FG_SECONDARY).size(px(15.)))
                            .on_click(cx.listener(|v, _, w, cx| {
                                if let Some(fields) = &mut v.inspector.list {
                                    fields.expanded = !fields.expanded;
                                    fields.focus(Field::Description, w, cx);
                                    cx.notify();
                                }
                            }))
                            .test_support(),
                    ),
            )
            .child(
                Textarea::new(&self.description)
                    .id("list-description")
                    .bg(rgb(style::BG_FIELD))
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .accessibility_label("Description")
                    .h(px(if self.expanded { 268. } else { 58. })),
            )
            .children(self.issue(Field::Description));
        column().gap(px(9.)).child(name).child(description)
    }
}
impl Workspace {
    pub(super) fn recover_removed_list(&mut self, cx: &App) {
        if let Some(fields) = self.inspector.list.take() {
            let count = self.recovered.len();
            fields.recover(cx, &mut self.recovered);
            if self.recovered.len() > count {
                self.share_notice =
                    Some("This list is no longer available. Your unsaved text is in Activity.");
            }
        }
        if self.dialog == Some(Dialog::ListActions) {
            self.dialog = None;
        }
    }
    pub(super) fn is_list(&self) -> bool {
        self.catalog
            .items
            .get(&self.nav.current.id)
            .is_some_and(|item| item.kind == Some(ContainerKind::List))
    }
    pub(super) fn prepare_list(&mut self, p: &Page, w: &mut Window, cx: &mut Context<'_, Self>) {
        self.inspector
            .decades
            .prepare(p.stats.decade_count(), w, cx);
        if !self.is_list() || !self.device.editing || !self.field_access() {
            self.inspector.list = None;
            return;
        }
        let item = &self.catalog.items[&p.route];
        if let Some(fields) = &mut self.inspector.list
            && fields.route == p.route
        {
            fields.refresh(item, p, w, cx);
        } else {
            self.inspector.list = Some(ListPanel::new(item, p, w, cx));
        }
        if let Some(fields) = &mut self.inspector.list {
            fields.covers.prepare(p, w, cx);
        }
    }
    fn list_event(
        &mut self,
        field: Field,
        event: &InputEvent,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let enter = field == Field::Name && matches!(event, InputEvent::PressEnter { .. });
        if matches!(event, InputEvent::Blur) || enter {
            if self.finish_list(w, cx) && enter {
                self.focus.focus(w, cx);
            }
        } else if matches!(event, InputEvent::Change) {
            if let Some(list) = &mut self.inspector.list
                && list.error.is_some_and(|(f, _)| f == field)
            {
                list.error = None;
            }
            cx.notify();
        }
    }
    pub(super) fn finish_list(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let Some(list) = self.inspector.list.as_ref() else {
            return true;
        };
        if list.route != self.nav.current.id || !self.field_access() || !list.dirty(cx) {
            return true;
        }
        let id = page::raw(&list.route);
        let mut edits = vec![];
        let mut next = list.base.clone();
        let mut failure = None;
        for (field, key) in FIELDS {
            if !list.changed(field, key, cx) {
                continue;
            }
            let text = list.text(field, cx);
            let result = if field == Field::Name {
                let name = text.trim_matches(space);
                organize::rename_check(self.scope(), id, name)
                    .map(|()| ("container.rename", json!(name)))
            } else {
                description::entered(&text).map(|v| ("container.describe", json!(v)))
            };
            let (command, value) = match result {
                Ok(pair) => pair,
                Err(problem) => {
                    failure = Some((field, problem));
                    break;
                }
            };
            if value != list.base[key] {
                let Some(edit) = page::edit(
                    command,
                    json!({"id":id,(key):value}),
                    json!({(key):list.base[key]}),
                ) else {
                    failure = Some((field, "Couldn’t prepare this edit."));
                    break;
                };
                edits.push(edit);
            }
            next[key] = value;
        }
        if let Some(list) = &mut self.inspector.list {
            list.error = failure;
            if let Some((field, _)) = failure {
                list.focus(field, w, cx);
                cx.notify();
                return false;
            }
            if let Some(item) = self.catalog.items.get(&list.route) {
                let current = values(item);
                for (field, key) in FIELDS {
                    if list.changed(field, key, cx) {
                        list.observed[key] = current[key].clone();
                    }
                }
            }
            list.base = next;
            for (field, key) in FIELDS {
                if list.changed(field, key, cx) {
                    list.set(
                        field,
                        list.base[key].as_str().unwrap_or_default().into(),
                        w,
                        cx,
                    );
                }
            }
        }
        if !edits.is_empty() {
            self.content_action(Action::Edit(edits));
        }
        cx.notify();
        true
    }
    pub(super) fn list_key(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(list) = &mut self.inspector.list else {
            return false;
        };
        let escape = e.keystroke.key == "escape";
        if list.covers.search.read(cx).focus_handle(cx).is_focused(w) {
            if escape {
                self.focus.focus(w, cx);
            }
            return true;
        }
        let Some(field) = list.focused(w, cx) else {
            return false;
        };
        if escape {
            let key = if field == Field::Name {
                "name"
            } else {
                "description"
            };
            if let Some(item) = self.catalog.items.get(&list.route) {
                let current = values(item);
                if current[key] != list.observed[key] {
                    list.observed[key] = current[key].clone();
                    list.base[key] = current[key].clone();
                }
            }
            list.set(
                field,
                list.base[key].as_str().unwrap_or_default().into(),
                w,
                cx,
            );
            list.error = None;
            self.focus.focus(w, cx);
            cx.notify();
        }
        true
    }
    pub(super) fn list_submit(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        if self
            .inspector
            .list
            .as_ref()
            .is_none_or(|d| d.focused(w, cx).is_none())
        {
            return false;
        }
        if self.finish_list(w, cx) {
            self.focus.focus(w, cx);
        }
        true
    }
    pub(super) fn list_fields(&self, p: &Page, cx: &Context<'_, Self>) -> Option<Div> {
        let fields = self.inspector.list.as_ref()?;
        let mut body = column().gap(px(12.)).child(fields.form(cx));
        if !p.candidates.is_empty() {
            body = body.child(self.list_header(p, &fields.covers, cx));
        }
        Some(body)
    }
    pub(super) fn list_bar(&self, mut bar: Div, cx: &Context<'_, Self>) -> Div {
        if self.library.demo.is_none() && self.shared_root().is_none() {
            bar = bar.child(
                button("Share list")
                    .px(px(8.))
                    .gap(px(6.))
                    .text_size(px(13.))
                    .when(self.library.offline, |d| {
                        d.cursor_default()
                            .tab_stop(false)
                            .opacity(0.5)
                            .a11y_synthetic_children(|b| b.parent_node().set_disabled())
                    })
                    .child(icon("Share2", style::FG_SECONDARY))
                    .child("Share")
                    .on_click(cx.listener(|v, _, w, cx| {
                        if !v.library.offline && v.finish_list(w, cx) {
                            v.share_current(w, cx);
                        }
                    }))
                    .test_support(),
            );
        }
        if self.inspector.list.is_some() {
            bar = bar.child(
                button("List actions")
                    .w(px(28.))
                    .child(icon("Ellipsis", style::FG_SECONDARY))
                    .on_click(cx.listener(|v, _, w, cx| {
                        if v.finish_list(w, cx) {
                            v.open(Dialog::ListActions, w, cx);
                        }
                    }))
                    .test_support(),
            );
        }
        bar
    }
    pub(super) fn list_actions(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let top = self.shared_root() == Some(page::raw(&self.nav.current.id));
        let details = if top {
            "Color and icon…"
        } else {
            "Color, icon and location…"
        };
        for (label, glyph, mode) in [
            ("Rename", "Pencil", None),
            (details, "Settings", Some(Mode::Edit)),
            ("Delete list", "Trash2", Some(Mode::Remove)),
        ] {
            let delete = mode == Some(Mode::Remove);
            if top && delete {
                continue;
            }
            body = body.child(
                button(label)
                    .px(px(8.))
                    .gap(px(8.))
                    .justify_start()
                    .child(icon(
                        glyph,
                        if delete {
                            style::DANGER
                        } else {
                            style::FG_SECONDARY
                        },
                    ))
                    .child(label)
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.close(w, cx);
                        if !v.is_list() || !v.field_access() {
                            return;
                        }
                        if let Some(mode) = mode {
                            v.manage(&v.nav.current.id.clone(), mode, None, w, cx);
                        } else if let Some(fields) = &v.inspector.list {
                            fields.name.update(cx, |n, cx| {
                                n.focus(w, cx);
                                n.select_all(w, cx);
                            });
                        }
                    }))
                    .test_support(),
            );
        }
        body
    }
}
