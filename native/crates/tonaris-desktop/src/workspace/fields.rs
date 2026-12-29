//! Account definitions and per-album values. Only the server can authorize
//! removing a definition or an option from a signed-in collection.
use super::{
    Dialog, Workspace,
    capture::{command, id},
    content::{heading, note},
    editor::input,
    field_form::Entry,
    page::edit,
    toolbar::button,
};
use crate::{backend, startup::Action, style};
use gpui_cn::InputState;
use gpui_kit::{
    App, Context, Div, Entity, Task, TestSupportExt as _, Window, div, prelude::*, px, rgb,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use tonaris_sync::{
    Access, CollectionSnapshot, Save, Stage,
    core::{
        fields::unique,
        tables::{MAX_FIELD_OPTIONS, MAX_FIELDS},
        wire::{Command, Field, FieldOptionsItem, FieldType, Mutation},
    },
};

#[derive(Default)]
pub(super) struct Fields {
    pub data: Definitions,
    pub settings: bool,
    expanded: Option<String>,
    applying: Option<String>,
    form: Option<Form>,
    usage: Option<HashMap<String, Counts>>,
    reading: Option<Task<()>>,
    checked: Option<u64>,
}
#[derive(Default)]
pub(super) struct Definitions {
    pub(super) fields: Vec<Field>,
    errors: Vec<Refusal>,
    demo: Option<Vec<(Value, bool)>>,
}
struct Refusal {
    album: Option<String>,
    id: String,
    field: String,
    option: Option<String>,
    detail: String,
    destructive: bool,
    conflict: bool,
}
#[derive(Clone, Copy, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Counts {
    albums: u64,
    in_trash: u64,
}
impl Counts {
    const fn used(self) -> bool {
        self.albums > 0 || self.in_trash > 0
    }
    fn subtitle(self) -> String {
        format!("{} active · {} in Trash", self.albums, self.in_trash)
    }
    fn refusal(self) -> String {
        let n = self.albums + self.in_trash;
        let trash = if self.in_trash > 0 {
            format!(" ({} in Trash)", self.in_trash)
        } else {
            String::new()
        };
        format!(
            "Used by {n} album{}{trash}. Create a new field of the type you need instead.",
            if n == 1 { "" } else { "s" }
        )
    }
}
#[derive(Deserialize)]
struct Usage {
    fields: Vec<Used>,
}
#[derive(Deserialize)]
struct Used {
    #[serde(rename = "fieldId")]
    field: String,
    #[serde(flatten)]
    counts: Counts,
}

#[derive(Deserialize)]
struct Scope {
    field: Identity,
    option: Option<FieldOptionsItem>,
    options: Option<Vec<FieldOptionsItem>>,
    #[serde(flatten)]
    counts: Counts,
    shared: u64,
    #[serde(rename = "scopeHash")]
    hash: String,
}
#[derive(Deserialize)]
struct Identity {
    id: String,
    name: String,
    r#type: Option<FieldType>,
}

