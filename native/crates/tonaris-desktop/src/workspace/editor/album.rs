//! Album inspector state. A field supplies its own comparison value even if sync
//! delivers a newer version while the person types.
use super::{Check, Editor, Page, Workspace, YEARS, text, year};
use crate::startup::Action;
use gpui_cn::InputEvent;
use gpui_kit::{App, Context, Window};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const TEXT: [&str; 6] = [
    "title",
    "artistCredit",
    "originalYear",
    "recordingYearStart",
    "artworkUrl",
    "description",
];

pub(super) fn display(base: &Value, key: &str) -> String {
    let value = text(&base[key]);
    if key == YEARS[1] && base[YEARS[2]].is_number() && base[YEARS[2]] != base[key] {
        format!("{value}–{}", base[YEARS[2]])
    } else {
        value
    }
}

impl Editor {
    pub(super) fn original(&self, key: &str) -> String {
        if self.panel() {
            display(&self.base, key)
        } else {
            text(&self.base[key])
        }
    }
    pub(super) fn recording(&self, cx: &App) -> Check<(Option<u64>, Option<u64>)> {
        let raw = self.value(YEARS[1], cx);
        if raw == display(&self.base, YEARS[1]) {
            return Ok((self.base[YEARS[1]].as_u64(), self.base[YEARS[2]].as_u64()));
        }
        if raw.is_empty() {
            return Ok((None, None));
        }
        let mut parts = raw.split(['-', '‐', '‑', '‒', '–', '—']);
        let start = parts.next().unwrap_or_default().trim();
        let end = parts.next().unwrap_or(start).trim();
        if parts.next().is_some()
            || [start, end]
                .iter()
                .any(|s| s.is_empty() || s.len() > 4 || !s.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err((
                YEARS[1],
                "Enter a year or range, such as 1974 or 1974–1976.",
            ));
        }
        Ok((year(start, YEARS[1])?, year(end, YEARS[1])?))
    }
    fn typed(&self, key: &str, cx: &App) -> String {
        if key == "description" {
            self.description.read(cx).value().to_string()
        } else {
            self.fields[key].read(cx).value().to_string()
        }
    }
    fn reset_text(&self, key: &str, value: String, w: &mut Window, cx: &mut App) {
        if self.typed(key, cx) == value {
            return;
        }
        if key == "description" {
            self.description
                .update(cx, |v, cx| v.set_value(value, w, cx));
        } else {
            self.set(key, value, w, cx);
        }
    }
    pub(in crate::workspace) fn changed(&self, cx: &App) -> bool {
        self.custom.iter().any(|a| a.dirty(cx))
            || self.kind != self.base["releaseType"]
            || self.live != self.base["isLive"]
            || TEXT.iter().any(|k| self.typed(k, cx) != self.original(k))
            || self
                .streams
                .iter()
                .any(|s| self.typed(s.key(), cx) != s.old.as_deref().unwrap_or_default())
    }
    fn refresh(&mut self, p: &Page, lists: BTreeSet<String>, w: &mut Window, cx: &mut App) {
        let Some(a) = p.albums.get(&self.id) else {
            return;
        };
        let now = json!(a);
        for key in TEXT {
            let recording = key == YEARS[1];
            if (self.observed[key] == now[key]
                && (!recording || self.observed[YEARS[2]] == now[YEARS[2]]))
                || self.typed(key, cx) != self.original(key)
            {
                continue;
            }
            self.observed[key] = now[key].clone();
            self.base[key] = now[key].clone();
            if recording {
                self.observed[YEARS[2]] = now[YEARS[2]].clone();
                self.base[YEARS[2]] = now[YEARS[2]].clone();
            }
            self.reset_text(key, display(&now, key), w, cx);
        }
        for key in ["releaseType", "isLive"] {
            if self.observed[key] != now[key] {
                self.observed[key] = now[key].clone();
                self.base[key] = now[key].clone();
            }
        }
        self.kind = self.base["releaseType"].clone();
        self.live = self.base["isLive"].clone();
        if self.observed_lists != lists {
            self.lists.clone_from(&lists);
            self.observed_lists = lists;
        }
        for stream in &mut self.streams {
            let url = p
                .links
                .get(&self.id)
                .and_then(|links| links.iter().find(|l| l.service == stream.service))
                .map(|l| l.url.clone());
            if url != stream.observed && self.editing_link.as_deref() != Some(stream.key()) {
                stream.observed.clone_from(&url);
                stream.old.clone_from(&url);
                self.fields[stream.key()]
                    .update(cx, |f, cx| f.set_value(url.unwrap_or_default(), w, cx));
            }
        }
    }

