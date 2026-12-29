use super::{
    Workspace,
    content::{note, release},
    page::{self, Page},
    service::label,
    toolbar::button,
};
use crate::{startup::Action, style};
use gpui_cn::{InputEvent, InputState, TextareaState};
use gpui_kit::{
    App, Div, Entity, Focusable as _, TestSupportExt as _, Window, div, prelude::*, px, rgb,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use tonaris_sync::core::{
    ids::Ids,
    import::{Reason, validate_album},
    links::{LinkError, parse_link, services_in_order},
    normalize::{SearchText, latin_key},
    tables::{MAX_DESCRIPTION_LENGTH, MAX_NAME_LENGTH},
    wire::{CommandAlbumImportArgsDetails as Details, Mutation, Service},
};

type Check<T> = Result<T, (&'static str, &'static str)>;
const ERROR: (&str, &str) = ("", "Couldn’t prepare this edit.");
const LINK: (&str, &str) = (
    "",
    "Paste an album, track or playlist link for this service.",
);
const YEARS: [&str; 3] = ["originalYear", "recordingYearStart", "recordingYearEnd"];

struct Stream {
    service: Service,
    old: Option<String>,
    hidden: bool,
}
impl Stream {
    fn key(&self) -> &str {
        self.service.as_str()
    }
    fn pending(&self) -> bool {
        self.old
            .as_ref()
            .is_some_and(|url| matches!(parse_link(url), Err(LinkError::Short(_))))
    }
    fn checked(&self, input: &str) -> Check<String> {
        let key = Service::ALL
            .iter()
            .find(|key| **key == self.service)
            .map_or("", Service::as_str);
        if self.pending() {
            return Err((
                key,
                "Wait for the short link to sync, then reopen the album.",
            ));
        }
        if input.is_empty() {
            return Ok(String::new());
        }
        match parse_link(input) {
            Ok(parsed) if parsed.service == self.service => Ok(parsed.url),
            Err(LinkError::Short(url)) if self.service == Service::Spotify => Ok(url),
            _ => Err((key, LINK.1)),
        }
    }
    fn validate(&self, text: &str) -> bool {
        self.old.as_deref().unwrap_or_default() == text || self.checked(text).is_ok()
    }
}
pub(super) struct Editor {
    pub id: String,
    pub route: String,
    pub detached: bool,
    pub album: bool,
    pub inline: Option<&'static str>,
    base: Value,
    fields: BTreeMap<String, Entity<InputState>>,
    description: Entity<TextareaState>,
    kind: Value,
    live: Value,
    streams: Vec<Stream>,
    show_all: bool,
    shown: usize,
    paths: Vec<(String, SearchText, String)>,
    lists: BTreeSet<String>,
    initial: BTreeSet<String>,
    pub error: Option<(&'static str, &'static str)>,
}
fn text(v: &Value) -> String {
    v.as_str().map_or_else(
        || v.as_u64().map_or_default(|y| y.to_string()),
        str::to_owned,
    )
}
impl Workspace {
    // The text control scrolls its own caret. Bring the surrounding field and label
    // into the visible part of a long form once, when focus moves there.
    fn reveal_field(&self, bounds: gpui_kit::Bounds<gpui_kit::Pixels>) {
        let scroll = if self.dialog.is_some() {
            &self.dialog_scroll
        } else if self.nav.current.id == "settings" {
            &self.scroll
        } else if self
            .inspector
            .editor
            .as_ref()
            .is_some_and(|e| e.inline.is_none())
        {
            &self.inspector.scroll
        } else {
            return;
        };
        let frame = scroll.bounds();
        if bounds.size.height <= px(0.) || frame.size.height <= px(0.) {
            return;
        }
        let delta = if bounds.top() < frame.top() + px(8.) {
            frame.top() - bounds.top() + px(30.)
        } else if bounds.bottom() > frame.bottom() - px(8.) {
            frame.bottom() - bounds.bottom() - px(16.)
        } else {
            return;
        };
        let mut offset = scroll.offset();
        offset.y += delta;
        scroll.set_offset(offset);
    }
}
pub(super) fn input(
    value: String,
    w: &mut Window,
    cx: &mut Context<'_, Workspace>,
) -> Entity<InputState> {
    let input = cx.new(|cx| InputState::new(w, cx).default_value(value));
    cx.subscribe_in(&input, w, |view, field, event: &InputEvent, w, cx| {
        if matches!(event, InputEvent::Focus) {
            view.reveal_field(field.read(cx).input_bounds());
            cx.notify();
        }
        if matches!(event, InputEvent::Change) {
            cx.notify();
        }
        if matches!(event, InputEvent::PressEnter { .. })
            && view.dialog.is_none()
            && view
                .inspector
                .editor
                .as_ref()
                .is_some_and(|e| e.inline.is_some())
        {
            view.finish_editor(w, cx);
        }
    })
    .detach();
    input
}
fn year(s: &str, key: &'static str) -> Check<Option<u64>> {
    if s.is_empty() {
        return Ok(None);
    }
    s.parse()
        .ok()
        .filter(|n| (1..=9999).contains(n))
        .map(Some)
        .ok_or((key, "Use a year from 1 to 9999."))
}

impl Editor {
    pub(super) fn manual(
        view: &Workspace,
        p: &Page,
        w: &mut Window,
        cx: &mut Context<'_, Workspace>,
    ) -> Option<Self> {
        Self::new(view, p, "", None, w, cx)
    }
    fn new(
        view: &Workspace,
        p: &Page,
        id: &str,
        inline: Option<&'static str>,
        w: &mut Window,
        cx: &mut Context<'_, Workspace>,
    ) -> Option<Self> {
        let album = p.albums.get(id);
        let creating = id.is_empty();
        let base = if creating {
            json!({"releaseType":"album","isLive":false})
        } else if let Some(a) = album {
            serde_json::to_value(a).ok()?
        } else {
            view.content_copy().record("container", id).ok()??
        };
        let mut fields = BTreeMap::new();
        let mut streams = vec![];
        let mut lists = BTreeSet::new();
        if creating || album.is_some() {
            for key in ["title", "artistCredit", "artworkUrl"]
                .into_iter()
                .chain(YEARS)
            {
                fields.insert(key.into(), input(text(&base[key]), w, cx));
            }
            let services: Vec<Service> =
                serde_json::from_value(p.defaults["serviceOrder"].clone()).unwrap_or_default();
            let hidden: Vec<Service> =
                serde_json::from_value(p.defaults["hiddenServices"].clone()).unwrap_or_default();
            for service in services_in_order(&services) {
                let old = p
                    .links
                    .get(id)
                    .and_then(|links| links.iter().find(|l| l.service == *service))
                    .map(|l| l.url.clone());
                fields.insert(
                    service.as_str().into(),
                    input(old.clone().unwrap_or_default(), w, cx),
                );
                streams.push(Stream {
                    service: service.clone(),
                    hidden: old.is_none() && hidden.contains(service),
                    old,
                });
            }
            fields.insert("filter".into(), input(String::new(), w, cx));
            if !creating {
                for row in &*view.content_copy().memberships(id).ok()? {
                    lists.insert(row["listId"].as_str()?.to_owned());
                }
            }
        } else {
            fields.insert("name".into(), input(text(&base["name"]), w, cx));
        }
        let description = cx.new(|cx| {
            TextareaState::new(w, cx)
                .rows(4)
                .default_value(text(&base["description"]))
        });
        cx.subscribe(&description, |view, field, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Focus) {
                view.reveal_field(field.read(cx).input_bounds());
            }
            cx.notify();
        })
        .detach();
        let paths = if album.is_some() && inline.is_none() {
            Self::list_paths(view, &lists)
        } else {
            Vec::new()
        };
        Some(Self {
            id: if creating {
                Ids::default().generate().ok()?.to_string()
            } else {
                id.to_owned()
            },
            route: p.route.clone(),
            detached: false,
            paths,
            album: creating || album.is_some(),
            kind: base["releaseType"].clone(),
            live: base["isLive"].clone(),
            base,
            fields,
            description,
            streams,
            show_all: false,
            shown: 50,
            initial: lists.clone(),
            lists,
            inline,
            error: None,
        })
    }
    fn list_paths(view: &Workspace, lists: &BTreeSet<String>) -> Vec<(String, SearchText, String)> {
        let mut paths = Vec::new();
        for i in view
            .scope()
            .items
            .values()
            .filter(|i| i.kind.is_some() && i.albums() && !i.id.starts_with("shared/"))
        {
            let path = view
                .scope()
                .path(&i.id)
                .into_iter()
                .skip(usize::from(view.shared_root().is_none()))
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(" / ");
            paths.push((i.id.clone(), SearchText::new(&path), path));
        }
        paths.sort_by(|(a, ka, _), (b, kb, _)| {
            lists
                .contains(b)
                .cmp(&lists.contains(a))
                .then(ka.key.cmp(&kb.key))
        });
        paths
    }
    // Never keep a remote base, other memberships or unchanged owner values.
    pub(super) fn take_input(&self, cx: &App, lines: &mut Vec<String>) {
        for (key, f) in &self.fields {
            let raw = f.read(cx).value();
            let original = self
                .streams
                .iter()
                .find(|s| s.key() == key)
                .and_then(|s| s.old.clone())
                .unwrap_or_else(|| text(&self.base[key]));
            if key != "filter" && !raw.is_empty() && raw.as_ref() != original {
                lines.push(format!("{key} · {raw}"));
            }
        }
        let description = self.description.read(cx).value();
        if !description.is_empty() && description.as_ref() != text(&self.base["description"]) {
            lines.push(description.to_string());
        }
        for (name, value) in [("releaseType", &self.kind), ("isLive", &self.live)] {
            if value != &self.base[name] {
                lines.push(format!("{name} · {value}"));
            }
        }
    }
    pub(super) fn started(&self, cx: &App) -> bool {
        self.fields.values().any(|f| !f.read(cx).value().is_empty())
            || !self.description.read(cx).value().is_empty()
            || self.kind != self.base["releaseType"]
            || self.live != self.base["isLive"]
    }
    pub fn value(&self, key: &str, cx: &App) -> String {
        self.fields.get(key).map_or_default(|f| {
            let raw = f.read(cx).value();
            if self.base[key] == raw.as_ref() {
                raw.to_string()
            } else {
                raw.trim().to_owned()
            }
        })
    }
    pub fn set(&self, key: &str, s: String, w: &mut Window, cx: &mut App) {
        if let Some(field) = self.fields.get(key) {
            field.update(cx, |v, cx| v.set_value(s, w, cx));
        }
    }
    pub(super) fn include_link(&mut self, url: &str, w: &mut Window, cx: &mut App) {
        let service = match parse_link(url) {
            Ok(link) => link.service,
            Err(LinkError::Short(_)) => Service::Spotify,
            Err(LinkError::Unsupported) => return,
        };
        self.show_all = true;
        self.set(service.as_str(), url.to_owned(), w, cx);
    }
    pub fn focused(&self, w: &Window, cx: &App) -> bool {
        self.fields
            .values()
            .any(|f| f.read(cx).focus_handle(cx).is_focused(w))
            || self.description.read(cx).focus_handle(cx).is_focused(w)
    }
    fn focus(&self, key: &str, w: &mut Window, cx: &mut App) {
        if key == "description" {
            self.description.update(cx, |v, cx| v.focus(w, cx));
        } else if let Some(field) = self.fields.get(key) {
            field.update(cx, |v, cx| v.focus(w, cx));
        }
    }
    pub(super) fn prefill(&mut self, values: &Value, w: &mut Window, cx: &mut App) {
        for key in ["title", "artistCredit"].into_iter().chain(YEARS) {
            self.set(key, text(&values[key]), w, cx);
        }
        if values["releaseType"].is_string() {
            self.kind = values["releaseType"].clone();
        }
        self.live = values["isLive"].as_bool().unwrap_or(false).into();
    }
    pub(super) fn manual_commands(&self, list: Option<&str>, cx: &App) -> Check<Vec<Mutation>> {
        let mut args = self.metadata(cx)?;
        args["id"] = json!(self.id);
        args["listId"] = json!(list);
        let create = super::capture::command("album.create", args).map_err(|_| ERROR)?;
        let mut edits = vec![create];
        edits.extend(
            self.edits(cx)?.into_iter().filter(|m| {
                !matches!(m.command, tonaris_sync::core::wire::Command::AlbumUpdate(_))
            }),
        );
        Ok(edits)
    }
    pub(super) fn metadata(&self, cx: &App) -> Check<Value> {
        let details = Details {
            title: self.value("title", cx),
            artist_credit: self.value("artistCredit", cx),
            original_year: year(&self.value(YEARS[0], cx), YEARS[0])?,
            recording_year_start: year(&self.value(YEARS[1], cx), YEARS[1])?,
            recording_year_end: year(&self.value(YEARS[2], cx), YEARS[2])?,
            is_live: self.live.as_bool(),
            release_type: serde_json::from_value(self.kind.clone()).map_err(|_| ERROR)?,
        };
        let url = self.value("artworkUrl", cx);
        validate_album(&details, (!url.is_empty()).then_some(url.as_str())).map_err(|reason| {
            match reason {
                Reason::MissingTitle => ("title", "Enter a title."),
                Reason::MissingArtist => ("artistCredit", "Enter an artist."),
                Reason::MissingYear => (YEARS[0], "Enter an original or recording year."),
                Reason::Date => (YEARS[2], "The end year can’t precede the start year."),
                Reason::Artwork => ("artworkUrl", "Use an HTTPS image address."),
                Reason::TooLong => (
                    "title",
                    "Title and artist can have up to 1,000 characters each.",
                ),
                _ => ERROR,
            }
        })?;
        serde_json::to_value(details).map_err(|_| ERROR)
    }
    fn change(&self, edits: &mut Vec<Mutation>, name: &str, fields: &Value) -> Check<()> {
        let mut args = json!({"id":self.id});
        let mut base = json!({});
        for (key, value) in fields.as_object().ok_or(ERROR)? {
            if self.base[key] != *value && self.inline.is_none_or(|k| k == key) {
                args[key] = value.clone();
                base[key] = self.base[key].clone();
            }
        }
        if base != json!({}) {
            edits.push(page::edit(name, args, base).ok_or(ERROR)?);
        }
        Ok(())
    }
    fn edits(&self, cx: &App) -> Check<Vec<Mutation>> {
        let mut edits = vec![];
        if self.album {
            self.change(&mut edits, "album.update", &self.metadata(cx)?)?;
            let url = self.value("artworkUrl", cx);
            self.change(
                &mut edits,
                "album.setArtwork",
                &json!({"artworkUrl":(!url.is_empty()).then_some(url)}),
            )?;
            self.links(&mut edits, cx)?;
            self.memberships(&mut edits)?;
        } else {
            let name = self.value("name", cx);
            if name.is_empty() || name.chars().count() > MAX_NAME_LENGTH {
                return Err(("name", "Enter a name of up to 200 characters."));
            }
            self.change(&mut edits, "container.rename", &json!({"name":name}))?;
        }
        let body = self.description.read(cx).value();
        let description =
            tonaris_sync::core::description::entered(&body).map_err(|msg| ("description", msg))?;
        self.change(
            &mut edits,
            if self.album {
                "album.describe"
            } else {
                "container.describe"
            },
            &json!({"description":description}),
        )?;
        Ok(edits)
    }
    fn links(&self, edits: &mut Vec<Mutation>, cx: &App) -> Check<()> {
        for s in &self.streams {
            let input = self.value(s.key(), cx);
            if input == s.old.as_deref().unwrap_or_default() {
                continue;
            }
            let input = s.checked(&input)?;
            if input == s.old.as_deref().unwrap_or_default() {
                continue;
            }
            let mut args = json!({"albumId":self.id,"service":s.service});
            let command = if input.is_empty() {
                "link.remove"
            } else {
                args["url"] = input.into();
                "link.set"
            };
            edits.push(page::edit(command, args, json!({"url":s.old})).ok_or(ERROR)?);
        }
        Ok(())
    }
    fn memberships(&self, edits: &mut Vec<Mutation>) -> Check<()> {
        for list in self
            .lists
            .difference(&self.initial)
            .chain(self.initial.difference(&self.lists))
        {
            let name = if self.lists.contains(list) {
                "membership.add"
            } else {
                "membership.remove"
            };
            let id = Ids::default().generate().map_err(|_| ERROR)?;
            edits.push(serde_json::from_value(json!({"name":name,"mutationId":id.to_string(),"args":{"listId":list,"albumId":self.id}})).map_err(|_|ERROR)?);
        }
        Ok(())
    }
}

