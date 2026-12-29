//! Applied custom fields use their existing typed controls directly in the album panel.
use super::{Entry, Workspace};
use crate::{
    startup::Action,
    style,
    workspace::{
        controls::{column, line, muted},
        editor::small,
    },
};
use gpui_cn::InputEvent;
use gpui_kit::{
    App, Context, Div, Focusable as _, TestSupportExt as _, Window, div, prelude::*, px, rgb,
};
use serde_json::Value;
use tonaris_sync::core::wire::{Field, FieldType};

pub(in crate::workspace) struct Applied {
    pub(in crate::workspace) entry: Entry,
    observed: Value,
    error: Option<String>,
    expanded: bool,
}
impl Applied {
    fn new(field: &Field, value: Value, w: &mut Window, cx: &mut Context<'_, Workspace>) -> Self {
        let entry = Entry::with_value(field.clone(), Some(value.clone()), w, cx);
        if let Some(area) = &entry.text {
            cx.subscribe_in(area, w, |v, state, event: &InputEvent, w, cx| {
                if v.inspector.editor.as_ref().is_some_and(|e| {
                    e.custom
                        .iter()
                        .any(|a| a.entry.text.as_ref() == Some(state))
                }) {
                    v.custom_event(event, true, w, cx);
                }
            })
            .detach();
        } else {
            cx.subscribe_in(&entry.input, w, |v, state, event: &InputEvent, w, cx| {
                if v.inspector
                    .editor
                    .as_ref()
                    .is_some_and(|e| e.custom.iter().any(|a| a.entry.input == *state))
                {
                    v.custom_event(event, false, w, cx);
                }
            })
            .detach();
        }
        Self {
            entry,
            observed: value,
            error: None,
            expanded: false,
        }
    }
    pub(in crate::workspace) fn id(&self) -> &str {
        &self.entry.field.id
    }
    pub(in crate::workspace) fn dirty(&self, cx: &App) -> bool {
        if let Some(stored) = self.entry.base.as_ref().and_then(Value::as_str)
            && (self
                .entry
                .text
                .as_ref()
                .is_some_and(|t| t.read(cx).value().as_ref() == stored)
                || matches!(self.entry.field.r#type, FieldType::Date | FieldType::Number)
                    && self.entry.input.read(cx).value().as_ref() == stored)
        {
            return false;
        }
        !self
            .entry
            .value(cx)
            .is_ok_and(|v| Some(&v) == self.entry.base.as_ref())
    }
    pub(in crate::workspace) fn focused(&self, w: &Window, cx: &App) -> bool {
        self.entry.input.read(cx).focus_handle(cx).is_focused(w)
            || self
                .entry
                .text
                .as_ref()
                .is_some_and(|t| t.read(cx).focus_handle(cx).is_focused(w))
    }
    pub(in crate::workspace) fn restore(&mut self, w: &mut Window, cx: &mut App) {
        let s = self
            .entry
            .base
            .as_ref()
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if let Some(t) = &self.entry.text {
            t.update(cx, |v, cx| v.set_value(s, w, cx));
        } else {
            self.entry.input.update(cx, |v, cx| v.set_value(s, w, cx));
        }
        self.error = None;
    }
    pub(in crate::workspace) fn row(
        &self,
        index: usize,
        marker: Div,
        label: String,
        cx: &Context<'_, Workspace>,
    ) -> Div {
        let name = self.entry.field.name.clone();
        let can_clear = self.entry.field.r#type == FieldType::MultipleChoice
            && self
                .entry
                .choice
                .as_array()
                .is_some_and(|values| !values.is_empty());
        let tools = line()
            .child(marker.flex_1())
            .when(can_clear, |row| {
                row.child(
                    small(format!("clear-{}", self.id()), format!("Clear {name}"))
                        .child("Clear value")
                        .px(px(6.))
                        .on_click(cx.listener(move |v, _, w, cx| {
                            if let Some(entry) = v.active_field(index) {
                                entry.clear(w, cx);
                            }
                            v.custom_choice(w, cx);
                        }))
                        .test_support(),
                )
            })
            .child(
                small(
                    format!("remove-field-{}", self.id()),
                    format!("Remove {name}"),
                )
                .justify_center()
                .w(px(28.))
                .child(style::icon("X", style::FG_SECONDARY))
                .tooltip(move |_, cx| {
                    gpui_cn::Tooltip::build(format!("Remove {name} from album"), cx)
                })
                .on_click(cx.listener(move |v, _, w, cx| v.remove_custom(index, w, cx)))
                .test_support(),
            );
        let mut row = column().gap(px(4.)).child(
            div()
                .id(format!("edit-field-{}", self.id()))
                .child(tools)
                .test_support(),
        );
        let choices = matches!(
            self.entry.field.r#type,
            FieldType::SingleChoice | FieldType::MultipleChoice
        );
        if choices {
            row = row.child(
                small(
                    format!("choices-{}", self.id()),
                    self.entry.field.name.clone(),
                )
                .h(px(32.))
                .px(px(8.))
                .bg(rgb(style::BG_SELECTED))
                .justify_between()
                .child(div().min_w_0().truncate().child(label))
                .child(style::icon(
                    if self.expanded {
                        "ChevronUp"
                    } else {
                        "ChevronDown"
                    },
                    style::FG_SECONDARY,
                ))
                .on_click(cx.listener(move |v, _, _, cx| {
                    if let Some(a) = v
                        .inspector
                        .editor
                        .as_mut()
                        .and_then(|e| e.custom.get_mut(index))
                    {
                        a.expanded = !a.expanded;
                    }
                    cx.notify();
                }))
                .test_support(),
            );
        }
        if !choices || self.expanded {
            row = row.child(
                div()
                    .id(format!("custom-controls-{}", self.id()))
                    .child(self.entry.controls(index, cx)),
            );
        }
        if let Some(error) = &self.error {
            row = row.child(muted(error.clone()).text_color(rgb(style::DANGER)));
        }
        row
    }
}
impl Workspace {
    pub(in crate::workspace) fn refresh_custom(
        &mut self,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(e) = self.inspector.editor.as_ref().filter(|e| e.panel()) else {
            return;
        };
        let Some(rows) = self.field_rows(&e.id) else {
            return;
        };
        let fields = self
            .visible_definitions()
            .map_or_default(|d| d.fields.clone());
        let Some(e) = &mut self.inspector.editor else {
            return;
        };
        let mut old = std::mem::take(&mut e.custom);
        for f in &fields {
            let Some(row) = rows.iter().find(|r| r["fieldId"] == f.id) else {
                continue;
            };
            if matches!(f.r#type, FieldType::Unknown(_)) {
                continue;
            }
            if let Some(i) = old.iter().position(|a| a.entry.matches(f)) {
                let mut a = old.swap_remove(i);
                if (a.observed == row["value"] || a.dirty(cx)) && a.entry.reconcile(&fields) {
                    e.custom.push(a);
                    continue;
                }
            }
            e.custom.push(Applied::new(f, row["value"].clone(), w, cx));
        }
        for a in old {
            a.entry.take_input(cx, &mut self.recovered);
        }
    }
    fn custom_event(
        &mut self,
        event: &InputEvent,
        multi: bool,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let enter = matches!(event, InputEvent::PressEnter { .. }) && !multi;
        if enter || matches!(event, InputEvent::Blur) {
            if self.finish_custom(w, cx) && enter {
                self.focus.focus(w, cx);
            }
        } else if matches!(event, InputEvent::Change)
            && let Some(e) = &mut self.inspector.editor
        {
            for a in &mut e.custom {
                if a.focused(w, cx) {
                    a.error = None;
                }
            }
        }
        if matches!(event, InputEvent::Focus)
            && let Some(a) = self
                .inspector
                .editor
                .as_ref()
                .and_then(|e| e.custom.iter().find(|a| a.focused(w, cx)))
        {
            let bounds = a.entry.text.as_ref().map_or_else(
                || a.entry.input.read(cx).input_bounds(),
                |t| t.read(cx).input_bounds(),
            );
            self.reveal_field(bounds);
        }
        cx.notify();
    }
    pub(super) fn custom_choice(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.dialog.is_none() {
            self.finish_custom(w, cx);
        }
        cx.notify();
    }
    pub(in crate::workspace) fn finish_custom(
        &mut self,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(e) = self
            .inspector
            .editor
            .as_ref()
            .filter(|e| e.custom.iter().any(|a| a.dirty(cx)))
        else {
            return true;
        };
        if !self.field_access() || !self.device.editing {
            return false;
        }
        let album = e.id.clone();
        let mut changes = vec![];
        let Some(e) = &mut self.inspector.editor else {
            return true;
        };
        for a in &mut e.custom {
            if !a.dirty(cx) {
                continue;
            }
            match a.entry.changes(&album, cx) {
                Ok(items) => changes.extend(items),
                Err(message) => {
                    a.error = Some(message);
                    if let Some(t) = &a.entry.text {
                        t.update(cx, |v, cx| v.focus(w, cx));
                    } else {
                        a.entry.input.update(cx, |v, cx| v.focus(w, cx));
                    }
                    cx.notify();
                    return false;
                }
            }
        }
        for a in &mut e.custom {
            if a.dirty(cx) {
                a.entry.base = a.entry.value(cx).ok();
                a.error = None;
                if a.entry.field.r#type == FieldType::SingleChoice {
                    a.expanded = false;
                }
            }
        }
        self.content_action(Action::Edit(changes));
        cx.notify();
        true
    }
    fn remove_custom(&mut self, index: usize, w: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.finish_editor(w, cx) || !self.field_access() {
            return;
        }
        let Some(e) = &mut self.inspector.editor else {
            return;
        };
        let Some(a) = e.custom.get_mut(index) else {
            return;
        };
        a.entry.apply(false);
        let edits = a.entry.changes(&e.id, cx);
        a.entry.apply(true);
        let mut undo = vec![];
        if let Ok(items) = edits
            && a.entry.create(&e.id, &mut undo, cx).is_ok()
        {
            self.organize.undo = None;
            self.organize.undo_entries = Some((format!("Removed {}", a.entry.field.name), undo));
            self.expire_removal(cx);
            self.content_action(Action::Edit(items));
            cx.notify();
        }
    }
}