    // Advance the comparison bases before moving focus. A blur after Enter must
    // not enqueue the same mutation twice or discard a just-entered value.
    fn accepted(&mut self, w: &mut Window, cx: &mut App) {
        if let Ok(metadata) = self.metadata(cx)
            && let Some(map) = metadata.as_object()
        {
            for (key, value) in map {
                self.base[key] = value.clone();
            }
        }
        self.base["releaseType"] = self.kind.clone();
        let url = self.value("artworkUrl", cx);
        self.base["artworkUrl"] = json!((!url.is_empty()).then_some(url));
        self.base["description"] = json!(
            tonaris_sync::core::description::entered(&self.description.read(cx).value())
                .ok()
                .flatten()
        );
        for key in TEXT {
            self.reset_text(key, self.original(key), w, cx);
        }
        for stream in &mut self.streams {
            let field = &self.fields[stream.key()];
            let raw = field.read(cx).value();
            if stream.old.as_deref().unwrap_or_default() != raw.as_ref()
                && let Ok(value) = stream.checked(raw.trim())
            {
                stream.old = (!value.is_empty()).then(|| value.clone());
                field.update(cx, |f, cx| f.set_value(value, w, cx));
            }
        }
    }
}

impl Workspace {
    pub(in crate::workspace) fn prepare_album(
        &mut self,
        p: &Page,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let id =
            self.nav.current.selection.as_ref().filter(|id| {
                self.device.editing && self.field_access() && p.albums.contains_key(*id)
            });
        if let Some(editor) = &self.inspector.editor {
            if !editor.panel() {
                return;
            }
            if id == Some(&editor.id) {
                if editor.reload {
                    let lists = self
                        .content_copy()
                        .memberships(&editor.id)
                        .ok()
                        .map(|rows| {
                            rows.iter()
                                .filter_map(|r| r["listId"].as_str().map(str::to_owned))
                                .collect()
                        });
                    if let Some(e) = &mut self.inspector.editor
                        && let Some(lists) = lists
                    {
                        e.reload = false;
                        e.refresh(p, lists, w, cx);
                        self.refresh_custom(w, cx);
                    }
                }
                return;
            }
        }
        if id.is_none() && self.inspector.editor.is_none() {
            return;
        }
        self.inspector.editor = id.and_then(|id| Editor::new(self, p, id, None, w, cx));
        self.refresh_custom(w, cx);
    }
    pub(super) fn editor_event(
        &mut self,
        key: &str,
        event: &InputEvent,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(e) = &mut self.inspector.editor else {
            return;
        };
        if key == "filter" {
            if matches!(event, InputEvent::Change)
                && let Some(lists) = &mut e.picker
            {
                lists.cursor = 0;
                lists.scroll.scroll_to_item(0);
            }
            return;
        }
        if !e.panel() && e.inline.is_none() {
            return;
        }
        if matches!(event, InputEvent::Change) && e.error.is_some_and(|(bad, _)| bad == key) {
            e.error = None;
        }
        let enter = key != "description" && matches!(event, InputEvent::PressEnter { .. });
        if !matches!(event, InputEvent::Blur) && !enter {
            return;
        }
        // Opening a link editor already committed the previous field. Its
        // delayed blur must not dismiss the URL that just received focus.
        if !enter && e.editing_link.as_deref().is_some_and(|link| link != key) {
            return;
        }
        if self.save_editor(w, cx) && enter {
            self.focus.focus(w, cx);
        }
    }
    pub(in crate::workspace) fn commit_album(
        &mut self,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(e) = &mut self.inspector.editor else {
            return true;
        };
        let replacing = e.editing_link.take();
        if let Some(key) = &replacing
            && e.value(key, cx).is_empty()
            && let Some(url) = e
                .streams
                .iter()
                .find(|s| s.key() == key)
                .and_then(|s| s.old.clone())
        {
            e.set(key, url, w, cx);
        }
        match e.edits(cx) {
            Ok(commands) => {
                e.error = None;
                if e.changed(cx) {
                    e.accepted(w, cx);
                }
                if commands.is_empty() && replacing.is_some() {
                    e.reload = true;
                }
                if !commands.is_empty() {
                    self.content_action(Action::Edit(commands));
                }
                cx.notify();
                true
            }
            Err((key, message)) => {
                if e.streams.iter().any(|s| s.key() == key) {
                    e.editing_link = Some(key.to_owned());
                }
                e.error = Some((key, message));
                e.focus(key, w, cx);
                cx.notify();
                false
            }
        }
    }
}