pub(super) fn inline_name(key: &str) -> &'static str {
    match key {
        "title" => "Title",
        "artistCredit" => "Artist",
        "recordingYearStart" => "Recording year",
        _ => "Original year",
    }
}
fn caption(text: impl Into<String>) -> Div {
    note(text).text_size(px(12.)).line_height(px(17.))
}
impl Editor {
    pub(super) fn inline_field(&self, key: &str) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .child(
                style::input(&self.fields[key])
                    .id(format!("edit-{key}"))
                    .accessibility_label("Edit cell"),
            )
    }
    fn field(&self, key: &str, name: &'static str) -> Div {
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(px(4.))
            .child(caption(name))
            .child(
                style::input(&self.fields[key])
                    .id(format!("edit-{key}"))
                    .accessibility_label(name),
            )
    }
    fn classes(&self, cx: &Context<'_, Workspace>) -> Div {
        let mut row = div().flex().flex_wrap().gap(px(2.));
        for kind in ["album", "ep", "single", "compilation", "unclassified"] {
            let selected = self.kind == kind || kind == "unclassified" && self.kind.is_null();
            let name = release(kind);
            row = row.child(
                button(name)
                    .px(px(6.))
                    .when(selected, |d| {
                        d.bg(rgb(style::BG_SELECTED))
                            .text_color(rgb(style::FG_PRIMARY))
                    })
                    .child(name)
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(editor) = v.active_editor() {
                            editor.kind = if kind == "unclassified" {
                                Value::Null
                            } else {
                                kind.into()
                            };
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        let live = self.live == true;
        row.child(
            button("Live")
                .px(px(6.))
                .child(if live { "✓ Live" } else { "Live" })
                .when(live, |b| b.bg(rgb(style::BG_SELECTED)))
                .on_click(cx.listener(move |v, _, _, cx| {
                    if let Some(editor) = v.active_editor() {
                        editor.live = (!live).into();
                    }
                    cx.notify();
                }))
                .test_support(),
        )
    }
    fn description_field(&self, cx: &App) -> Div {
        let len = self
            .description
            .read(cx)
            .value()
            .trim_matches(tonaris_sync::core::normalize::space)
            .chars()
            .count();
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(caption("Description · Markdown"))
                    .child(caption(format!("{len} / {MAX_DESCRIPTION_LENGTH}"))),
            )
            .child(
                style::textarea(&self.description)
                    .id("description")
                    .accessibility_label("Description")
                    .h(px(100.)),
            )
            .child(caption(
                "Anyone who can see this record can read its description.",
            ))
    }
    fn link_fields(&self, cx: &Context<'_, Workspace>) -> Div {
        let mut group = div().flex().flex_col().gap(px(8.));
        for s in &self.streams {
            if s.hidden && !self.show_all {
                continue;
            }
            let value = self.value(s.key(), cx);
            group = group.child(self.field(s.key(), label(&s.service)));
            if s.pending() {
                group = group.child(caption("Waiting for the short link to sync."));
            } else if !s.validate(&value) {
                group = group.child(caption(LINK.1).text_color(rgb(style::DANGER)));
            }
        }
        if self.streams.iter().any(|s| s.hidden) && !self.show_all {
            group = group.child(
                button("Other services")
                    .child("Show other services")
                    .on_click(cx.listener(|v, _, _, cx| {
                        if let Some(e) = v.active_editor() {
                            e.show_all = true;
                        }
                        cx.notify();
                    })),
            );
        }
        group
    }
    fn body(&self, cx: &Context<'_, Workspace>) -> Div {
        let mut form = div().w_full().flex().flex_col().gap(px(12.));
        if !self.album {
            return form
                .child(self.field("name", "Name"))
                .child(self.description_field(cx));
        }
        if let Some(key) = self.inline
            && !self.detached
        {
            let name = inline_name(key);
            return form
                .child(caption(format!("Editing {name}")))
                .child(note(self.value(key, cx)));
        }
        form = form.child(caption(
            "Changes appear in every list containing this album.",
        ));
        self.full_form(form, cx, false, false)
    }
    pub(super) fn full_form(
        &self,
        mut form: Div,
        cx: &Context<'_, Workspace>,
        new: bool,
        details: bool,
    ) -> Div {
        form = form
            .child(self.field("title", "Title"))
            .child(self.field("artistCredit", "Artist"))
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(self.field(YEARS[0], "Original year").flex_1())
                    .child(self.field(YEARS[1], "Recorded").flex_1())
                    .child(self.field(YEARS[2], "End year").flex_1()),
            )
            .child(self.classes(cx));
        if details {
            return form;
        }
        form = form
            .child(self.description_field(cx))
            .child(self.field("artworkUrl", "Artwork URL"));
        if !new {
            form = form.child(
                button("Find artwork")
                    .bg(rgb(style::BG_SELECTED))
                    .child("Find artwork")
                    .on_click(cx.listener(|v, _, w, cx| v.find_art(w, cx)))
                    .test_support(),
            );
        }
        form.child(self.link_fields(cx))
    }
}