fn refusal(save: &Save) -> Option<Refusal> {
    if !matches!(
        save.stage,
        Stage::Failed | Stage::NeedsInput | Stage::Conflict
    ) {
        return None;
    }
    let (field, option, destructive) = match &save.mutation.command {
        Command::FieldCreate(c) => (&c.args.id, None, false),
        Command::FieldRename(c) => (&c.args.id, None, false),
        Command::FieldRenameOption(c) => (&c.args.field_id, None, false),
        Command::FieldAddOption(c) => (&c.args.field_id, None, false),
        Command::FieldValueSet(c) => (&c.args.field_id, None, false),
        Command::FieldValueApply(c) => (&c.args.field_id, None, false),
        Command::FieldValueRemove(c) => (&c.args.field_id, None, false),
        Command::FieldDelete(c) => (&c.args.id, None, true),
        Command::FieldRemoveOption(c) => (&c.args.field_id, Some(c.args.option_id.clone()), true),
        Command::FieldChangeType(c) => (&c.args.id, None, false),
        _ => return None,
    };
    Some(Refusal {
        album: json!(save.mutation)["args"]["albumId"]
            .as_str()
            .map(str::to_owned),
        id: save.mutation.mutation_id.clone(),
        field: field.clone(),
        option,
        destructive,
        conflict: save.stage == Stage::Conflict,
        detail: json!(save.outcome)["problem"]["detail"]
            .as_str()
            .unwrap_or("The field changed. Review the conflict in Activity.")
            .into(),
    })
}
impl Definitions {
    fn issues(&self, album: &str) -> impl Iterator<Item = Div> {
        self.errors
            .iter()
            .filter(move |e| e.album.as_deref() == Some(album))
            .map(|e| note(e.detail.clone()))
    }
    pub fn read(copy: &CollectionSnapshot, demo: bool, saves: &[Save]) -> anyhow::Result<Self> {
        if !matches!(copy.access, Access::Owned | Access::Edit) {
            return Ok(Self::default());
        }
        let fields = copy
            .all("field")?
            .iter()
            .map(Field::deserialize)
            .collect::<Result<_, _>>()?;
        let demo = if demo {
            Some(
                copy.all("fieldValue")?
                    .iter()
                    .cloned()
                    .map(|r| (r, false))
                    .chain(copy.demo_trashed_fields()?.into_iter().map(|r| (r, true)))
                    .collect(),
            )
        } else {
            None
        };
        Ok(Self {
            fields,
            demo,
            errors: saves.iter().filter_map(refusal).collect(),
        })
    }
    fn count(&self, id: &str, option: Option<&str>) -> Option<Counts> {
        let mut counts = Counts::default();
        for (row, trash) in self.demo.as_ref()? {
            if row["fieldId"] == id && option.is_none_or(|key| selected(&row["value"], key)) {
                if *trash {
                    counts.in_trash += 1;
                } else {
                    counts.albums += 1;
                }
            }
        }
        Some(counts)
    }
}
fn selected(value: &Value, key: &str) -> bool {
    value == key
        || value
            .as_array()
            .is_some_and(|ids| ids.iter().any(|id| id == key))
}
const fn kind(t: &FieldType) -> &'static str {
    match t {
        FieldType::Text => "Text",
        FieldType::Number => "Number",
        FieldType::Date => "Date",
        FieldType::YesNo => "Yes or no",
        FieldType::SingleChoice => "Single choice",
        FieldType::MultipleChoice => "Multiple choice",
        FieldType::Unknown(_) => "Unknown type",
    }
}
const fn choice(t: &FieldType) -> bool {
    matches!(t, FieldType::SingleChoice | FieldType::MultipleChoice)
}
fn labels(options: &[FieldOptionsItem]) -> String {
    options
        .iter()
        .map(|o| o.label.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
fn display(field: &Field, value: Option<&Value>) -> String {
    match value {
        None => "Unused".into(),
        Some(Value::Null) => "Empty".into(),
        Some(Value::Bool(b)) => if *b { "Yes" } else { "No" }.into(),
        Some(v) if choice(&field.r#type) => {
            let chosen = field
                .options
                .iter()
                .filter(|o| selected(v, &o.id))
                .map(|o| o.label.as_str())
                .collect::<Vec<_>>();
            if chosen.is_empty() || chosen.len() != v.as_array().map_or(1, Vec::len) {
                "Unknown".into()
            } else {
                chosen.join(", ")
            }
        }
        Some(v) => v.as_str().unwrap_or("Unknown").to_owned(),
    }
}
#[derive(Clone)]
enum Mode {
    Create,
    Definition,
    Option(Option<String>),
    Destroy(Option<String>),
    Album(String),
}
struct Form {
    mode: Mode,
    field: Field,
    name: Entity<InputState>,
    kind: FieldType,
    entry: Option<Entry>,
    retry: Option<String>,
    error: Option<String>,
    scope: Option<Scope>,
    loading: Option<Task<()>>,
    cancel: gpui_kit::FocusHandle,
}
impl Form {
    const fn title(&self) -> &'static str {
        match self.mode {
            Mode::Create => "New field",
            Mode::Definition => "Edit field",
            Mode::Option(None) => "New option",
            Mode::Option(Some(_)) => "Rename option",
            Mode::Destroy(None) => "Delete field",
            Mode::Destroy(Some(_)) => "Remove option",
            Mode::Album(_) => "Album field",
        }
    }
    fn request(&self) -> Option<String> {
        let id = &self.field.id;
        match &self.mode {
            Mode::Destroy(None) => Some(format!("/v1/fields/{id}/deletion")),
            Mode::Destroy(Some(key)) => Some(format!("/v1/fields/{id}/options/{key}/removal")),
            _ => None,
        }
    }
    fn option_edits(
        &self,
        key: Option<&str>,
        current: &Field,
        raw: &str,
        items: &mut Vec<Mutation>,
    ) -> Result<(), String> {
        let f = &self.field;
        let options = &current.options;
        let label = unique(
            raw,
            options
                .iter()
                .filter(|o| Some(o.id.as_str()) != key)
                .map(|o| o.label.as_str()),
            true,
        )?;
        if let Some(key) = key {
            let base = f
                .options
                .iter()
                .find(|o| o.id == key)
                .ok_or("Option removed.")?;
            if label != base.label {
                items.push(
                    edit(
                        "field.renameOption",
                        json!({"fieldId":f.id,"optionId":key,"label":label}),
                        json!({"label":base.label}),
                    )
                    .ok_or("Couldn’t rename the option.")?,
                );
            }
        } else {
            if options.len() >= MAX_FIELD_OPTIONS {
                return Err(format!(
                    "A choice field can have at most {MAX_FIELD_OPTIONS} options."
                ));
            }
            items.push(command(
                "field.addOption",
                json!({"fieldId":f.id,"id":id()?,"label":label}),
            )?);
        }

        Ok(())
    }
    fn mutations(
        &self,
        fields: &Fields,
        definitions: &Definitions,
        cx: &App,
    ) -> Result<Vec<Mutation>, String> {
        let f = &self.field;
        let raw = self.name.read(cx).value();
        let mut items = vec![];
        let current = definitions.fields.iter().find(|row| row.id == f.id);
        if !matches!(self.mode, Mode::Create) && current.is_none() {
            return Err("This field was deleted.".into());
        }
        match &self.mode {
            Mode::Create | Mode::Definition => {
                let name = unique(
                    &raw,
                    fields
                        .data
                        .fields
                        .iter()
                        .filter(|r| r.id != f.id)
                        .map(|r| r.name.as_str()),
                    false,
                )?;
                if matches!(self.mode, Mode::Create) {
                    if fields.data.fields.len() >= MAX_FIELDS {
                        return Err(format!("You can have up to {MAX_FIELDS} fields."));
                    }
                    items.push(command(
                        "field.create",
                        json!({"id":f.id,"name":name,"type":self.kind,"options":[]}),
                    )?);
                } else {
                    if self.kind != f.r#type {
                        let counts = fields
                            .count(&f.id)
                            .ok_or("Check usage before changing the type.")?;
                        if counts.used() {
                            return Err(counts.refusal());
                        }
                        if current.is_some_and(|c| json!(c.options) != json!(f.options)) {
                            return Err(
                                "The options changed. Open the field again to review them.".into(),
                            );
                        }
                        items.push(
                            edit(
                                "field.changeType",
                                json!({"id":f.id,"type":self.kind}),
                                json!({"type":f.r#type}),
                            )
                            .ok_or("Couldn’t change the type.")?,
                        );
                    }
                    if name != f.name {
                        items.push(
                            edit(
                                "field.rename",
                                json!({"id":f.id,"name":name}),
                                json!({"name":f.name}),
                            )
                            .ok_or("Couldn’t rename this field.")?,
                        );
                    }
                }
            }
            Mode::Option(key) => {
                self.option_edits(
                    key.as_deref(),
                    current.ok_or("Field deleted.")?,
                    &raw,
                    &mut items,
                )?;
            }
            Mode::Destroy(key) => items.push(
                self.scope
                    .as_ref()
                    .ok_or("Check affected albums first.")?
                    .removal(&f.id, key.as_deref())?,
            ),
            Mode::Album(album) => {
                let row = current.ok_or("This field was deleted.")?;
                if row.r#type != f.r#type || json!(row.options) != json!(f.options) {
                    return Err("This field changed. Open it again to review the options.".into());
                }
                return self
                    .entry
                    .as_ref()
                    .ok_or("Album unavailable.")?
                    .changes(album, cx);
            }
        }
        Ok(items)
    }
}
impl Scope {
    fn removal(&self, field: &str, key: Option<&str>) -> Result<Mutation, String> {
        if self.field.id != field
            || self.hash.is_empty()
            || self.option.as_ref().map(|o| o.id.as_str()) != key
        {
            return Err("Couldn’t verify the affected albums.".into());
        }
        if let Some(key) = key {
            let mut args = json!({"fieldId":field,"optionId":key});
            if self.counts.used() {
                args["scopeHash"] = json!(self.hash);
            }
            command("field.removeOption", args)
        } else {
            if self.options.is_none() || self.field.r#type.is_none() {
                return Err("Couldn’t check the field.".into());
            }
            command("field.delete", json!({"id":field,"scopeHash":self.hash}))
        }
    }
}
impl Fields {
    fn count(&self, id: &str) -> Option<Counts> {
        self.data
            .count(id, None)
            .or_else(|| self.usage.as_ref()?.get(id).copied())
    }
    pub fn take_input(&self, cx: &gpui_kit::App, lines: &mut Vec<String>) {
        if let Some(entry) = self.form.as_ref().and_then(|f| f.entry.as_ref()) {
            entry.take_input(cx, lines);
        }
    }
    pub fn close(&mut self) {
        self.form = None;
    }
}
impl Workspace {
    pub(super) fn check_fields(&mut self, cx: &Context<'_, Self>) {
        if self.nav.current.id != "settings" || !self.fields.settings {
            self.fields.checked = None;
            self.fields.reading = None;
            return;
        }
        let Some(remote) = self
            .library
            .artwork
            .clone()
            .filter(|_| !self.library.offline)
        else {
            self.fields.checked = None;
            self.fields.usage = None;
            self.fields.reading = None;
            return;
        };
        if self.fields.checked.is_some() && self.fields.checked == self.library.copy.seq {
            return;
        }
        self.fields.checked = self.library.copy.seq;
        self.fields.usage = None;
        let request = remote
            .runtime
            .spawn(async move { backend::read::<Usage>(&remote.api, "/v1/fields/usage").await });
        self.fields.reading = Some(cx.spawn(async move |view, cx| {
            let response = request.await;
            let _ = view.update(cx, |v, cx| {
                v.fields.usage = response
                    .ok()
                    .and_then(Result::ok)
                    .map(|d| d.fields.into_iter().map(|f| (f.field, f.counts)).collect());
                v.fields.reading = None;
                cx.notify();
            });
        }));
    }
    pub(super) fn field_settings(&mut self, cx: &mut Context<'_, Self>) {
        self.fields.settings = true;
        self.scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
        self.check_fields(cx);
        cx.notify();
    }
    pub(super) fn active_field(&mut self, index: usize) -> Option<&mut Entry> {
        match self.dialog {
            None => self
                .inspector
                .editor
                .as_mut()?
                .custom
                .get_mut(index)
                .map(|a| &mut a.entry),
            Some(Dialog::Add) => self.form.fields.get_mut(index),
            Some(Dialog::Field) => self.fields.form.as_mut()?.entry.as_mut(),
            _ => None,
        }
    }
    fn create_field(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        match id() {
            Ok(id) => self.field_form(
                Field {
                    id,
                    name: String::new(),
                    r#type: FieldType::Text,
                    options: vec![],
                    extra: std::collections::BTreeMap::default(),
                },
                Mode::Create,
                None,
                w,
                cx,
            ),
            Err(error) => self.message = Some(error),
        }
    }
    fn field_form(
        &mut self,
        field: Field,
        mode: Mode,
        retry: Option<String>,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let label = match &mode {
            Mode::Option(key) => field
                .options
                .iter()
                .find(|o| Some(&o.id) == key.as_ref())
                .map_or_default(|o| o.label.clone()),
            _ => field.name.clone(),
        };
        let entry = if let Mode::Album(album) = &mode {
            if !self.field_access() || !self.device.editing {
                return;
            }
            let Ok(existing) = self
                .library
                .shared(&self.nav.current.id)
                .unwrap_or(&self.library.copy)
                .record::<Value>("fieldValue", &format!("{album}:{}", field.id))
            else {
                return;
            };
            let mut entry = Entry::with_value(
                field.clone(),
                existing.map(|row| row["value"].clone()),
                w,
                cx,
            );
            entry.apply(true);
            Some(entry)
        } else {
            None
        };
        let name = input(label, w, cx);
        let focus = matches!(mode, Mode::Definition | Mode::Create | Mode::Option(_));
        let destroy = matches!(mode, Mode::Destroy(_));
        self.fields.form = Some(Form {
            mode,
            kind: field.r#type.clone(),
            field,
            entry,
            name: name.clone(),
            error: None,
            retry,
            scope: None,
            loading: None,
            cancel: cx.focus_handle().tab_stop(true),
        });
        self.open(Dialog::Field, w, cx);
        if focus {
            name.update(cx, |v, cx| v.focus(w, cx));
        }
        if destroy {
            self.read_scope(w, cx);
        }
    }
    fn read_scope(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(form) = &mut self.fields.form else {
            return;
        };
        let Some(path) = form.request() else { return };
        let Mode::Destroy(key) = &form.mode else {
            return;
        };
        form.error = None;
        form.scope = None;
        let field = &form.field;
        if let Some(counts) = self.fields.data.count(&field.id, key.as_deref()) {
            let scope = Scope {
                field: Identity {
                    id: field.id.clone(),
                    name: field.name.clone(),
                    r#type: Some(field.r#type.clone()),
                },
                option: field
                    .options
                    .iter()
                    .find(|o| Some(&o.id) == key.as_ref())
                    .cloned(),
                options: Some(field.options.clone()),
                shared: 0,
                counts,
                hash: "demo".into(),
            };
            self.checked_scope(Some(scope), w, cx);
        } else if let Some(remote) = self
            .library
            .artwork
            .clone()
            .filter(|_| !self.library.offline)
        {
            let read = remote
                .runtime
                .spawn(async move { backend::read::<Scope>(&remote.api, &path).await });
            form.loading = Some(cx.spawn_in(w, async move |view, cx| {
                let result = read.await;
                let _ = view.update_in(cx, |v, w, cx| {
                    v.checked_scope(result.ok().and_then(Result::ok), w, cx);
                });
            }));
        } else {
            form.error = Some("Reconnect to check affected albums.".into());
        }
        cx.notify();
    }
    fn checked_scope(&mut self, scope: Option<Scope>, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(f) = &mut self.fields.form else {
            return;
        };
        if self.dialog != Some(Dialog::Field) {
            return;
        }
        f.loading = None;
        let Some(scope) = scope else {
            f.error = Some("Couldn’t check affected albums. Try again.".into());
            cx.notify();
            return;
        };
        let immediate = scope.option.is_some() && !scope.counts.used() && f.retry.is_none();
        f.scope = Some(scope);
        if !immediate {
            f.cancel.focus(w, cx);
        }
        if immediate {
            self.save_field(true, w, cx);
        }
        cx.notify();
    }
    pub(super) fn save_field(
        &mut self,
        confirmed: bool,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(f) = &self.fields.form else { return };
        if matches!(f.mode, Mode::Destroy(_)) && !confirmed {
            return;
        }
        if matches!(f.mode, Mode::Album(_)) && !self.field_access() {
            self.close(w, cx);
            return;
        }
        let Some(definitions) = self.visible_definitions() else {
            return;
        };
        match f.mutations(&self.fields, definitions, cx) {
            Err(e) => {
                if let Some(form) = &mut self.fields.form {
                    form.error = Some(e);
                }
            }
            Ok(items) => {
                if !items.is_empty() {
                    if matches!(f.mode, Mode::Create | Mode::Definition) {
                        self.fields.expanded = Some(f.field.id.clone());
                    }
                    if let Some(root) = crate::active_share::root(&self.nav.current.id) {
                        if matches!(f.mode, Mode::Album(_)) {
                            self.send(Action::EditShare(root.into(), items));
                        }
                    } else if let Some(retry) = &f.retry {
                        self.send(Action::ReplaceAttempt(retry.clone(), Some(items)));
                    } else {
                        self.send(Action::Edit(items));
                    }
                }
                self.close(w, cx);
            }
        }
        cx.notify();
    }
    pub(super) fn visible_definitions(&self) -> Option<&Definitions> {
        if self.nav.current.id.starts_with("shared/") {
            self.page
                .as_ref()
                .filter(|p| p.route == self.nav.current.id)?
                .shared_fields
                .as_ref()
        } else {
            Some(&self.fields.data)
        }
    }
    pub(super) fn field_access(&self) -> bool {
        if self.nav.current.id.starts_with("shared/") {
            self.library
                .shared(&self.nav.current.id)
                .is_some_and(|c| c.access == Access::Edit)
        } else {
            self.library.copy.access == Access::Owned
        }
    }
    pub(super) fn field_rows(&self, album: &str) -> Option<std::sync::Arc<Vec<Value>>> {
        self.library
            .shared(&self.nav.current.id)
            .unwrap_or(&self.library.copy)
            .group("fieldValue", album)
            .ok()
    }
    fn field_marker(&self, f: &Field, album: &str) -> Div {
        div()
            .flex()
            .gap(px(6.))
            .child(note(f.name.clone()).text_size(px(12.)))
            .children(self.activity.marker(&format!("{album}:{}", f.id), false))
    }
    fn add_field_button(key: String, open: bool, cx: &Context<'_, Self>) -> Div {
        line().child(
            button("Add field")
                .gap(px(5.))
                .child(style::icon(
                    if open { "ChevronDown" } else { "Plus" },
                    style::FG_SECONDARY,
                ))
                .child("Add field")
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.fields.applying = (!open).then(|| key.clone());
                    cx.notify();
                }))
                .test_support(),
        )
    }
    pub(super) fn album_fields(&self, mut body: Div, album: &str, cx: &Context<'_, Self>) -> Div {
        let Some(definitions) = self.visible_definitions() else {
            return body;
        };
        if !self.field_access() || definitions.fields.is_empty() {
            return body;
        }
        let Some(rows) = self
            .field_rows(album)
            .filter(|rows| !rows.is_empty() || self.device.editing)
        else {
            return body;
        };
        body = body.child(super::inspector::section("Custom fields"));
        body = body.children(definitions.issues(album));
        let applied = |f: &Field| rows.iter().any(|r| r["fieldId"] == f.id);
        let mut unused = false;
        for f in definitions
            .fields
            .iter()
            .filter(|f| applied(f))
            .chain(definitions.fields.iter().filter(|f| !applied(f)))
        {
            if !applied(f) && !unused {
                if !self.device.editing {
                    break;
                }
                let open = self.fields.applying.as_deref() == Some(album);
                body = body.child(Self::add_field_button(album.to_owned(), open, cx));
                if !open {
                    break;
                }
                unused = true;
            }
            let value = rows
                .iter()
                .find(|r| r["fieldId"] == f.id)
                .and_then(|r| r.get("value"));
            let label = display(f, value);
            if self.dialog != Some(Dialog::Field)
                && let Some((i, a)) = self
                    .inspector
                    .editor
                    .as_ref()
                    .filter(|e| e.id == album)
                    .and_then(|e| e.custom.iter().enumerate().find(|(_, a)| a.id() == f.id))
            {
                body = body.child(a.row(i, self.field_marker(f, album), label, cx));
                continue;
            }
            let line = div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .w_full()
                .child(self.field_marker(f, album))
                .child(
                    div()
                        .when(value.is_none_or(Value::is_null), |d| {
                            d.text_color(rgb(style::FG_TERTIARY))
                        })
                        .child(label.clone()),
                );
            if self.device.editing && !matches!(f.r#type, FieldType::Unknown(_)) {
                let field = f.clone();
                let album = album.to_owned();
                body = body.child(
                    div()
                        .id(format!("edit-field-{}", f.id))
                        .role(gpui_kit::Role::Button)
                        .aria_label(format!("{} · {label}", f.name))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                        .cursor_pointer()
                        .rounded_md()
                        .py(px(4.))
                        .px(px(6.))
                        .hover(|d| d.bg(rgb(style::BG_HOVER)))
                        .flex()
                        .items_center()
                        .child(line.flex_1().min_w_0())
                        .child(style::icon(
                            if value.is_none() { "Plus" } else { "Pencil" },
                            style::FG_SECONDARY,
                        ))
                        .on_click(cx.listener(move |v, _, w, cx| {
                            v.field_form(field.clone(), Mode::Album(album.clone()), None, w, cx);
                        }))
                        .test_support(),
                );
            } else {
                body = body.child(line);
            }
        }
        body
    }
}
fn line() -> Div {
    div().flex().items_center().gap(px(8.))
}
fn stack() -> Div {
    div().flex().flex_col().gap(px(8.))
}
impl Workspace {
    pub(super) fn definitions(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let fields = &self.fields.data.fields;
        let mut list = stack().max_w(px(720.)).child(
            line()
                .child(heading("Custom fields"))
                .child(note(format!("{} / {MAX_FIELDS}", fields.len())).flex_1())
                .when(fields.len() < MAX_FIELDS, |d| {
                    d.child(
                        button("New field")
                            .px(px(12.))
                            .bg(rgb(style::BG_SELECTED))
                            .child("New field")
                            .on_click(cx.listener(|v, _, w, cx| v.create_field(w, cx)))
                            .test_support(),
                    )
                }),
        );
        if fields.is_empty() {
            list = list.child(note(
                "Create a field here, then apply it to any album in Edit.",
            ));
        }
        if self.fields.usage.is_none() && self.fields.data.demo.is_none() {
            if self.fields.reading.is_some() {
                list = list.child(note("Checking usage…"));
            } else {
                list = list.child(
                    line().child(note("Usage unavailable.")).child(
                        button("Check usage")
                            .px(px(8.))
                            .child("Try again")
                            .on_click(cx.listener(|v, _, _, cx| {
                                v.fields.checked = None;
                                v.check_fields(cx);
                                cx.notify();
                            })),
                    ),
                );
            }
        }
        for e in self
            .fields
            .data
            .errors
            .iter()
            .filter(|e| !fields.iter().any(|f| f.id == e.field))
        {
            if e.conflict {
                list = list.child(note(e.detail.clone()));
                continue;
            }
            let retry = e.id.clone();
            list = list.child(
                line()
                    .id(retry.clone())
                    .child(note(e.detail.clone()))
                    .child(
                        button("Dismiss field error")
                            .px(px(8.))
                            .child("Dismiss")
                            .on_click(cx.listener(move |v, _, _, _| {
                                v.send(Action::ReplaceAttempt(retry.clone(), Some(vec![])));
                            })),
                    ),
            );
        }
        for f in fields {
            let item = self.definition(f, cx);
            list = list.child(item);
        }
        body = body.child(list);
        body
    }
    fn definition(&self, f: &Field, cx: &Context<'_, Self>) -> impl IntoElement {
        let id = f.id.clone();
        let open = self.fields.expanded.as_ref() == Some(&id);
        let name = format!("{} · {}", f.name, kind(&f.r#type));
        let usage = self
            .fields
            .count(&id)
            .map_or_else(|| "Checking usage".into(), Counts::subtitle);
        let mut item = stack()
            .id(format!("definition-{id}"))
            .border_t_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .pt(px(9.))
            .child(
                line()
                    .child(
                        line()
                            .id("Expand field")
                            .role(gpui_kit::Role::Button)
                            .aria_label(name)
                            .focusable()
                            .tab_stop(true)
                            .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .child(style::icon(
                                if open { "ChevronDown" } else { "ChevronRight" },
                                style::FG_TERTIARY,
                            ))
                            .child(
                                stack()
                                    .gap(px(3.))
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().truncate().child(f.name.clone()))
                                    .child(note(kind(&f.r#type)).text_size(px(12.))),
                            )
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.fields.expanded = (!open).then(|| id.clone());
                                cx.notify();
                            }))
                            .test_support(),
                    )
                    .child(note(usage).text_size(px(12.)))
                    .child(Self::field_action(f, Mode::Definition, None, cx)),
            );
        if open {
            if choice(&f.r#type) {
                item = item.child(Self::options(f, cx));
            }
            item = item.child(line().justify_end().child(Self::field_action(
                f,
                Mode::Destroy(None),
                None,
                cx,
            )));
        }
        for e in self.fields.data.errors.iter().filter(|e| e.field == f.id) {
            if e.conflict {
                item = item.child(note(e.detail.clone()));
                continue;
            }
            let retry = e.id.clone();
            item = item.child(note(e.detail.clone())).child(
                line()
                    .when(e.destructive, |d| {
                        d.child(Self::field_action(
                            f,
                            Mode::Destroy(e.option.clone()),
                            Some(e.id.clone()),
                            cx,
                        ))
                    })
                    .child(
                        button("Dismiss field error")
                            .px(px(8.))
                            .child("Dismiss")
                            .on_click(cx.listener(move |v, _, _, _| {
                                v.send(Action::ReplaceAttempt(retry.clone(), Some(vec![])));
                            })),
                    ),
            );
        }
        item
    }
    fn field_action(
        field: &Field,
        mode: Mode,
        retry: Option<String>,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let field = field.clone();
        let (title, label) = match &mode {
            _ if retry.is_some() => ("Review again", "Review again"),
            Mode::Definition => ("Edit field", "Edit"),
            Mode::Option(Some(_)) => ("Rename option", "Rename"),
            Mode::Option(None) => ("Add option", "Add option"),
            Mode::Destroy(Some(_)) => ("Remove option", "Remove"),
            Mode::Destroy(None) => ("Delete field", "Delete field…"),
            Mode::Create => ("New field", "New field"),
            Mode::Album(_) => ("Apply field", "Apply field"),
        };
        button(title)
            .px(px(10.))
            .child(label)
            .on_click(cx.listener(move |v, _, w, cx| {
                v.field_form(field.clone(), mode.clone(), retry.clone(), w, cx);
            }))
            .test_support()
    }
    fn options(f: &Field, cx: &Context<'_, Self>) -> Div {
        let mut list = stack().ml(px(26.)).gap(px(2.)).child(
            line()
                .child(note(format!("{} / {MAX_FIELD_OPTIONS} options", f.options.len())).flex_1())
                .when(f.options.len() < MAX_FIELD_OPTIONS, |d| {
                    d.child(Self::field_action(f, Mode::Option(None), None, cx))
                }),
        );
        for option in &f.options {
            list = list.child(
                line()
                    .id(option.id.clone())
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .child(option.label.clone()),
                    )
                    .child(Self::field_action(
                        f,
                        Mode::Option(Some(option.id.clone())),
                        None,
                        cx,
                    ))
                    .child(Self::field_action(
                        f,
                        Mode::Destroy(Some(option.id.clone())),
                        None,
                        cx,
                    )),
            );
        }
        list
    }
    pub(super) fn field_title(&self) -> &'static str {
        self.fields.form.as_ref().map_or("Field", Form::title)
    }
    fn type_picker(&self, f: &Form, cx: &Context<'_, Self>) -> Div {
        let mut body = stack().child(note("Type"));
        let counts = self.fields.count(&f.field.id);
        if matches!(f.mode, Mode::Definition) && counts.is_none_or(Counts::used) {
            return body
                .child(kind(&f.field.r#type))
                .child(note(counts.map_or_else(
                    || "Check usage before changing the type.".into(),
                    Counts::refusal,
                )));
        }
        let mut buttons = line().flex_wrap().gap(px(4.));
        for t in FieldType::ALL {
            let key = kind(t);
            buttons = buttons.child(
                button(key)
                    .px(px(9.))
                    .when(&f.kind == t, |d| {
                        d.bg(rgb(style::BG_SELECTED))
                            .text_color(rgb(style::FG_PRIMARY))
                    })
                    .child(key)
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(form) = &mut v.fields.form {
                            form.kind = t.clone();
                            form.error = None;
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        body = body.child(buttons);
        if !choice(&f.kind) && !f.field.options.is_empty() {
            body = body.child(note(format!(
                "Changing to {} discards these options. {}",
                kind(&f.kind),
                labels(&f.field.options)
            )));
        } else if matches!(f.mode, Mode::Create) && choice(&f.kind) {
            body = body.child(note("Add options to this field after saving it."));
        }
        body
    }
    fn impact(scope: &Scope) -> Div {
        let mut body = stack()
            .child(heading(scope.field.name.clone()))
            .child(note(scope.counts.subtitle()));
        if let Some(o) = &scope.option {
            body=body.child(format!("Remove ‘{}’ from this field and all albums that chose it? Albums keep their other choices. Removing the last choice leaves the field empty. You can’t undo this.",o.label));
        } else {
            if let Some(t) = &scope.field.r#type {
                body = body.child(note(kind(t)));
            }
            if let Some(options) = scope.options.as_ref().filter(|o| !o.is_empty()) {
                body = body.child(format!("Options to delete · {}", labels(options)));
            }
            body=body.child("Permanently delete this field, its options and all its values across your collection, including albums in Trash? You can’t undo this. Restoring an album won’t bring the field back.");
        }
        if scope.shared == 0 {
            return body.child(note("None of these albums are shared for editing."));
        }
        body.child(note(format!(
            "{} shared for editing. Editors lose access to {}.",
            scope.shared,
            if scope.option.is_some() {
                "this option"
            } else {
                "this field"
            }
        )))
    }
    fn value_actions(cx: &Context<'_, Self>) -> Div {
        line()
            .child(
                button("Clear value")
                    .px(px(6.))
                    .child("Clear value")
                    .on_click(cx.listener(|v, _, w, cx| {
                        if let Some(entry) = v.active_field(0) {
                            entry.clear(w, cx);
                        }
                        cx.notify();
                    }))
                    .test_support(),
            )
            .child(
                button("Remove from album")
                    .px(px(6.))
                    .child("Remove from album")
                    .on_click(cx.listener(|v, _, w, cx| {
                        if let Some(entry) = v.active_field(0) {
                            entry.apply(false);
                        }
                        v.save_field(false, w, cx);
                    }))
                    .test_support(),
            )
    }
    pub(super) fn field_body(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let Some(f) = &self.fields.form else {
            return body;
        };
        let destructive = matches!(f.mode, Mode::Destroy(_));
        let enabled = !matches!(f.mode, Mode::Create | Mode::Definition | Mode::Option(_))
            || !f.name.read(cx).value().trim().is_empty();
        let mut save = "Save";
        match &f.mode {
            Mode::Create | Mode::Definition => {
                body = body
                    .child(note("Field name"))
                    .child(
                        style::input(&f.name)
                            .id("field-name")
                            .accessibility_label("Field name"),
                    )
                    .child(self.type_picker(f, cx));
            }
            Mode::Option(_) => {
                body = body.child(note(f.field.name.clone())).child(
                    style::input(&f.name)
                        .id("option-name")
                        .accessibility_label("Option label"),
                );
            }
            Mode::Destroy(_) => {
                save = f.title();
                if let Some(scope) = &f.scope {
                    body = body.child(Self::impact(scope));
                } else if let Some(error) = &f.error {
                    return body.child(note(error.clone())).child(
                        button("Check again")
                            .child("Try again")
                            .on_click(cx.listener(|v, _, w, cx| v.read_scope(w, cx))),
                    );
                } else {
                    return body.child(note("Checking affected albums…"));
                }
            }
            Mode::Album(_) => {
                let Some(entry) = &f.entry else { return body };
                body = body
                    .child(heading(f.field.name.clone()))
                    .child(note(kind(&f.kind)))
                    .child(entry.controls(0, cx));
                if entry.existing() {
                    body = body.child(Self::value_actions(cx));
                } else {
                    save = "Apply field";
                    body = body.child(note("Leave the value blank to apply an empty field."));
                }
            }
        }
        if let Some(error) = &f.error {
            body = body.child(note(error.clone()));
        }
        body.child(
            line()
                .justify_end()
                .child(
                    button("Cancel field")
                        .h(px(32.))
                        .track_focus(&f.cancel)
                        .when(destructive, |d| d.bg(rgb(style::BG_SELECTED)))
                        .px(px(12.))
                        .child("Cancel")
                        .on_click(cx.listener(|v, _, w, cx| v.close(w, cx))),
                )
                .child(
                    (if destructive {
                        button("Save field")
                            .aria_label(save)
                            .px(px(14.))
                            .h(px(32.))
                            .child(save)
                    } else {
                        super::toolbar::primary("Save field", save, enabled)
                    })
                    .when(enabled, |d| {
                        d.on_click(cx.listener(|v, _, w, cx| v.save_field(true, w, cx)))
                    })
                    .test_support(),
                ),
        )
    }
}
#[cfg(test)]
pub(super) async fn live(
    session: &tonaris_sync::Session,
    reader: &tonaris_sync::Session,
    api: &tonaris_sync::Client,
    album: &str,
) -> anyhow::Result<()> {
    use super::tests::commit;
    use anyhow::{Context as _, Error};
    let fresh = || id().map_err(Error::msg);
    let add = |name, args| command(name, args).map_err(Error::msg);
    let field = fresh()?;
    let vinyl = fresh()?;
    let disc = fresh()?;
    let create = add(
        "field.create",
        json!({"id":field,"name":"Media","type":"multiple_choice","options":[{"id":vinyl,"label":"Record"}]}),
    )?;
    commit(session, reader, vec![create]).await?;
    let deletion = format!("/v1/fields/{field}/deletion");
    let before = backend::read::<Scope>(api, &deletion).await?;
    assert!(!before.counts.used());
    let scope = before.removal(&field, None).map_err(Error::msg)?;
    let link = json!({"fieldId":field,"albumId":album});
    commit(
        reader,
        session,
        vec![
            add(
                "field.addOption",
                json!({"fieldId":field,"id":disc,"label":"CD"}),
            )?,
            edit(
                "field.renameOption",
                json!({"fieldId":field,"optionId":vinyl,"label":"Vinyl"}),
                json!({"label":"Record"}),
            )
            .context("rename option")?,
            add("fieldValue.apply", link)?,
        ],
    )
    .await?;
    let usage = backend::read::<Usage>(api, "/v1/fields/usage").await?;
    assert!(
        usage
            .fields
            .iter()
            .any(|r| r.field == field && r.counts.albums == 1)
    );
    let attempt = stale(session, scope).await?;
    assert!(
        reader
            .snapshot()
            .record::<Field>("field", &field)?
            .is_some()
    );
    let set = edit(
        "fieldValue.set",
        json!({"fieldId":field,"albumId":album,"value":[vinyl,disc]}),
        json!({"value":null}),
    )
    .context("choices")?;
    commit(session, reader, vec![set]).await?;
    let removal =
        backend::read::<Scope>(api, &format!("/v1/fields/{field}/options/{vinyl}/removal")).await?;
    assert_eq!(removal.counts.albums, 1);
    let remove = removal.removal(&field, Some(&vinyl)).map_err(Error::msg)?;
    commit(session, reader, vec![remove]).await?;
    let key = format!("{album}:{field}");
    assert_eq!(
        reader
            .snapshot()
            .record::<Value>("fieldValue", &key)?
            .context("value")?["value"],
        json!([disc])
    );
    let after = backend::read::<Scope>(api, &deletion).await?;
    assert_ne!(before.hash, after.hash);
    let confirmed = after.removal(&field, None).map_err(Error::msg)?;
    session
        .local(move |s| {
            anyhow::ensure!(s.replace_attempt(&attempt, Some(&[confirmed]))?);
            Ok(())
        })
        .await?;
    let mut synced = reader.subscribe();
    tokio::time::timeout(
        std::time::Duration::from_secs(8),
        synced.wait_for(|copy| matches!(copy.record::<Field>("field", &field), Ok(None))),
    )
    .await??;
    assert!(
        reader
            .snapshot()
            .record::<Value>("fieldValue", &key)?
            .is_none()
    );
    Ok(())
}

#[cfg(test)]
async fn stale(session: &tonaris_sync::Session, scope: Mutation) -> anyhow::Result<String> {
    let attempt = scope.mutation_id.clone();
    session.local(move |s| s.enqueue(&[scope])).await?;
    let mut watch = session.subscribe();
    tokio::time::timeout(
        std::time::Duration::from_secs(8),
        watch.wait_for(|copy| {
            copy.saves().is_ok_and(|s| {
                s.iter()
                    .filter_map(refusal)
                    .any(|e| e.id == attempt && e.detail.contains("changed"))
            })
        }),
    )
    .await??;
    Ok(attempt)
}

#[cfg(test)]
mod tests;
