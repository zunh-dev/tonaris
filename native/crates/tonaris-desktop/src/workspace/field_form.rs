mod applied;
use super::{
    Workspace,
    capture::command,
    content::note,
    controls::{character_count, line, muted},
    editor::input,
    page,
};
use crate::style;
pub(super) use applied::Applied;
use gpui_cn::{InputState, TextareaState};
use gpui_kit::{App, Div, Entity, TestSupportExt as _, Window, div, prelude::*, px, rgb};
use serde_json::{Value, json};
use tonaris_sync::core::{
    fields::entered,
    tables::MAX_TEXT_VALUE_LENGTH,
    wire::{Field, FieldType, Mutation},
};

pub(super) struct Entry {
    field: Field,
    applied: bool,
    input: Entity<InputState>,
    choice: Value,
    calendar: Option<(i32, time::Month)>,
    text: Option<Entity<TextareaState>>,
    base: Option<Value>,
}
impl Entry {
    pub(super) fn take_input(&self, cx: &App, lines: &mut Vec<String>) {
        let s = self.text.as_ref().map_or_else(
            || self.input.read(cx).value().to_string(),
            |t| t.read(cx).value().to_string(),
        );
        if !s.is_empty() && self.base.as_ref().and_then(Value::as_str) != Some(&s) {
            lines.push(s);
        }
    }
    pub const fn applied(&self) -> bool {
        self.applied
    }
    pub fn new(field: Field, w: &mut Window, cx: &mut Context<'_, Workspace>) -> Self {
        Self::with_value(field, None, w, cx)
    }
    pub fn with_value(
        field: Field,
        base: Option<Value>,
        w: &mut Window,
        cx: &mut Context<'_, Workspace>,
    ) -> Self {
        let value = base.clone().unwrap_or_default();
        let initial = value.as_str().unwrap_or_default().to_owned();
        let text = (field.r#type == FieldType::Text).then(|| {
            let area = cx.new(|cx| TextareaState::new(w, cx).rows(3));
            cx.observe(&area, |_, _, cx| cx.notify()).detach();
            area.update(cx, |v, cx| v.set_value(initial.clone(), w, cx));
            area
        });
        let input = input(initial, w, cx);
        if field.r#type == FieldType::Date {
            input.update(cx, |f, cx| f.set_placeholder("YYYY-MM-DD", w, cx));
        }
        Self {
            field,
            applied: base.is_some(),
            base,
            input,
            choice: value,
            calendar: None,
            text,
        }
    }
    #[cfg(test)]
    pub fn type_value(&self, raw: &str, w: &mut Window, cx: &mut Context<'_, Workspace>) {
        if let Some(area) = &self.text {
            area.update(cx, |v, cx| v.set_value(raw.to_owned(), w, cx));
        } else {
            self.input
                .update(cx, |v, cx| v.set_value(raw.to_owned(), w, cx));
        }
    }
    pub fn clear(&mut self, w: &mut Window, cx: &mut Context<'_, Workspace>) {
        self.choice = Value::Null;
        self.input.update(cx, |v, cx| v.set_value("", w, cx));
        if let Some(text) = &self.text {
            text.update(cx, |v, cx| v.set_value("", w, cx));
        }
    }
    pub fn changes(&self, album: &str, cx: &App) -> Result<Vec<Mutation>, String> {
        let mut edits = vec![];
        if let Some(base) = &self.base {
            let args = json!({"fieldId":self.field.id,"albumId":album});
            if self.applied {
                let value = self.value(cx)?;
                if &value != base {
                    let mut args = args;
                    args["value"] = value;
                    edits.push(
                        page::edit("fieldValue.set", args, json!({"value":base}))
                            .ok_or("Couldn’t save the field.")?,
                    );
                }
            } else {
                edits.push(command("fieldValue.remove", args)?);
            }
        } else {
            self.create(album, &mut edits, cx)?;
        }
        Ok(edits)
    }
    pub const fn existing(&self) -> bool {
        self.base.is_some()
    }
    pub const fn apply(&mut self, apply: bool) {
        self.applied = apply;
    }
    fn value(&self, cx: &App) -> Result<Value, String> {
        match self.field.r#type {
            FieldType::Text | FieldType::Number | FieldType::Date => {
                let raw = self.text.as_ref().map_or_else(
                    || self.input.read(cx).value().to_string(),
                    |t| t.read(cx).value().to_string(),
                );
                entered(&self.field.r#type, &raw)
                    .map(|value| json!(value))
                    .map_err(|e| format!("{}. {e}", self.field.name))
            }
            _ => Ok(self.choice.clone()),
        }
    }
    pub fn reconcile(&mut self, latest: &[Field]) -> bool {
        if let Some(new) = latest
            .iter()
            .find(|f| f.id == self.field.id && f.r#type == self.field.r#type)
        {
            self.field.clone_from(new);
            if matches!(
                new.r#type,
                FieldType::SingleChoice | FieldType::MultipleChoice
            ) && !self.choice.is_null()
            {
                let valid = |id: &Value| new.options.iter().any(|o| o.id == *id);
                if let Some(choices) = self.choice.as_array_mut() {
                    let size = choices.len();
                    choices.retain(valid);
                    if size == choices.len() {
                        return true;
                    }
                    if choices.is_empty() {
                        self.choice = Value::Null;
                    }
                    return false;
                }
                if !valid(&self.choice) {
                    self.choice = Value::Null;
                    return false;
                }
            }
        }
        true
    }
    pub fn matches(&self, new: &Field) -> bool {
        self.field.id == new.id && self.field.r#type == new.r#type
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
    }
    fn includes(&self, id: &Value) -> bool {
        self.choice == *id || self.choice.as_array().is_some_and(|a| a.contains(id))
    }
    pub fn render(&self, index: usize, cx: &Context<'_, Workspace>) -> Div {
        let name = self.field.name.clone();
        let row = div().flex().flex_col().gap(px(5.)).child(
            div()
                .id(format!("apply-{}", self.field.id))
                .focusable()
                .tab_stop(true)
                .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                .flex()
                .gap(px(9.))
                .cursor_pointer()
                .role(gpui_kit::Role::CheckBox)
                .aria_toggled(self.applied.into())
                .aria_label(name.clone())
                .items_center()
                .h(px(28.))
                .child(super::controls::checkmark(self.applied))
                .child(name)
                .on_click(cx.listener(move |v, _, w, cx| {
                    if let Some(entry) = v.form.fields.get_mut(index) {
                        entry.applied = !entry.applied;
                        if !entry.applied {
                            entry.clear(w, cx);
                        }
                    }
                    cx.notify();
                })),
        );
        if !self.applied {
            return row;
        }
        row.child(self.controls(index, cx))
    }
    pub fn controls(&self, index: usize, cx: &Context<'_, Workspace>) -> Div {
        let name = self.field.name.clone();
        let row = div().flex().flex_col().gap(px(6.));
        if let Some(text) = &self.text {
            return row
                .child(
                    style::textarea(text)
                        .id(format!("text-{}", self.field.id))
                        .accessibility_label(name)
                        .h(px(90.)),
                )
                .child(
                    muted(character_count(
                        text.read(cx).value().chars().count(),
                        MAX_TEXT_VALUE_LENGTH,
                    ))
                    .text_color(rgb(style::FG_TERTIARY))
                    .text_right(),
                );
        }
        let choices: Vec<_> = match self.field.r#type {
            FieldType::YesNo => {
                let key = match self.choice.as_bool() {
                    Some(true) => "yes",
                    Some(false) => "no",
                    None => "clear",
                };
                return super::controls::Choices::YesNo.group(
                    &format!("option-{index}"),
                    key,
                    cx,
                    move |v, key, w, cx| {
                        if let Some(entry) = v.active_field(index) {
                            entry.choice = match key {
                                "yes" => json!(true),
                                "no" => json!(false),
                                _ => Value::Null,
                            };
                        }
                        v.custom_choice(w, cx);
                    },
                );
            }
            FieldType::SingleChoice | FieldType::MultipleChoice => self
                .field
                .options
                .iter()
                .map(|o| (o.label.clone(), json!(o.id)))
                .collect(),
            _ => {
                let control = style::input(&self.input)
                    .id(format!("value-{}", self.field.id))
                    .accessibility_label(name);
                return if self.field.r#type == FieldType::Date {
                    self.date_picker(index, div().flex_1().min_w_0().child(control), cx)
                } else {
                    row.child(muted("Decimal number")).child(control)
                };
            }
        };
        if choices.is_empty() {
            return row.child(note("No options yet."));
        }
        if self.field.r#type == FieldType::SingleChoice {
            return self.single_choice(index, choices, cx);
        }
        self.multiple_choice(index, choices, cx)
    }
    fn multiple_choice(
        &self,
        index: usize,
        choices: Vec<(String, Value)>,
        cx: &Context<'_, Workspace>,
    ) -> Div {
        let mut group = div().flex().flex_wrap().gap(px(4.));
        for (i, (label, value)) in choices.into_iter().enumerate() {
            group = group.child(
                div()
                    .id(format!("option-{index}-{i}"))
                    .test_support()
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                    .px(px(6.))
                    .py(px(2.))
                    .rounded_md()
                    .cursor_pointer()
                    .when(self.includes(&value), |d| d.bg(rgb(style::BG_SELECTED)))
                    .aria_label(label.clone())
                    .role(gpui_kit::Role::CheckBox)
                    .aria_toggled(self.includes(&value).into())
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(28.))
                    .hover(|d| d.bg(rgb(style::BG_HOVER)))
                    .child(super::controls::checkmark(self.includes(&value)))
                    .child(note(label))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if let Some(entry) = v.active_field(index) {
                            entry.toggle(&value);
                        }
                        v.custom_choice(w, cx);
                    })),
            );
        }
        group
    }
}
impl Entry {
    fn single_choice(
        &self,
        index: usize,
        mut choices: Vec<(String, Value)>,
        cx: &Context<'_, Workspace>,
    ) -> Div {
        choices.push(("Clear".to_owned(), Value::Null));
        let mut list = div()
            .id(format!("select-{index}"))
            .role(gpui_kit::Role::ListBox)
            .aria_label(self.field.name.clone())
            .p(px(4.))
            .border_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .rounded_md()
            .flex()
            .flex_col();
        for (i, (label, value)) in choices.into_iter().enumerate() {
            let active = self.choice == value;
            list = list.child(
                div()
                    .id(format!("option-{index}-{i}"))
                    .role(gpui_kit::Role::ListBoxOption)
                    .aria_label(label.clone())
                    .aria_selected(active)
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(28.))
                    .px(px(8.))
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(style::BG_HOVER)))
                    .when(active, |d| d.bg(rgb(style::BG_SELECTED)))
                    .child(
                        style::icon("Check", style::FG_PRIMARY)
                            .size(px(14.))
                            .when(!active, |d| d.opacity(0.)),
                    )
                    .child(div().min_w_0().truncate().child(label))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if let Some(entry) = v.active_field(index) {
                            entry.choice.clone_from(&value);
                        }
                        v.custom_choice(w, cx);
                    }))
                    .test_support(),
            );
        }
        div().child(list)
    }
    fn calendar_month(raw: &str) -> (i32, time::Month) {
        use time::{Month, OffsetDateTime};
        raw.split_once('-')
            .and_then(|(y, rest)| {
                let year = y.parse::<i32>().ok().filter(|y| (100..=9999).contains(y))?;
                let month = Month::try_from(rest.split_once('-')?.0.parse::<u8>().ok()?).ok()?;
                Some((year, month))
            })
            .unwrap_or_else(|| {
                let now = OffsetDateTime::now_utc();
                (now.year(), now.month())
            })
    }
    fn date_picker(&self, index: usize, input: Div, cx: &Context<'_, Workspace>) -> Div {
        use super::toolbar::button;
        use time::{Date, Month};
        let raw = self.input.read(cx).value().to_string();
        let initial = Self::calendar_month(&raw);
        let mut body = div().flex().flex_col().gap(px(4.)).child(
            line().child(input).child(
                button("Choose date")
                    .px(px(6.))
                    .h(px(32.))
                    .child(if self.calendar.is_some() {
                        "Hide calendar"
                    } else {
                        "Choose date…"
                    })
                    .test_support()
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(e) = v.active_field(index) {
                            e.calendar = e.calendar.is_none().then_some(initial);
                        }
                        cx.notify();
                    })),
            ),
        );
        let Some((year, month)) = self.calendar else {
            return body;
        };
        let Ok(first) = Date::from_calendar_date(year, month, 1) else {
            return body;
        };
        let previous = (year - i32::from(month == Month::January), month.previous());
        let next = (year + i32::from(month == Month::December), month.next());
        let change = |id, label: &'static str, target: (i32, Month)| {
            button(id)
                .w(px(32.))
                .child(label)
                .on_click(cx.listener(move |v, _, _, cx| {
                    if (100..=9999).contains(&target.0)
                        && let Some(e) = v.active_field(index)
                    {
                        e.calendar = Some(target);
                    }
                    cx.notify();
                }))
        };
        body = body.child(
            div()
                .w(px(252.))
                .flex()
                .items_center()
                .justify_between()
                .child(change("Previous month", "‹", previous))
                .child(format!("{month} {year}"))
                .child(change("Next month", "›", next)),
        );
        let mut grid = div().w(px(252.)).flex().flex_wrap();
        for day in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
            grid = grid.child(note(day).w(px(36.)).text_center().text_size(px(11.)));
        }
        for _ in 0..first.weekday().number_days_from_monday() {
            grid = grid.child(div().w(px(36.)));
        }
        for day in 1..=month.length(year) {
            let label = format!("{year:04}-{:02}-{day:02}", u8::from(month));
            grid = grid.child(
                div()
                    .id(format!("day-{day}"))
                    .role(gpui_kit::Role::Button)
                    .aria_label(label.clone())
                    .w(px(36.))
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                    .rounded_md()
                    .hover(|h| h.bg(rgb(style::BG_HOVER)))
                    .cursor_pointer()
                    .when(raw == label, |d| d.bg(rgb(style::BG_SELECTED)))
                    .child(day.to_string())
                    .test_support()
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if let Some(e) = v.active_field(index) {
                            e.input
                                .update(cx, |field, cx| field.set_value(label.clone(), w, cx));
                            e.calendar = None;
                        }
                        v.custom_choice(w, cx);
                    })),
            );
        }
        body.child(grid)
    }
}
