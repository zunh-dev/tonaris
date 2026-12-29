use super::{
    Dialog, Workspace,
    capture::{self, Choice, ResultRow},
    content::note,
    editor::{self, Editor},
    field_form::Entry,
    toolbar::button,
};
use crate::{startup::Action, style};
use gpui_cn::{InputEvent, InputState, TextareaState};
use gpui_kit::{
    App, Div, Entity, ScrollHandle, TestSupportExt as _, Window, div, prelude::*, px, rgb,
};
use serde::Deserialize as _;
use serde_json::{Value, json};
use tonaris_sync::{
    Stage,
    core::{
        normalize::matches,
        wire::{Field, Mutation},
    },
};

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Links,
    Import,
    Manual,
    Results,
    Details,
}

pub(super) struct Form {
    tab: Tab,
    destination: String,
    picking: bool,
    discard: bool,
    search: Entity<InputState>,
    links: Entity<TextareaState>,
    source: Entity<TextareaState>,
    options: Vec<Choice>,
    manual: Option<Editor>,
    pub fields: Vec<Entry>,
    details: Option<(String, Editor)>,
    paused: std::collections::HashMap<String, Editor>,
    manual_destination: Option<String>,
    import_destination: Option<String>,
    link_destination: Option<String>,
    replacing: Option<String>,
    dismissing: Option<String>,
    pub results: Vec<ResultRow>,
    error: Option<String>,
    submitted: Option<String>,
    rejected: Vec<String>,
}
fn area(w: &mut Window, cx: &mut Context<'_, Workspace>) -> Entity<TextareaState> {
    let entity = cx.new(|cx| TextareaState::new(w, cx).rows(6));
    cx.subscribe(&entity, |_, _, _: &InputEvent, cx| cx.notify())
        .detach();
    entity
}
impl Form {
    pub fn new(w: &mut Window, cx: &mut Context<'_, Workspace>) -> Self {
        Self {
            tab: Tab::Links,
            destination: String::new(),
            search: editor::input(String::new(), w, cx),
            links: area(w, cx),
            source: area(w, cx),
            picking: false,
            discard: false,
            manual: None,
            details: None,
            paused: std::collections::HashMap::new(),
            manual_destination: None,
            link_destination: None,
            import_destination: None,
            replacing: None,
            dismissing: None,
            fields: vec![],
            results: vec![],
            error: None,
            submitted: None,
            rejected: vec![],
            options: vec![],
        }
    }
    pub fn active(&mut self) -> Option<&mut Editor> {
        if self.tab == Tab::Details {
            self.details.as_mut().map(|(_, e)| e)
        } else {
            self.manual.as_mut()
        }
    }
    pub fn open(&mut self, route: &str, w: &mut Window, cx: &mut App) {
        if !self.has_drafts(cx) {
            self.manual_destination = None;
            self.import_destination = None;
            self.link_destination = None;
            self.tab = Tab::Links;
            route.clone_into(&mut self.destination);
            if self
                .results
                .iter()
                .any(|r| r.stage != Stage::Confirmed || r.has_kept())
            {
                self.tab = Tab::Results;
            }
        }
        self.picking = false;
        self.discard = false;
        if self.tab == Tab::Links {
            self.links.update(cx, |v, cx| v.focus(w, cx));
        }
    }
    pub fn park(&mut self, cx: &App, lines: &mut Vec<String>) {
        for e in self
            .paused
            .values()
            .chain(self.details.iter().map(|(_, e)| e))
            .chain(self.manual.iter())
        {
            e.take_input(cx, lines);
        }
        for f in &self.fields {
            if f.applied() {
                f.take_input(cx, lines);
            }
        }
        self.manual = None;
        self.details = None;
        self.paused.clear();
        self.fields.clear();
        self.error = None;
        self.results.clear();
        self.replacing = None;
        self.dismissing = None;
        self.submitted = None;
        self.tab = if self.source.read(cx).value().is_empty() {
            Tab::Links
        } else {
            Tab::Import
        };
    }
    pub fn recover(&self, cx: &App, lines: &mut Vec<String>) {
        for field in [&self.links, &self.source] {
            let value = field.read(cx).value();
            if !value.is_empty() {
                lines.push(value.to_string());
            }
        }
    }
    pub fn has_drafts(&self, cx: &App) -> bool {
        !self.paused.is_empty()
            || self.details.is_some()
            || self.fields.iter().any(Entry::applied)
            || self.manual.as_ref().is_some_and(|e| e.started(cx))
            || !self.links.read(cx).value().trim().is_empty()
            || !self.source.read(cx).value().trim().is_empty()
    }
    fn list(&self) -> Option<&str> {
        (self.destination != "unsorted").then_some(&self.destination)
    }
    fn prepare(&self, cx: &App) -> Result<Vec<Mutation>, String> {
        let list = self.list();
        match self.tab {
            Tab::Import => {
                let selected = self
                    .options
                    .iter()
                    .filter(|o| o.selected)
                    .map(|o| o.edit(list))
                    .collect::<Result<Vec<_>, _>>()?;
                if selected.is_empty() {
                    return Err("Choose at least one album.".into());
                }
                Ok(selected)
            }
            Tab::Manual => {
                let editor = self.manual.as_ref().ok_or("Open a list to add an album.")?;
                let mut edits = editor
                    .manual_commands(list, cx)
                    .map_err(|(_, msg)| msg.to_owned())?;
                for field in &self.fields {
                    field.create(&editor.id, &mut edits, cx)?;
                }
                Ok(edits)
            }
            _ => Err("Choose an album first.".into()),
        }
    }
    fn area(&self) -> &Entity<TextareaState> {
        if self.tab == Tab::Links {
            &self.links
        } else {
            &self.source
        }
    }
}

