//! The Add to list dialog keeps the query above a bounded list of matches.
use super::{Editor, Workspace, relations::small};
use crate::{
    style::{self, icon},
    workspace::{Dialog, controls::muted, palette::marked},
};
use gpui_kit::{
    Context, Div, Focusable as _, KeyDownEvent, ScrollHandle, TestSupportExt as _, Window, div,
    prelude::*, px, rgb,
};
use std::collections::HashMap;
use tonaris_sync::core::normalize::{SearchText, latin_key};

struct Choice {
    id: String,
    name: SearchText,
    path: String,
    text: SearchText,
    recent: Option<String>,
}
pub(super) struct Lists {
    rows: Vec<Choice>,
    pub(super) cursor: usize,
    pub(super) scroll: ScrollHandle,
}
impl Lists {
    fn new(v: &Workspace) -> Self {
        let mut recent = HashMap::<String, String>::new();
        if let Ok(rows) = v.content_copy().all("membership") {
            for row in &*rows {
                if let (Some(id), Some(added)) = (row["listId"].as_str(), row["addedAt"].as_str()) {
                    let latest = recent.entry(id.to_owned()).or_default();
                    if added > latest.as_str() {
                        added.clone_into(latest);
                    }
                }
            }
        }
        let mut rows = Vec::new();
        for item in v
            .scope()
            .items
            .values()
            .filter(|i| i.kind.is_some() && i.albums() && !i.id.starts_with("shared/"))
        {
            let path = v.destination_path(&item.id);
            rows.push(Choice {
                id: item.id.clone(),
                name: SearchText::new(&item.name),
                text: SearchText::new(&path),
                path,
                recent: recent.remove(&item.id),
            });
        }
        rows.sort_by(|a, b| a.text.key.cmp(&b.text.key));
        Self {
            rows,
            cursor: 0,
            scroll: ScrollHandle::new(),
        }
    }
    fn matches(&self, e: &Editor, key: &str) -> (Vec<&Choice>, usize) {
        let mut choices: Vec<_> = self
            .rows
            .iter()
            .filter(|row| {
                !e.lists.contains(&row.id)
                    && key
                        .split_whitespace()
                        .all(|word| row.text.tier(word).is_some())
            })
            .collect();
        let count = choices.len();
        if key.is_empty() {
            choices.sort_by(|a, b| b.recent.cmp(&a.recent));
            choices.truncate(8);
        } else {
            choices.sort_by_cached_key(|row| row.name.tier(key).unwrap_or(u8::MAX));
            choices.truncate(50);
        }
        (choices, count)
    }
}
impl Workspace {
    pub(super) fn destination_path(&self, id: &str) -> String {
        self.scope()
            .path(id)
            .into_iter()
            .skip(usize::from(self.shared_root().is_none()))
            .map(|i| i.name.as_str())
            .collect::<Vec<_>>()
            .join(" › ")
    }
    pub(in crate::workspace) fn clear_destinations(&mut self) {
        if let Some(e) = &mut self.inspector.editor {
            e.picker = None;
        }
    }
    pub(in crate::workspace) fn open_destinations(
        &mut self,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.finish_editor(w, cx) || !self.field_access() {
            return;
        }
        let lists = Lists::new(self);
        let Some(e) = self.inspector.editor.as_mut().filter(|e| e.panel()) else {
            return;
        };
        e.picker = Some(lists);
        e.fields["filter"].update(cx, |field, cx| {
            field.set_placeholder("Find a list", w, cx);
            field.set_value("", w, cx);
        });
        self.open(Dialog::Destinations, w, cx);
        if let Some(e) = &self.inspector.editor {
            e.focus("filter", w, cx);
        }
    }
    pub(in crate::workspace) fn destination_key(
        &mut self,
        event: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.dialog != Some(Dialog::Destinations) {
            return;
        }
        let Some(e) = &self.inspector.editor else {
            return;
        };
        if !e.fields["filter"].read(cx).focus_handle(cx).is_focused(w) {
            return;
        }
        let Some(lists) = &e.picker else { return };
        let (choices, _) = lists.matches(e, &latin_key(&e.value("filter", cx)));
        let n = choices.len();
        match event.keystroke.key.as_str() {
            "down" | "up" if n > 0 => {
                let cursor = if event.keystroke.key == "down" {
                    (lists.cursor + 1) % n
                } else {
                    (lists.cursor + n - 1) % n
                };
                lists.scroll.scroll_to_item(cursor);
                if let Some(lists) = self
                    .inspector
                    .editor
                    .as_mut()
                    .and_then(|e| e.picker.as_mut())
                {
                    lists.cursor = cursor;
                }
            }
            "enter" => {
                if let Some(choice) = choices.get(lists.cursor) {
                    self.change_list(&choice.id.clone(), true, w, cx);
                }
            }
            "escape" => self.close(w, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
    pub(in crate::workspace) fn destination_picker(
        &self,
        body: Div,
        cx: &Context<'_, Self>,
    ) -> Div {
        let Some(e) = &self.inspector.editor else {
            return body;
        };
        let Some(lists) = &e.picker else { return body };
        let key = latin_key(&e.value("filter", cx));
        let (choices, total) = lists.matches(e, &key);
        let body = body.child(muted(e.value("title", cx)).truncate());
        if total == 0 && key.is_empty() {
            return body.child(muted(
                "It’s in every list already, or there are no lists yet.",
            ));
        }
        let mut body = body.child(
            style::input(&e.fields["filter"])
                .id("edit-filter")
                .accessibility_label("Find a list")
                .prefix(icon("Search", style::FG_TERTIARY)),
        );
        if choices.is_empty() {
            return body.child(muted("No matching lists."));
        }
        let mut results = div()
            .id("destination-results")
            .flex()
            .flex_col()
            .min_h_0()
            .max_h(px(300.))
            .overflow_y_scroll()
            .track_scroll(&lists.scroll);
        for (index, row) in choices.iter().enumerate() {
            let Some(item) = self.scope().items.get(&row.id) else {
                continue;
            };
            let target = row.id.clone();
            let path = row.path.clone();
            results = results.child(
                small(format!("membership-{}", row.id), format!("Add to {path}"))
                    .flex_shrink_0()
                    .h(px(36.))
                    .gap(px(8.))
                    .px(px(8.))
                    .text_size(px(13.))
                    .when(index == lists.cursor, |d| {
                        d.bg(rgb(style::BG_SELECTED))
                            .text_color(rgb(style::FG_PRIMARY))
                    })
                    .child(icon("list", item.color))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .child(marked(path.clone(), &key)),
                    )
                    .when(index == lists.cursor, |d| d.child(muted("↵")))
                    .tooltip(move |_, cx| gpui_cn::Tooltip::build(path.clone(), cx))
                    .on_click(cx.listener(move |v, _, w, cx| v.change_list(&target, true, w, cx)))
                    .test_support(),
            );
        }
        if key.is_empty() {
            body = body.child(muted(if choices[0].recent.is_some() {
                "Recent"
            } else {
                "Lists"
            }));
        }
        let hint = if total > choices.len() {
            format!(
                "Showing {} of {total}. Type to narrow the results.",
                choices.len()
            )
        } else {
            "↑ ↓   Choose       Enter   Add       Esc   Close".into()
        };
        body.child(results)
            .child(muted(hint).text_color(rgb(style::FG_TERTIARY)))
    }
}
