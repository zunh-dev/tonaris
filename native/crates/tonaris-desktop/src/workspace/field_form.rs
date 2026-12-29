use super::{Workspace, capture::command, content::note, editor::input, page};
use crate::style;
use gpui_cn::{Input, InputState};
use gpui_kit::{App, Div, Entity, Window, div, prelude::*, px, rgb};
use serde_json::{Value, json};
use tonaris_sync::core::{
    fields::entered,
    wire::{Field, FieldType, Mutation},
};

pub(super) struct Entry {
    field: Field,
    applied: bool,
    input: Entity<InputState>,
    choice: Value,
}
impl Entry {
    pub const fn applied(&self) -> bool {
        self.applied
    }
    pub fn new(field: Field, w: &mut Window, cx: &mut Context<'_, Workspace>) -> Self {
        Self {
            field,
            applied: false,
            input: input(String::new(), w, cx),
            choice: Value::Null,
        }
    }
    fn value(&self, cx: &App) -> Result<Value, String> {
        match self.field.r#type {
            FieldType::Text | FieldType::Number | FieldType::Date => {
                entered(&self.field.r#type, &self.input.read(cx).value())
                    .map(|value| json!(value))
                    .map_err(|e| format!("{}. {e}", self.field.name))
            }
            _ => Ok(self.choice.clone()),
        }
    }
    pub fn create(&self, album: &str, items: &mut Vec<Mutation>, cx: &App) -> Result<(), String> {
        if self.applied {
            let mut args = json!({"fieldId":self.field.id,"albumId":album});
            items.push(command("fieldValue.apply", args.clone())?);
            let value = self.value(cx)?;
            if !value.is_null() {
                args["value"] = value;
                items.push(
                    page::edit("fieldValue.set", args, json!({"value":null}))
                        .ok_or("Couldn’t save the field.")?,
                );
            }
        }
        Ok(())
    }
    fn toggle(&mut self, choice: &Value) {
        if self.field.r#type == FieldType::MultipleChoice {
            let selected = self
                .field
                .options
                .iter()
                .map(|o| json!(o.id))
                .filter(|id| self.includes(id) ^ (choice == id))
                .collect::<Vec<_>>();
            self.choice = if selected.is_empty() {
                Value::Null
            } else {
                Value::Array(selected)
            };
        } else if self.choice == *choice {
            self.choice = Value::Null;
        } else {
            self.choice.clone_from(choice);
        }
    }
    fn includes(&self, id: &Value) -> bool {
        self.choice == *id || self.choice.as_array().is_some_and(|a| a.contains(id))
    }
    pub fn render(&self, index: usize, cx: &Context<'_, Workspace>) -> Div {
        let name = self.field.name.clone();
        let mut row = div().flex().flex_col().gap(px(5.)).child(
            div()
                .id(format!("apply-{}", self.field.id))
                .focusable()
                .tab_stop(true)
                .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                .flex()
                .gap(px(9.))
                .cursor_pointer()
                .child(if self.applied { "✓" } else { "○" })
                .child(name.clone())
                .on_click(cx.listener(move |v, _, _, cx| {
                    if let Some(entry) = v.form.fields.get_mut(index) {
                        entry.applied = !entry.applied;
                    }
                    cx.notify();
                })),
        );
        if !self.applied {
            return row;
        }
        let choices = match self.field.r#type {
            FieldType::YesNo => vec![
                ("Yes".to_owned(), json!(true)),
                ("No".to_owned(), json!(false)),
            ],
            FieldType::SingleChoice | FieldType::MultipleChoice => self
                .field
                .options
                .iter()
                .map(|o| (o.label.clone(), json!(o.id)))
                .collect(),
            _ => {
                return row.child(
                    Input::new(&self.input)
                        .id(format!("value-{}", self.field.id))
                        .accessibility_label(name),
                );
            }
        };
        let mut group = div().flex().flex_wrap().gap(px(4.));
        for (i, (label, value)) in choices.into_iter().enumerate() {
            group = group.child(
                div()
                    .id(format!("option-{index}-{i}"))
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                    .px(px(6.))
                    .py(px(2.))
                    .rounded_md()
                    .cursor_pointer()
                    .when(self.includes(&value), |d| d.bg(rgb(style::BG_SELECTED)))
                    .child(note(label))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(entry) = v.form.fields.get_mut(index) {
                            entry.toggle(&value);
                        }
                        cx.notify();
                    })),
            );
        }
        row = row.child(group);
        row
    }
}