impl Workspace {
    fn active_editor(&mut self) -> Option<&mut Editor> {
        if self.dialog == Some(super::Dialog::Add) {
            self.form.active()
        } else {
            self.inspector.editor.as_mut()
        }
    }
    pub(super) fn start_editor(
        &mut self,
        inline: Option<&'static str>,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let route = &self.nav.current.id;
        if self.inspector.editor.is_some() || !self.device.editing || !self.field_access() {
            return;
        }
        let Some(p) = &self.page else { return };
        let id = self.nav.current.selection.as_ref().unwrap_or(route);
        if !p.albums.contains_key(id) && self.catalog.items[route].kind.is_none() {
            return;
        }
        let inline = inline.filter(|_| !p.gatefold && w.viewport_size().width >= px(1100.));
        self.inspector.editor = Editor::new(self, p, super::page::raw(id), inline, w, cx);
        if let Some(edit) = &self.inspector.editor {
            self.nav.current.panel = true;
            if let Some(key) = inline {
                edit.focus(key, w, cx);
            }
        }
        self.inspector.scroll = gpui_kit::ScrollHandle::new();
        cx.notify();
    }
    pub(super) fn finish_editor(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        if !self.finish_list(w, cx) {
            return false;
        }
        if let Some(e) = &mut self.inspector.editor
            && e.streams.iter().any(|s| {
                s.old
                    .as_ref()
                    .is_some_and(|old| *old != e.value(s.key(), cx))
            })
        {
            e.error = Some(("", "Save or discard the changes to your links first."));
            cx.notify();
            return false;
        }
        self.save_editor(w, cx)
    }
    pub(super) fn has_drafts(&self, cx: &App) -> bool {
        self.inspector.list.as_ref().is_some_and(|d| d.dirty(cx))
            || self.settings.has_profile_draft(cx)
            || self.form.has_drafts(cx)
            || self
                .personal_form
                .as_ref()
                .is_some_and(|(_, f)| f.has_drafts(cx))
            || !self.parked.is_empty()
            || !self.recovered.is_empty()
            || !self.drafts.is_empty()
            || self.header.as_ref().is_some_and(|h| h.start != h.draft)
            || self
                .inspector
                .editor
                .as_ref()
                .is_some_and(|e| !e.edits(cx).is_ok_and(|commands| commands.is_empty()))
    }
    pub(super) fn revert_field(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(e) = &mut self.inspector.editor else {
            return;
        };
        if e.inline.is_some() {
            self.cancel_editor(w, cx);
            return;
        }
        if e.description.read(cx).focus_handle(cx).is_focused(w) {
            e.description
                .update(cx, |v, cx| v.set_value(text(&e.base["description"]), w, cx));
        } else if let Some((key, _)) = e
            .fields
            .iter()
            .find(|(_, f)| f.read(cx).focus_handle(cx).is_focused(w))
        {
            let original = e
                .streams
                .iter()
                .find(|s| s.key() == key)
                .and_then(|s| s.old.clone())
                .unwrap_or_else(|| text(&e.base[key]));
            e.set(key, original, w, cx);
        }
        e.error = None;
        self.focus.focus(w, cx);
        cx.notify();
    }
    pub(super) fn save_editor(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let share = self.shared_root().is_some();
        let copy = self.content_copy().clone();
        if share && self.inspector.editor.is_some() && !self.field_access() {
            return false;
        }
        let Some(editor) = &mut self.inspector.editor else {
            return true;
        };
        if editor.detached
            && !copy
                .record::<Value>("album", &editor.id)
                .is_ok_and(|a| a.is_some())
        {
            editor.error = Some((
                "",
                "The album is unavailable. Copy your changes before discarding.",
            ));
            cx.notify();
            return false;
        }
        if !editor.album
            && let Err(problem) = super::organize::rename_check(
                self.catalog.scope(&self.nav.current.id),
                &editor.id,
                &editor.value("name", cx),
            )
        {
            editor.error = Some(("name", problem));
            editor.focus("name", w, cx);
            cx.notify();
            return false;
        }
        match editor.edits(cx) {
            Ok(edits) => {
                if !edits.is_empty() {
                    self.content_action(Action::Edit(edits));
                }
                self.cancel_editor(w, cx);
                true
            }
            Err((key, message)) => {
                editor.error = Some((key, message));
                editor.focus(key, w, cx);
                cx.notify();
                false
            }
        }
    }
    pub(super) fn cancel_editor(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        self.inspector.editor = None;
        self.inspector.picker = None;
        self.inspector.scroll = gpui_kit::ScrollHandle::new();
        self.focus.focus(w, cx);
        cx.notify();
    }
    pub(super) fn editor_actions(e: &Editor, cx: &Context<'_, Self>) -> Div {
        let mut row = div()
            .flex_shrink_0()
            .w_full()
            .border_t_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(6.));
        if e.detached {
            row = row.child(note("The album left this list. Your draft is still here."));
        }
        if let Some((_, message)) = e.error {
            row = row.child(note(message).text_color(rgb(style::DANGER)));
        }
        row.child(
            div()
                .flex()
                .gap(px(10.))
                .justify_end()
                .child(
                    button("Discard edit")
                        .px(px(12.))
                        .child("Discard")
                        .on_click(cx.listener(|v, _, w, cx| v.cancel_editor(w, cx)))
                        .test_support(),
                )
                .child(
                    button("Save edit")
                        .px(px(16.))
                        .bg(rgb(style::BG_SELECTED))
                        .child("Save")
                        .on_click(cx.listener(|v, _, w, cx| {
                            v.save_editor(w, cx);
                        }))
                        .test_support(),
                ),
        )
    }
    pub(super) fn edit_form(&self, e: &Editor, cx: &Context<'_, Self>) -> Div {
        let mut form = e.body(cx);
        if !e.album || e.inline.is_some() {
            return form;
        }
        let query = latin_key(&e.value("filter", cx));
        form = form.child(e.field("filter", "Filter lists"));
        let mut lists = e.paths.iter().filter(|(id, key, _)| {
            self.scope().items.contains_key(id)
                && query
                    .split_whitespace()
                    .all(|word| key.tier(word).is_some())
        });
        for (key, _, path) in lists.by_ref().take(e.shown) {
            let id = key.clone();
            let selected = e.lists.contains(&id);
            form = form.child(
                div()
                    .id(format!("membership-{id}"))
                    .flex()
                    .gap(px(8.))
                    .cursor_pointer()
                    .role(gpui_kit::Role::CheckBox)
                    .aria_label(path.clone())
                    .aria_toggled(selected.into())
                    .focusable()
                    .tab_stop(true)
                    .items_center()
                    .min_h(px(28.))
                    .rounded_md()
                    .hover(|d| d.bg(rgb(style::BG_HOVER)))
                    .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                    .child(super::controls::checkmark(selected))
                    .child(div().min_w_0().flex_1().child(path.clone()))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(e) = &mut v.inspector.editor
                            && !e.lists.remove(&id)
                        {
                            e.lists.insert(id.clone());
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        if lists.next().is_some() {
            form = form.child(
                button("More lists")
                    .child("Show more lists")
                    .on_click(cx.listener(|v, _, _, cx| {
                        if let Some(e) = &mut v.inspector.editor {
                            e.shown += 50;
                            cx.notify();
                        }
                    })),
            );
        }
        form
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        backend::{DemoBackend, DesktopBackend as _},
        startup::Library,
    };
    use anyhow::Context as _;
    use gpui_kit::{TestAppContext, size};
    #[test]
    fn manual_link_kinds() {
        let stream = Stream {
            service: Service::Spotify,
            old: None,
            hidden: false,
        };
        assert!(stream.validate("https://open.spotify.com/track/42xxsfm4FFyeL8ncoCEXQk"));
        assert!(stream.validate("https://spotify.link/example"));
        assert_eq!(
            stream
                .checked("spotify:album:42xxsfm4FFyeL8ncoCEXQk")
                .as_deref(),
            Ok("https://open.spotify.com/album/42xxsfm4FFyeL8ncoCEXQk")
        );
        assert!(!stream.validate("https://open.qobuz.com/album/5rbab720xe8ei"));
    }
    #[gpui_kit::test]
    fn membership_and_description(cx: &mut TestAppContext) {
        let result = roundtrip(cx);
        assert!(result.is_ok(), "{result:?}");
    }
    fn roundtrip(cx: &mut TestAppContext) -> anyhow::Result<()> {
        cx.update(crate::init)?;
        let mut demo = DemoBackend::open()?;
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut shell = None;
        let window = cx.open_window(size(px(1152.), px(744.)), |w, cx| {
            let workspace = cx.new(|cx| Workspace::new(Library::demo(&demo), tx, w, cx));
            shell = Some(workspace.clone());
            gpui_kit::base::Root::new(workspace, w, cx)
        });
        let shell = shell.context("workspace")?;
        cx.run_until_parked();
        let (id, remove, restore) = cx.update_window(window.into(), |_, w, cx| {
            shell.update(cx, |v, cx| -> anyhow::Result<_> {
                let page = v.page.clone().context("list")?;
                let id = page.order[0].clone();
                let mut editor = Editor::new(v, &page, &id, None, w, cx).context("editor")?;
                assert!(editor.edits(cx).is_ok_and(|items| items.is_empty()));
                editor
                    .description
                    .update(cx, |f, cx| f.set_value("🪩".repeat(2001), w, cx));
                assert!(matches!(editor.edits(cx), Err(("description", _))));
                editor
                    .description
                    .update(cx, |f, cx| f.set_value("**Favourite**", w, cx));
                editor.lists.clear();
                let remove = editor.edits(cx).map_err(|(_, msg)| anyhow::anyhow!(msg))?;
                assert_eq!(remove.len(), editor.initial.len() + 1);
                let mut restore = vec![];
                std::mem::swap(&mut editor.lists, &mut editor.initial);
                editor
                    .memberships(&mut restore)
                    .map_err(|(_, msg)| anyhow::anyhow!(msg))?;
                Ok((id, remove, restore))
            })
        })??;
        let runtime = tokio::runtime::Builder::new_current_thread().build()?;
        let memberships = restore.len();
        runtime.block_on(demo.edit(remove))?;
        let copy = Library::demo(&demo).copy;
        assert!(copy.unsorted()?.iter().any(|a| a["id"] == id));
        assert_eq!(
            copy.record::<Value>("album", &id)?.context("saved album")?["description"],
            "**Favourite**"
        );
        runtime.block_on(demo.edit(restore))?;
        let copy = Library::demo(&demo).copy;
        assert_eq!(copy.memberships(&id)?.len(), memberships);
        assert!(!copy.unsorted()?.iter().any(|a| a["id"] == id));
        Ok(())
    }
}