impl Workspace {
    fn select_tab(&mut self, tab: Tab, w: &mut Window, cx: &mut Context<'_, Self>) {
        self.form.picking = false;
        self.form.discard = false;
        self.form.dismissing = None;
        self.form.error = None;
        let form = &mut self.form;
        if tab != form.tab {
            match form.tab {
                Tab::Manual => form.manual_destination = Some(form.destination.clone()),
                Tab::Links => form.link_destination = Some(form.destination.clone()),
                Tab::Import => form.import_destination = Some(form.destination.clone()),
                _ => (),
            }
            let saved = match tab {
                Tab::Manual => &form.manual_destination,
                Tab::Import => &form.import_destination,
                _ => &form.link_destination,
            };
            if let Some(dest) = saved {
                form.destination.clone_from(dest);
            }
        }
        self.form.tab = tab;
        self.dialog_scroll = ScrollHandle::new();
        if tab == Tab::Manual
            && self.form.manual.is_none()
            && let Some(p) = &self.page
        {
            self.form.manual = Editor::manual(self, p, w, cx);
            if let Ok(rows) = self.content_copy().all("field") {
                self.form.fields = rows
                    .iter()
                    .filter_map(|row| Field::deserialize(row).ok())
                    .map(|field| Entry::new(field, w, cx))
                    .collect();
            }
        }
        if matches!(tab, Tab::Links | Tab::Import) {
            self.form.area().update(cx, |v, cx| v.focus(w, cx));
        } else {
            self.dialog_focus.focus(w, cx);
        }
        cx.notify();
    }
    pub(super) fn pasted(&mut self, text: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_add() || self.dialog.is_some_and(|d| d != Dialog::Add) {
            return;
        }
        let doc = text.trim_start().starts_with(['{', '[']);
        if !doc && text.trim().is_empty() {
            return;
        }
        if self.dialog.is_none() {
            self.open(Dialog::Add, w, cx);
        }
        let incoming = if doc { Tab::Import } else { Tab::Links };
        self.select_tab(incoming, w, cx);
        let area = self.form.area().clone();
        if !area.read(cx).value().trim().is_empty() {
            self.form.error =
                Some("The earlier paste is still here. Select its text to replace it.".into());
            return;
        }
        self.form.destination = super::page::raw(&self.nav.current.id).into();
        if doc {
            self.form.options.clear();
        }
        area.update(cx, |v, cx| v.set_value(text.to_owned(), w, cx));
        if doc {
            self.check_list(cx);
        }
    }
    pub(super) fn dropped(
        &mut self,
        paths: &gpui_kit::ExternalPaths,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_add() || self.dialog.is_some_and(|d| d != Dialog::Add) {
            return;
        }
        let [path] = paths.paths() else { return };
        if path
            .extension()
            .is_none_or(|x| !x.eq_ignore_ascii_case("json"))
            || !path.is_file()
        {
            return;
        }
        let path = path.clone();
        let route = self.nav.current.id.clone();
        let read = cx.background_spawn(async move { std::fs::read_to_string(path) });
        cx.spawn_in(w, async move |view, cx| {
            let result = read.await;
            let _ = view.update_in(cx, |v, w, cx| {
                if v.nav.current.id == route {
                    if let Ok(text) = result {
                        v.pasted(&text, w, cx);
                    } else {
                        v.message = Some("Couldn’t read this album list.".into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }
    fn check_list(&mut self, cx: &mut Context<'_, Self>) {
        let text = self.form.source.read(cx).value();
        self.form.options.clear();
        match capture::checklist(&text, self.content_copy(), self.form.list()) {
            Ok(items) => {
                self.form.options = items;
                self.form.error = None;
            }
            Err(message) => self.form.error = Some(message),
        }
        cx.notify();
    }
    pub(super) fn submit_add(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.form.discard || self.form.picking {
            return;
        }
        match self.form.tab {
            Tab::Import if self.form.options.is_empty() => self.check_list(cx),
            Tab::Manual | Tab::Links | Tab::Import => self.add(w, cx),
            Tab::Details => self.save_details(w, cx),
            Tab::Results => (),
        }
    }
    fn save_details(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some((key, editor)) = &self.form.details {
            match editor.metadata(cx) {
                Ok(values) => self.decide(&key.clone(), Some(values), w, cx),
                Err((_, message)) => {
                    self.form.error = Some(message.to_owned());
                    cx.notify();
                }
            }
        }
    }
    fn check_draft_fields(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let Ok(rows) = self.content_copy().all("field") else {
            return false;
        };
        let latest = rows
            .iter()
            .filter_map(|row| Field::deserialize(row).ok())
            .collect::<Vec<_>>();
        let mut valid = true;
        self.form.fields.retain_mut(|entry| {
            let keep = latest.iter().any(|f| entry.matches(f));
            valid &= !entry.applied() || (keep && entry.reconcile(&latest));
            keep
        });
        for f in latest {
            if !self.form.fields.iter().any(|e| e.matches(&f)) {
                self.form.fields.push(Entry::new(f, w, cx));
            }
        }
        valid
    }
    fn add(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_add()
            || !self
                .scope()
                .items
                .get(&self.form.destination)
                .is_some_and(|i| i.albums() && !i.id.starts_with("shared/"))
        {
            self.form.error = Some("Choose an available destination.".into());
            cx.notify();
            return;
        }
        if self.form.tab == Tab::Manual && !self.check_draft_fields(w, cx) {
            self.form.error = Some("A field changed. Review your choices before saving.".into());
            cx.notify();
            return;
        }
        let mut rejected = Vec::new();
        let value = self.form.links.read(cx).value();
        let attempt = if self.form.tab == Tab::Links {
            capture::batch(&value, self.form.list(), &mut rejected)
        } else {
            self.form.prepare(cx)
        };
        let items = match attempt {
            Ok(items) => items,
            Err(error) => {
                self.form.error = Some(error);
                cx.notify();
                return;
            }
        };
        if self.library.demo.is_some() && self.form.tab != Tab::Manual {
            self.form.error = Some(
                "Sign in to capture links or import a list. Manual entry works in the demo.".into(),
            );
            cx.notify();
            return;
        }
        self.form.rejected = rejected.iter().map(|(_, msg)| msg.clone()).collect();
        self.form.submitted = items.first().map(|item| item.mutation_id.clone());
        if self.form.tab == Tab::Manual
            && let Some(prior) = self.form.replacing.take()
        {
            self.content_action(Action::ReplaceAttempt(prior, Some(items)));
        } else {
            self.content_action(Action::Edit(items));
        }
        match self.form.tab {
            Tab::Manual => {
                self.form.manual = None;
                self.form.fields.clear();
            }
            Tab::Links => {
                let left = rejected
                    .into_iter()
                    .map(|(line, _)| line)
                    .collect::<Vec<_>>()
                    .join("\n");
                self.form.links.update(cx, |v, cx| v.set_value(left, w, cx));
            }
            Tab::Import => {
                self.form.options.clear();
                self.form.source = area(w, cx);
            }
            _ => (),
        }

        if self.library.demo.is_some() {
            self.form.tab = Tab::Links;
            self.close(w, cx);
            return;
        }

        self.select_tab(Tab::Results, w, cx);
    }
    fn details_for(&mut self, id: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.form.details.as_ref().is_some_and(|(key, _)| key == id) {
            self.select_tab(Tab::Details, w, cx);
            return;
        }
        let Some(row) = self.form.results.iter().find(|r| r.id == id) else {
            return;
        };
        if let Some((key, existing)) = self.form.details.take() {
            self.form.paused.insert(key, existing);
        }
        if let Some(draft) = self.form.paused.remove(id) {
            self.form.details = Some((id.to_owned(), draft));
            self.select_tab(Tab::Details, w, cx);
            return;
        }
        let Some(mut editor) = self
            .page
            .as_ref()
            .and_then(|p| Editor::manual(self, p, w, cx))
        else {
            return;
        };
        editor.prefill(&row.outcome["candidates"][0]["prefill"]["values"], w, cx);
        self.form.details = Some((id.to_owned(), editor));
        self.select_tab(Tab::Details, w, cx);
    }
    fn decide(
        &mut self,
        id: &str,
        choice: Option<Value>,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(row) = self.form.results.iter().find(|r| r.id == id) else {
            return;
        };
        match row.answer(choice) {
            Ok(next) => {
                self.form.submitted = Some(next.mutation_id.clone());
                self.content_action(Action::CaptureAnswer(id.to_owned(), Box::new(next)));
                self.form.paused.remove(id);
                if self.form.details.as_ref().is_some_and(|(key, _)| key == id) {
                    self.form.details = None;
                }
                self.select_tab(Tab::Results, w, cx);
            }
            Err(message) => {
                self.form.error = Some(message);
                cx.notify();
            }
        }
    }
    fn choose_destination(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        body = body.child(
            style::input(&self.form.search)
                .id("dest-query")
                .accessibility_label("Find a list"),
        );
        let query = self.form.search.read(cx).value();
        body = body.child(note("Find a list"));
        let mut places = self
            .scope()
            .items
            .values()
            .filter(|item| item.albums() && !item.id.starts_with("shared/"))
            .map(|item| {
                let path = self
                    .scope()
                    .path(&item.id)
                    .into_iter()
                    .map(|i| i.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" / ");
                (item.id.clone(), path)
            })
            .filter(|(_, path)| query.split_whitespace().all(|word| matches(word, path)))
            .collect::<Vec<_>>();
        places.sort_by(|a, b| a.1.cmp(&b.1));
        for (id, path) in places {
            let active = id == self.form.destination;
            body = body.child(
                div()
                    .id(format!("to-{id}"))
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                    .cursor_pointer()
                    .rounded_md()
                    .p(px(6.))
                    .when(active, |d| d.bg(rgb(style::BG_SELECTED)))
                    .child(path)
                    .hover(|d| d.bg(rgb(style::BG_HOVER)))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.form.destination.clone_from(&id);
                        v.form.picking = false;
                        v.form.options.clear();
                        v.dialog_scroll = ScrollHandle::new();
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        body
    }

    fn add_tabs(&self, cx: &Context<'_, Self>) -> Div {
        let form = &self.form;
        let options = [
            (Tab::Links, "Links"),
            (Tab::Import, "Album list"),
            (Tab::Manual, "Manual"),
            (Tab::Results, "Results"),
        ];
        let active = options
            .iter()
            .position(|&(t, _)| t == form.tab)
            .unwrap_or_default();
        let mut tabs = super::motion::indicator(super::controls::segmented(), "add-tabs", active)
            .w_full()
            .mb(px(6.));
        for (tab, name) in options {
            tabs = tabs.child(
                super::controls::segment(name.into(), name, "", tab == form.tab)
                    .on_click(cx.listener(move |v, _, w, cx| v.select_tab(tab, w, cx)))
                    .test_support(),
            );
        }

        tabs
    }
    fn destination_button(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let form = &self.form;
        let name = self
            .scope()
            .items
            .get(&form.destination)
            .map_or_else(|| "Choose a list".into(), |item| item.name.clone());
        body = body.child(
            super::toolbar::destination("Destination", "Add to", &name)
                .on_click(cx.listener(|v, _, w, cx| {
                    v.form.picking = true;
                    v.form.search.update(cx, |q, cx| {
                        q.set_value("", w, cx);
                        q.focus(w, cx);
                    });
                    cx.notify();
                }))
                .test_support(),
        );

        body
    }
    pub(super) fn add_dialog(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let form = &self.form;
        if form.picking {
            return self.choose_destination(body, cx);
        }
        if form.tab == Tab::Details {
            return self.enter_details(body, cx);
        }
        body = body.child(self.add_tabs(cx));
        if form.tab == Tab::Results {
            return self.results(body, cx);
        }
        body = self.destination_button(body, cx);
        match form.tab {
            Tab::Links => {
                body = body
                    .child(note("One album or track link per line, up to 200."))
                    .child(
                        style::textarea(&form.links)
                            .id("links-paste")
                            .accessibility_label("Streaming links")
                            .h(px(155.)),
                    );
            }
            Tab::Import if form.options.is_empty() => {
                body = body
                    .child(note("Paste a Tonaris album list or drop a JSON file here."))
                    .child(
                        style::textarea(&form.source)
                            .id("import-paste")
                            .accessibility_label("Album list JSON")
                            .h(px(155.)),
                    );
                return self.add_error(body).child(
                    super::controls::action("Check list", "Check list")
                        .on_click(cx.listener(|v, _, _, cx| v.check_list(cx)))
                        .test_support(),
                );
            }
            Tab::Import => {
                body = body.child(self.checks(cx));
            }
            Tab::Manual => {
                if let Some(editor) = &form.manual {
                    body = body.child(editor.full_form(
                        div().flex().flex_col().gap(px(10.)),
                        cx,
                        false,
                    ));
                    if !form.fields.is_empty() {
                        body = body.child(note("Custom fields"));
                    }
                    for (i, field) in form.fields.iter().enumerate() {
                        body = body.child(field.render(i, cx));
                    }
                }
            }
            _ => (),
        }
        body
    }
    pub(super) fn add_actions(&self, cx: &Context<'_, Self>) -> Option<Div> {
        let form = &self.form;
        if form.picking {
            return None;
        }
        let has_input = match form.tab {
            Tab::Links => !form.links.read(cx).value().is_empty(),
            Tab::Import => !form.options.is_empty(),
            Tab::Manual => {
                form.manual.as_ref().is_some_and(|e| e.started(cx))
                    || form.fields.iter().any(Entry::applied)
            }
            _ => return None,
        };
        let enabled = match form.tab {
            Tab::Links => !form.links.read(cx).value().trim().is_empty(),
            Tab::Import => form.options.iter().any(|o| o.selected),
            _ => has_input,
        };
        let label = match form.tab {
            Tab::Links => "Add links".to_owned(),
            Tab::Import if !form.options.is_empty() => format!(
                "Add {} albums",
                form.options.iter().filter(|o| o.selected).count()
            ),
            Tab::Manual => "Add album".to_owned(),
            _ => return None,
        };
        let row = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_end()
            .gap(px(12.));
        if form.discard {
            return Some(
                row.child(note("Discard this draft?"))
                    .child(
                        button("Keep draft")
                            .child("Keep draft")
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.form.discard = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        button("Discard draft")
                            .child("Discard")
                            .text_color(rgb(style::FG_PRIMARY))
                            .on_click(cx.listener(|v, _, w, cx| {
                                match v.form.tab {
                                    Tab::Links => v.form.links = area(w, cx),
                                    Tab::Import => {
                                        v.form.source = area(w, cx);
                                        v.form.options.clear();
                                    }
                                    Tab::Manual => {
                                        v.form.replacing = None;
                                        v.form.manual = None;
                                        v.form.fields.clear();
                                    }
                                    _ => (),
                                }
                                v.select_tab(v.form.tab, w, cx);
                            })),
                    ),
            );
        }
        Some(
            row.child(self.add_error(div().flex_1().min_w_0()))
                .when(has_input, |row| {
                    row.child(button("Clear draft").child("Clear").px(px(6.)).on_click(
                        cx.listener(|v, _, _, cx| {
                            v.form.discard = true;
                            cx.notify();
                        }),
                    ))
                })
                .child(
                    super::toolbar::primary("Submit albums", label, enabled)
                        .when(enabled, |d| {
                            d.on_click(cx.listener(|v, _, w, cx| v.add(w, cx)))
                        })
                        .test_support(),
                ),
        )
    }
    fn add_error(&self, body: Div) -> Div {
        body.when_some(self.form.error.clone(), |d, message| {
            d.child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(style::icon("CircleAlert", style::DANGER))
                    .child(note(message).flex_1().min_w_0()),
            )
        })
    }
    fn checks(&self, cx: &Context<'_, Self>) -> Div {
        let mut choices = div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .id("choices")
            .max_h(px(310.))
            .overflow_y_scroll();
        for (i, choice) in self.form.options.iter().enumerate() {
            choices = choices.child(
                div()
                    .id(format!("import-{i}"))
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                    .flex()
                    .cursor_pointer()
                    .gap(px(9.))
                    .p(px(4.))
                    .role(gpui_kit::Role::CheckBox)
                    .aria_label(choice.item.details.title.clone())
                    .aria_toggled(choice.selected.into())
                    .items_center()
                    .rounded_md()
                    .hover(|h| h.bg(rgb(style::BG_HOVER)))
                    .child(super::controls::checkmark(choice.selected))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .child(choice.item.details.title.clone())
                            .child(note(choice.item.details.artist_credit.clone())),
                    )
                    .when(choice.existing, |d| d.child(note("Already in list")))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(option) = v.form.options.get_mut(i) {
                            option.selected = !option.selected;
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        div()
            .child(choices)
            .child(
                button("Edit JSON")
                    .child("Edit JSON")
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.form.options.clear();
                        cx.notify();
                    })),
            )
    }
}

impl Workspace {
    pub(super) fn show_results(&mut self, route: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        self.go(route, w, cx);
        if self.nav.current.id == route && self.can_add() {
            self.open(Dialog::Add, w, cx);
            self.form.tab = Tab::Results;
        }
    }
    fn results(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let form = &self.form;
        let current = form
            .submitted
            .as_ref()
            .and_then(|id| form.results.iter().find(|row| &row.id == id))
            .or_else(|| form.results.last());
        if let Some(row) = current {
            let range = form.results.iter().filter(|r| r.report == row.report);
            let total = range.clone().count();
            let count = range.filter(|r| !r.pending()).count();
            body = body.child(note(format!("{count} of {total} processed")));
        } else {
            return body.child(note(if form.submitted.is_some() {
                "Saving…"
            } else {
                "No additions yet."
            }));
        }
        body = self.add_error(body);
        if !form.rejected.is_empty() {
            body = body.child(note("These lines are still in Links."));
            for reason in &form.rejected {
                body = body.child(note(reason.clone()));
            }
        }
        let mut rows = form
            .results
            .iter()
            .filter(|r| {
                current.is_some_and(|c| c.report == r.report)
                    || r.stage != Stage::Confirmed
                    || r.has_kept()
            })
            .collect::<Vec<_>>();
        rows.sort_by_key(|r| current.is_none_or(|c| c.report != r.report));
        for row in rows {
            body = body.child(self.result_row(row, cx));
        }
        body
    }
    fn result_row(&self, row: &ResultRow, cx: &Context<'_, Self>) -> Div {
        let key = row.id.clone();
        let mut item = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .py(px(8.))
            .border_t_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .child(div().truncate().child(row.title.clone()))
            .child(note(row.status().to_owned()));
        if row.capture && row.stage == Stage::NeedsInput {
            let multiple = row.outcome["need"] == "match";
            if multiple && let Some(options) = row.outcome["candidates"].as_array() {
                for option in options {
                    if let (Some(name), Some(group)) =
                        (option["title"].as_str(), option["releaseGroupId"].as_str())
                    {
                        let old = key.clone();
                        let selected = group.to_owned();
                        let mut candidate = div()
                            .id(format!("match-{group}-{key}"))
                            .focusable()
                            .tab_stop(true)
                            .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .py(px(6.))
                            .px(px(8.))
                            .rounded_md()
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(style::BG_SELECTED)));
                        if let Some(album) = option["albumId"].as_str().and_then(|id| {
                            self.content_copy()
                                .record::<tonaris_sync::core::wire::Album>("album", id)
                                .ok()
                                .flatten()
                        }) {
                            candidate = candidate
                                .child(self.covers.sleeve(&album, 36.))
                                .child(div().flex_1().child(album.title.clone()).child(note(
                                    format!(
                                        "{} · {}",
                                        album.artist_credit,
                                        super::content::year(&album)
                                    ),
                                )))
                                .child(note("Already saved"));
                        } else {
                            candidate = candidate.child(name.to_owned());
                        }
                        item = item.child(
                            candidate
                                .on_click(cx.listener(move |v, _, w, cx| {
                                    v.decide(&old, Some(json!(selected)), w, cx);
                                }))
                                .test_support(),
                        );
                    }
                }
            }
            let label = if multiple {
                "None of these"
            } else {
                "Enter details"
            };
            item = item.child(
                button(label)
                    .child(label)
                    .on_click(cx.listener(move |v, _, w, cx| v.details_for(&key, w, cx)))
                    .test_support(),
            );
        }
        if matches!(row.stage, Stage::Failed | Stage::NeedsInput) || row.has_kept() {
            item = self.result_actions(item, row, cx);
        }
        div().child(div().id(format!("result-{}", row.id)).child(item))
    }

    fn manual_fallback(&mut self, id: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.form.replacing.as_deref() == Some(id) {
            self.select_tab(Tab::Manual, w, cx);
            return;
        }
        if self.form.manual.as_ref().is_some_and(|e| e.started(cx))
            || self.form.fields.iter().any(Entry::applied)
        {
            self.form.error = Some("Finish or clear your draft in Manual first.".into());
            cx.notify();
            return;
        }
        let Some(row) = self.form.results.iter().find(|r| r.id == id) else {
            return;
        };
        let link = row.title.clone();
        let destination = row.args["listId"].as_str().unwrap_or("unsorted").to_owned();
        self.select_tab(Tab::Manual, w, cx);
        self.form.destination = destination;
        if let Some(editor) = &mut self.form.manual {
            editor.include_link(&link, w, cx);
            self.form.replacing = Some(id.to_owned());
        }
    }

    fn result_actions(&self, mut item: Div, row: &ResultRow, cx: &Context<'_, Self>) -> Div {
        let mut actions = div().flex().gap(px(8.));
        let key = row.id.clone();
        if self.form.replacing.as_ref() == Some(&key) {
            return item.child(
                button("Resume manual")
                    .child("Continue in Manual")
                    .on_click(cx.listener(|v, _, w, cx| v.select_tab(Tab::Manual, w, cx))),
            );
        }
        if row.stage == Stage::Failed {
            let failed = key.clone();
            let capture = row.capture;
            actions = actions.child(
                button("Retry")
                    .child("Retry")
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if capture {
                            v.decide(&failed, None, w, cx);
                        } else {
                            v.content_action(Action::ReplaceAttempt(failed.clone(), None));
                        }
                    }))
                    .test_support(),
            );
            if row.capture {
                let failed = key.clone();
                actions = actions.child(
                    button("Enter manually")
                        .child("Enter manually")
                        .on_click(cx.listener(move |v, _, w, cx| v.manual_fallback(&failed, w, cx)))
                        .test_support(),
                );
            }
        }
        if let Some(next) = row.kept() {
            let kept = &row.outcome["result"]["keptLink"];
            for (name, k) in [("Kept", "kept"), ("Pasted", "pasted")] {
                if let Some(url) = kept[k].as_str() {
                    item = item.child(note(format!("{name}  {url}")));
                }
            }
            let old = key.clone();
            actions = actions.child(
                button("Replace link")
                    .child("Use pasted link")
                    .on_click(cx.listener(move |v, _, _, _| {
                        v.content_action(Action::ReplaceAttempt(
                            old.clone(),
                            Some(vec![next.clone()]),
                        ));
                    }))
                    .test_support(),
            );
        }
        let confirm = self.form.dismissing.as_ref() == Some(&key);
        let kept = row.has_kept();
        let label = if kept {
            "Keep saved link"
        } else if confirm {
            "Confirm dismissal"
        } else {
            "Dismiss"
        };
        actions = actions.child(
            button("Dismiss")
                .child(label)
                .on_click(cx.listener(move |v, _, _, cx| {
                    if !confirm && !kept {
                        v.form.dismissing = Some(key.clone());
                    } else {
                        v.form.dismissing = None;
                        v.form.paused.remove(&key);
                        if v.form.details.as_ref().is_some_and(|(k, _)| *k == key) {
                            v.form.details = None;
                        }
                        v.content_action(Action::ReplaceAttempt(key.clone(), Some(vec![])));
                    }
                    cx.notify();
                }))
                .test_support(),
        );
        if confirm {
            actions = actions.child(button("Cancel dismissal").child("Cancel").on_click(
                cx.listener(|v, _, _, cx| {
                    v.form.dismissing = None;
                    cx.notify();
                }),
            ));
        }
        item.child(actions)
    }

    fn enter_details(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let Some((id, e)) = &self.form.details else {
            return body;
        };
        let Some(row) = self.form.results.iter().find(|r| r.id == *id) else {
            return body.child(note("This request is no longer waiting."));
        };

        let hints = &row.outcome["candidates"][0];
        body = body
            .child(note(
                hints["reason"]
                    .as_str()
                    .unwrap_or("Enter this album’s details. The link is kept.")
                    .to_owned(),
            ))
            .child(div().truncate().child(row.title.clone()));
        if let Some(source) = hints["prefill"]["source"].as_str() {
            body = body.child(note(format!("Suggestions from {source}")));
        }
        body = body.child(e.full_form(div().flex().flex_col().gap(px(9.)), cx, true));
        self.add_error(body)
            .child(
                button("Save details")
                    .child("Save details")
                    .bg(rgb(style::BG_SELECTED))
                    .on_click(cx.listener(|v, _, w, cx| v.save_details(w, cx)))
                    .test_support(),
            )
            .child(
                button("Back to results")
                    .child("Back to results")
                    .on_click(cx.listener(|v, _, w, cx| v.select_tab(Tab::Results, w, cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{backend::DemoBackend, startup::Library};
    use anyhow::Context as _;
    use gpui_kit::{TestAppContext, size, test::TestWindowExt as _};
    use tokio::sync::mpsc;

    #[gpui_kit::test]
    fn tab_between_album_fields(cx: &mut TestAppContext) {
        let run = tab_fields(cx);
        assert!(run.is_ok(), "{run:?}");
    }
    fn tab_fields(cx: &mut TestAppContext) -> anyhow::Result<()> {
        let (shell, window, _events) = super::super::tests::demo_window_at(cx, false, 960., 680.)?;
        cx.update_window(window, |_, w, cx| {
            w.activate_window();
            w.render_frame(cx);
            w.press("c", cx);
            w.render_frame(cx);
            w.click("Manual", cx);
            w.render_frame(cx);
            w.click("description", cx);
            w.input("Sleeve notes", cx);
            w.press("tab", cx);
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            let area = shell.read(cx).dialog_scroll.bounds();
            let url = w.find_all("edit-artworkUrl")[0].bounds();
            w.input("https://example.com/art", cx);
            w.render_frame(cx);
            assert_eq!(
                w.find_all("edit-artworkUrl")[0].value(),
                Some("https://example.com/art")
            );
            assert!(url.bottom() <= area.bottom(), "{url:?} vs {area:?}");
            w.press("shift-tab", cx);
            w.input("!", cx);
            w.render_frame(cx);
            assert_eq!(w.find_all("description")[0].value(), Some("Sleeve notes!"));
        })?;
        Ok(())
    }
    #[gpui_kit::test]
    fn native_add_dialog(cx: &mut TestAppContext) {
        let run = exercise(cx);
        assert!(run.is_ok(), "{run:?}");
    }
    fn exercise(cx: &mut TestAppContext) -> anyhow::Result<()> {
        cx.update(crate::init)?;
        let demo = DemoBackend::open()?;
        let (sender, mut actions) = mpsc::unbounded_channel();
        let mut view = None;
        let win = cx.open_window(size(px(1280.), px(860.)), |w, cx| {
            let shell = cx.new(|cx| Workspace::new(Library::demo(&demo), sender, w, cx));
            view = Some(shell.clone());
            gpui_kit::base::Root::new(shell, w, cx)
        });
        let shell = view.context("workspace")?;
        cx.run_until_parked();
        cx.update_window(win.into(), |_, w, cx| -> anyhow::Result<()> {
            w.render_frame(cx);
            w.press("c", cx);
            w.render_frame(cx);
            w.press(
                if cx.platform_info().is_mac() {
                    "cmd-enter"
                } else {
                    "ctrl-enter"
                },
                cx,
            );
            w.render_frame(cx);
            assert_eq!(
                shell.read(cx).form.error.as_deref(),
                Some("Paste an album or track link.")
            );
            w.click("Destination", cx);
            w.render_frame(cx);
            w.click("to-unsorted", cx);
            w.render_frame(cx);
            assert!(shell.read(cx).form.list().is_none());
            w.click("Manual", cx);
            w.render_frame(cx);
            shell.update(cx, |v, cx| v.add(w, cx));
            assert_eq!(shell.read(cx).form.error.as_deref(), Some("Enter a title."));
            shell.update(cx, |v, cx| -> anyhow::Result<()> {
                let e = v.form.manual.as_ref().context("missing manual")?;
                for (name, value) in [
                    ("title", "New album"),
                    ("artistCredit", "Artist"),
                    ("recordingYearStart", "1981"),
                ] {
                    e.set(name, value.into(), w, cx);
                }
                v.add(w, cx);
                assert!(v.dialog.is_none(), "{:?}", v.form.error);
                Ok(())
            })?;
            Ok(())
        })??;
        let edits = super::super::tests::take_edits(&mut actions)?;
        assert_eq!(edits.len(), 1);
        assert_eq!(json!(edits[0])["name"], "album.create");
        assert!(json!(edits[0])["args"]["listId"].is_null());
        cx.update_window(win.into(), |_, w, cx| -> anyhow::Result<()> {
            shell.update(cx, |v, cx| {
                v.library.demo = None;
                v.pasted("https://example.org/", w, cx);
                v.add(w, cx);
                assert!(v.form.error.is_some());
                v.pasted(&capture::DOCUMENT.replace("1978", "invalid"), w, cx);
                assert!(v.form.options.is_empty());
                assert!(
                    v.form
                        .error
                        .as_ref()
                        .is_some_and(|s| s.contains("Imported"))
                );
                v.form
                    .source
                    .update(cx, |f, cx| f.set_value(capture::DOCUMENT, w, cx));
                v.check_list(cx);
            });
            w.render_frame(cx);
            w.click("import-0", cx);
            assert!(!shell.read(cx).form.options[0].selected);
            w.render_frame(cx);
            w.click("import-0", cx);
            w.render_frame(cx);
            w.click("Submit albums", cx);
            Ok(())
        })??;
        assert_eq!(
            json!(super::super::tests::take_edits(&mut actions)?[0])["name"],
            "album.import"
        );
        cx.update_window(win.into(), |_, w, cx| test_answers(&shell, w, cx))??;
        let mut items = Vec::new();
        while let Ok(event) = actions.try_recv() {
            if let Action::CaptureAnswer(_, next) = event {
                items.push(json!(next));
            }
        }
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["args"]["releaseGroupId"], "group");
        assert_eq!(items[1]["args"]["details"]["title"], "Offered");
        Ok(())
    }
    fn test_answers(shell: &Entity<Workspace>, w: &mut Window, cx: &mut App) -> anyhow::Result<()> {
        for need in ["match", "details"] {
            let outcome = json!({"status":"needs_input","need":need,"candidates":[{"title":"Candidate","releaseGroupId":"group","prefill":{"source":"musicbrainz","values":{"title":"Offered","artistCredit":"Name","originalYear":1980}}}]});
            shell.update(cx,|v,_|v.form.results=vec![ResultRow{id:"original".into(),report:"report".into(),stage:Stage::NeedsInput,title:"Choice".into(),args:json!({"link":"https://tidal.com/album/1","albumId":"album","listId":null}),outcome,capture:true}]);
            w.render_frame(cx);
            if need == "match" {
                w.click("match-group-original", cx);
            } else {
                w.click("Enter details", cx);
                w.render_frame(cx);
                let (_, e) = shell.read(cx).form.details.as_ref().context("offer")?;
                assert_eq!(e.value("title", cx), "Offered");
                shell.update(cx, |v, cx| -> anyhow::Result<()> {
                    let mut other = ResultRow {
                        id: "other".into(),
                        report: "report".into(),
                        stage: Stage::NeedsInput,
                        title: "Elsewhere".into(),
                        args: json!({}),
                        outcome: v.form.results[0].outcome.clone(),
                        capture: true,
                    };
                    other.outcome["candidates"][0]["prefill"]["values"]["title"] = json!("Another");
                    v.form.results.push(other);
                    v.details_for("other", w, cx);
                    v.form
                        .details
                        .as_ref()
                        .context("other")?
                        .1
                        .set("title", "Draft".into(), w, cx);
                    v.details_for("original", w, cx);
                    assert_eq!(
                        v.form
                            .details
                            .as_ref()
                            .context("original")?
                            .1
                            .value("title", cx),
                        "Offered"
                    );
                    Ok(())
                })?;
                w.render_frame(cx);
                w.click("Save details", cx);
                shell.update(cx, |v, cx| -> anyhow::Result<()> {
                    v.details_for("other", w, cx);
                    assert_eq!(
                        v.form
                            .details
                            .as_ref()
                            .context("other")?
                            .1
                            .value("title", cx),
                        "Draft"
                    );
                    v.select_tab(Tab::Manual, w, cx);
                    v.form.destination = "unsorted".into();
                    v.form
                        .manual
                        .as_ref()
                        .context("manual")?
                        .set("title", "Keep me".into(), w, cx);
                    v.form.links = area(w, cx);
                    v.close(w, cx);
                    v.pasted("https://tidal.com/album/1", w, cx);
                    assert_eq!(v.form.destination, v.nav.current.id);
                    v.select_tab(Tab::Manual, w, cx);
                    assert_eq!(v.form.destination, "unsorted");
                    assert_eq!(
                        v.form.manual.as_ref().context("manual")?.value("title", cx),
                        "Keep me"
                    );
                    Ok(())
                })?;
            }
        }
        Ok(())
    }
}
