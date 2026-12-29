//! The inspector, keyboard, tree and drag targets all use the same commands.
mod picker;
use super::{
    Dialog, Workspace,
    capture::{command, id},
    content::note,
    editor::input,
    motion,
    page::edit,
    toolbar::button,
    trash,
};
use crate::{
    backend,
    navigation::Catalog,
    startup::Action,
    style::{self, icon},
};
use gpui_cn::{InputState, TextareaState};
use gpui_kit::{
    App, Context, Div, Entity, KeyDownEvent, ScrollHandle, Task, TestSupportExt as _, Window, div,
    prelude::*, px, rgb,
};
use serde_json::{Value, json};
use std::collections::HashSet;
use tonaris_sync::core::{
    normalize::{matches, space},
    tables::{MAX_CONTAINER_DEPTH, MAX_CONTAINERS},
    tree::{MoveError, Tree},
    wire::{Container, ContainerColor, ContainerKind, Mutation, TrashUnitKind},
};

#[derive(Default)]
pub(super) struct Organizer {
    pub form: Option<Form>,
    pub selected: HashSet<String>,
    pub operations: Vec<trash::Operation>,
    pub undo: Option<(String, String, Option<String>)>,
    expiry: Option<Task<()>>,
    notice: Option<String>,
    pub undo_entries: Option<(String, Vec<Mutation>)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Folder,
    List,
    Edit,
    Move,
    Remove,
    Album,
    Restore,
    Purge,
    Skipped,
}

#[derive(Default, PartialEq, Eq)]
pub(super) enum Quick {
    #[default]
    Details,
    Rename,
    Icon,
    DraftIcon,
}
impl Quick {
    const fn icons(&self) -> bool {
        matches!(self, Self::Icon | Self::DraftIcon)
    }
}
pub(super) struct Form {
    pub mode: Mode,
    pub key: String,
    pub share_root: Option<String>,
    pub base: Value,
    pub name: Entity<InputState>,
    description: Entity<TextareaState>,
    query: Entity<InputState>,
    pub destination: Option<String>,
    pub ids: Vec<String>,
    color: Option<ContainerColor>,
    symbol: Option<String>,
    chooser: picker::Chooser,
    pub quick: Quick,
    pub picking: bool,
    pub error: Option<String>,
    pub effect: Vec<String>,
    reading: Option<Task<()>>,
    pub confirm: bool,
    pub safe: gpui_kit::FocusHandle,
    limit: usize,
    pub waiting: Option<String>,
}
pub(super) const fn reason(error: &MoveError) -> &'static str {
    match error {
        MoveError::Missing | MoveError::NotFolder => "Choose an active folder or Collection.",
        MoveError::Cycle => "A folder can’t move inside itself or one of its folders.",
        MoveError::TooDeep => "Choose a location within 32 levels.",
        MoveError::Duplicate => "This name is taken here. Choose another name or location.",
        MoveError::Blank => "Enter a name.",
        MoveError::TooLong => "Use up to 200 characters.",
    }
}
pub(super) fn rename_check(c: &Catalog, key: &str, name: &str) -> Result<(), &'static str> {
    let row = c
        .owned
        .iter()
        .find(|r| r.id == key)
        .ok_or("This item is no longer available.")?;
    Tree::new(&c.owned)
        .check_name(row.parent_id.as_deref(), name, Some(key))
        .map_err(|e| reason(&e))
}
fn location(s: &str) -> Option<&str> {
    (s != "root").then_some(s)
}
fn valid_parent(c: &Catalog, s: &str) -> bool {
    s == "root"
        || c.items
            .get(s)
            .is_some_and(|i| i.folder() && i.kind.is_some() && !s.starts_with("shared/"))
}
pub(super) fn check_site(c: &Catalog, destination: &str, height: usize) -> Result<(), String> {
    if !valid_parent(c, destination) {
        return Err("Choose an active folder or Collection.".into());
    }
    if c.path(destination).len().saturating_sub(1) + height > MAX_CONTAINER_DEPTH {
        return Err(reason(&MoveError::TooDeep).into());
    }
    Ok(())
}
fn model(row: &Container) -> Value {
    json!(row)
}
impl Form {
    pub fn new(
        mode: Mode,
        key: String,
        base: Value,
        w: &mut Window,
        cx: &mut Context<'_, Workspace>,
    ) -> Self {
        let query = input(String::new(), w, cx);
        cx.subscribe(&query, |view, field, event: &gpui_cn::InputEvent, cx| {
            if matches!(event, gpui_cn::InputEvent::Change) {
                view.refresh_icons(&field, cx);
            }
        })
        .detach();
        let name = input(base["name"].as_str().unwrap_or_default().into(), w, cx);
        let description = cx.new(|cx| TextareaState::new(w, cx).rows(3));
        description.update(cx, |v, cx| {
            v.set_value(
                base["description"].as_str().unwrap_or_default().to_owned(),
                w,
                cx,
            );
        });
        Self {
            name,
            description,
            mode,
            key,
            share_root: None,
            query,
            symbol: base["icon"].as_str().map(str::to_owned),
            color: serde_json::from_value(base["color"].clone()).ok(),
            destination: Some(base["parentId"].as_str().unwrap_or("root").to_owned()),
            base,
            ids: vec![],
            quick: Quick::default(),
            chooser: picker::Chooser::default(),
            picking: false,
            error: None,
            effect: vec![],
            reading: None,
            confirm: false,
            safe: cx.focus_handle(),
            limit: 80,
            waiting: None,
        }
    }
    pub fn take_input(&self, cx: &App, lines: &mut Vec<String>) {
        if matches!(self.mode, Mode::Edit | Mode::Folder | Mode::List) {
            for (key, value) in [
                ("name", self.title(cx)),
                ("description", self.description.read(cx).value().to_string()),
            ] {
                if !value.is_empty() && self.base[key] != value {
                    lines.push(value);
                }
            }
        }
    }
    pub fn title(&self, cx: &App) -> String {
        self.name.read(cx).value().trim_matches(space).to_owned()
    }
    pub const fn busy(&self) -> bool {
        self.reading.is_some() || self.picking
    }
    pub fn parent(&self) -> Option<&str> {
        self.destination.as_deref().and_then(location)
    }
    fn edits(&self, c: &Catalog, cx: &App) -> Result<Vec<Mutation>, String> {
        let name = self.title(cx);
        let mut edits = vec![];
        let creating = self.mode != Mode::Edit;
        let parent = self.destination.as_deref().ok_or("Choose a destination.")?;
        if creating {
            let count = c.owned.len()
                + c.trash
                    .iter()
                    .filter(|t| t.kind != TrashUnitKind::Album)
                    .map(|t| t.members.len() + 1)
                    .sum::<usize>();
            if count >= MAX_CONTAINERS {
                return Err("You have 10,000 folders and lists, including Trash.".into());
            }
            check_site(c, parent, 1)?;
            Tree::new(&c.owned)
                .check_name(self.parent(), &name, None)
                .map_err(|e| reason(&e))?;
            edits.push(command("container.create",json!({"id":self.key,"name":name,"kind":self.base["kind"],"parentId":self.parent()}))?);
        } else {
            rename_check(c, &self.key, &name)?;
        }
        let description = self.description.read(cx).value();
        let description = tonaris_sync::core::description::entered(&description)?;
        for (verb, field, next) in [
            ("container.rename", "name", json!(name)),
            ("container.describe", "description", json!(description)),
            ("container.setColor", "color", json!(self.color)),
            ("container.setIcon", "icon", json!(self.symbol)),
        ] {
            if (creating && field == "name")
                || (self.quick == Quick::Rename && field != "name")
                || self.base[field] == next
            {
                continue;
            }
            edits.push(
                edit(
                    verb,
                    json!({"id":self.key,(field):next}),
                    json!({(field):self.base[field]}),
                )
                .ok_or("Check the entered values.")?,
            );
        }
        Ok(edits)
    }
    fn move_item(&self, c: &Catalog) -> Result<Vec<Mutation>, String> {
        let dest = self.destination.as_deref().ok_or("Choose a location.")?;
        if self.base["parentId"] == json!(location(dest)) {
            return Err("Choose a different folder.".into());
        }
        Tree::new(&c.owned)
            .check_move(&self.key, location(dest))
            .map_err(|e| reason(&e))?;
        let item = edit(
            "container.move",
            json!({"id":self.key,"parentId":location(dest)}),
            json!({"parentId":self.base["parentId"]}),
        )
        .ok_or("Can’t prepare this move.")?;
        Ok(vec![item])
    }
}
impl Workspace {
    pub(super) fn manage_title(&self) -> &'static str {
        match self.organize.form.as_ref().map(|f| f.mode) {
            Some(Mode::List) => "New list",
            Some(Mode::Folder) => "New folder",
            Some(Mode::Edit) => "Edit details",
            Some(Mode::Move) => "Move to",
            Some(Mode::Restore) => "Restore from Trash",
            Some(Mode::Skipped) => "Skipped memberships",
            Some(Mode::Purge) => "Delete permanently?",
            Some(Mode::Album) => "Delete album from collection?",
            Some(Mode::Remove) => "Move folder to Trash?",
            None => "Collection",
        }
    }
    pub(super) fn show_manage(&mut self, form: Form, w: &mut Window, cx: &mut Context<'_, Self>) {
        let safe = matches!(form.mode, Mode::Album | Mode::Purge | Mode::Remove)
            || form.base["active"].is_object();
        let fallback = if safe {
            form.safe.clone()
        } else {
            self.dialog_focus.clone()
        };
        let focus = if form.picking {
            Some(form.query.clone())
        } else if matches!(form.mode, Mode::List | Mode::Folder | Mode::Edit) {
            Some(form.name.clone())
        } else {
            None
        };
        self.organize.form = Some(form);
        if self.dialog != Some(Dialog::Manage) {
            self.open(Dialog::Manage, w, cx);
        }
        self.dialog_scroll = ScrollHandle::new();
        if let Some(input) = focus {
            input.update(cx, |i, cx| i.focus(w, cx));
        } else {
            fallback.focus(w, cx);
        }
        self.preview_effect(cx);
        cx.notify();
    }
    pub(super) fn share_editable(&self, share: Option<&str>) -> bool {
        share.is_none_or(|root| self.shared_root() == Some(root) && self.field_access())
    }
    pub(super) fn form_catalog(&self, f: &Form) -> &Catalog {
        self.catalog.for_share(f.share_root.as_deref())
    }
    pub(super) fn new_container(
        &mut self,
        folder: bool,
        parent: &str,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let share = crate::active_share::root(parent).map(str::to_owned);
        let parent = super::page::raw(parent);
        if !self.share_editable(share.as_deref())
            || (share.is_some() && parent == "root")
            || !valid_parent(self.catalog.for_share(share.as_deref()), parent)
            || !self.finish_editor(w, cx)
        {
            return;
        }
        let (mode, kind) = if folder {
            (Mode::Folder, "folder")
        } else {
            (Mode::List, "list")
        };
        if let Ok(key) = id() {
            let mut form = Form::new(
                mode,
                key,
                json!({"kind":kind,"parentId":location(parent)}),
                w,
                cx,
            );
            form.share_root = share;
            self.show_manage(form, w, cx);
        }
    }
    pub(super) fn manage(
        &mut self,
        key: &str,
        mode: Mode,
        destination: Option<&str>,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.finish_editor(w, cx) {
            return;
        }
        let share = crate::active_share::root(key).map(str::to_owned);
        let key = super::page::raw(key);
        if !self.share_editable(share.as_deref())
            || share.as_deref() == Some(key) && mode != Mode::Edit
        {
            return;
        }
        let Some(row) = self
            .catalog
            .for_share(share.as_deref())
            .owned
            .iter()
            .find(|r| r.id == key)
        else {
            return;
        };
        if mode == Mode::Remove && row.kind == ContainerKind::List {
            self.delete_list(key, share.as_deref(), w, cx);
            return;
        }
        let mut form = Form::new(mode, key.into(), model(row), w, cx);
        form.share_root = share;
        if mode == Mode::Move {
            form.destination = destination.map(str::to_owned);
            form.picking = true;
            if let Some(dest) = destination {
                match Tree::new(&self.form_catalog(&form).owned).check_move(key, location(dest)) {
                    Ok(()) if row.parent_id.as_deref() != location(dest) => form.picking = false,
                    Ok(()) => return,
                    Err(e) => form.error = Some(reason(&e).into()),
                }
            }
        }
        self.show_manage(form, w, cx);
    }
    pub(super) fn organize_key(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let mods = e.keystroke.modifiers;
        let key = e.keystroke.key.as_str();
        let sidebar = self.sidebar.is_focused(w);
        let route = self.nav.current.id.clone();
        let target = if sidebar {
            self.rows.get(self.cursor).map(|row| &row.id)
        } else {
            self.cursor_id
                .as_ref()
                .filter(|id| self.catalog.items.contains_key(*id))
        }
        .unwrap_or(&route)
        .clone();
        let target_share = crate::active_share::root(&target);
        if !self.share_editable(target_share)
            || (target_share.is_none() && !sidebar && self.shared_root().is_some())
            || mods.alt
        {
            return false;
        }
        if mods.control || mods.platform {
            if key == "backspace" && !sidebar && self.can_add() {
                self.ask_album(true, w, cx);
                return true;
            }
            return false;
        }
        if !sidebar && route == "trash" {
            return self.trash_key(key, w, cx);
        }
        if key == "n" {
            let parent = if sidebar { &target } else { &route };
            let catalog = self.catalog.scope(parent);
            let parent = if valid_parent(catalog, super::page::raw(parent)) {
                parent.clone()
            } else if let Some(p) = self
                .catalog
                .items
                .get(parent)
                .and_then(|i| i.parent.clone())
            {
                p
            } else {
                return false;
            };
            self.new_container(mods.shift, &parent, w, cx);
            return true;
        }
        if !sidebar
            && self.can_add()
            && key == "backspace"
            && route != "unsorted"
            && self.device.editing
        {
            self.remove_memberships(cx);
            return true;
        }
        if !self
            .catalog
            .for_share(target_share)
            .owned
            .iter()
            .any(|r| r.id == super::page::raw(&target))
        {
            return false;
        }
        if !sidebar
            && self.catalog.items[&route].albums()
            && (self.nav.current.selection.is_some() || self.cursor_id.is_some())
        {
            return false;
        }
        match key {
            "m" => self.manage(&target, Mode::Move, None, w, cx),
            "f2" if sidebar => self.rename_row(&target, w, cx),
            "f2" => self.manage(&target, Mode::Edit, None, w, cx),
            "s" if mods.shift && self.can_share_row(&target) => self.share_target(&target, w, cx),
            "f10" if sidebar && mods.shift => self.show_actions(
                &target,
                self.tree_anchor.get(),
                super::tree_menu::Invocation::Keyboard,
                w,
                cx,
            ),
            "contextmenu" | "menu" if sidebar => self.show_actions(
                &target,
                self.tree_anchor.get(),
                super::tree_menu::Invocation::Keyboard,
                w,
                cx,
            ),
            "backspace" | "delete" if sidebar || target != route => {
                self.manage(&target, Mode::Remove, None, w, cx);
            }
            _ => return false,
        }
        true
    }
    pub(super) fn submit_manage(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(f) = &self.organize.form else {
            return;
        };
        if f.picking || f.quick.icons() || f.reading.is_some() {
            return;
        }
        let catalog = self.form_catalog(f);
        let result = match f.mode {
            Mode::Folder | Mode::List | Mode::Edit => f.edits(catalog, cx),
            Mode::Move => f.move_item(catalog),
            Mode::Restore if f.base["active"].is_null() => {
                self.submit_trash(w, cx);
                return;
            }
            _ => return,
        };
        match result {
            Ok(items) => {
                if !items.is_empty() {
                    let share = f.share_root.clone();
                    if let Some(parent) = f.parent() {
                        self.nav
                            .expanded
                            .insert(Self::route_for(share.as_deref(), parent));
                    }
                    if f.mode == Mode::Move {
                        let name = f.title(cx);
                        let place = f
                            .parent()
                            .and_then(|id| self.form_catalog(f).items.get(id))
                            .map_or("Collection", |item| item.name.as_str());
                        self.message = Some(format!("Moved {name} to {place}"));
                    }
                    self.action_for(share.as_deref(), Action::Edit(items));
                }
                self.close(w, cx);
            }
            Err(error) => self.organize_error(error, cx),
        }
    }
    pub(super) fn organize_error(&mut self, text: String, cx: &mut Context<'_, Self>) {
        if let Some(form) = &mut self.organize.form {
            form.error = Some(text);
        }
        cx.notify();
    }
}

pub(super) fn effects(value: &Value, restore: bool) -> Vec<String> {
    if let Some(changes) = value["withheld"].as_bool() {
        return vec![
            if changes {
                "Who can see it changes"
            } else {
                "Sharing unchanged"
            }
            .into(),
        ];
    }
    let mut lines = vec![];
    for (key, label) in [
        ("added", "Newly visible to"),
        ("removed", "No longer visible through this folder"),
        (
            "direct",
            if restore {
                "Direct sharing resumes with"
            } else {
                "Still shared directly with"
            },
        ),
    ] {
        let Some(list) = value[key].as_array() else {
            continue;
        };
        if list.is_empty() {
            continue;
        }
        let people = list
            .iter()
            .map(|p| {
                let via = p["via"]["name"].as_str().unwrap_or("this folder");
                let mut s = p["name"]
                    .as_str()
                    .map_or_else(|| format!("anyone with the link to ‘{via}’"), str::to_owned);
                if p["pending"] == true {
                    s.push_str(" (invited)");
                }
                if key == "removed" {
                    s.push_str(" via ‘");
                    s.push_str(via);
                    s.push('’');
                }
                s
            })
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("{label} {people}."));
    }
    if lines.is_empty() {
        lines.push("Sharing unchanged".into());
    }
    lines
}

impl Workspace {
    fn preview_effect(&mut self, cx: &Context<'_, Self>) {
        let Some(f) = &mut self.organize.form else {
            return;
        };
        if f.picking || !matches!(f.mode, Mode::Move | Mode::Restore) {
            return;
        }
        let restore = f.mode == Mode::Restore;
        if self.library.demo.is_some() {
            f.effect = vec!["Sharing unchanged".into()];
            return;
        }
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        query.append_pair(if restore { "recover" } else { "move" }, &f.key);
        if f.base["kind"] != "album"
            && let Some(target) = &f.destination
        {
            query.append_pair("to", target);
        }
        let path = format!("/v1/sharing/impact?{}", query.finish());
        let failed = "Couldn’t check sharing. This may change who can see it.".to_owned();
        let Some(remote) = self
            .library
            .artwork
            .clone()
            .filter(|_| !self.library.offline)
        else {
            f.effect = vec![failed];
            return;
        };
        let request = remote
            .runtime
            .spawn(async move { backend::read::<Value>(&remote.api, &path).await });
        f.effect = vec!["Checking sharing…".into()];
        f.reading = Some(cx.spawn(async move |view, cx| {
            let data = request.await;
            let _ = view.update(cx, |v, cx| {
                if let Some(form) = &mut v.organize.form {
                    form.effect = match data {
                        Ok(Ok(value)) => effects(&value, restore),
                        _ => vec![failed],
                    };
                    form.reading = None;
                    cx.notify();
                }
            });
        }));
    }
    pub(super) fn previous_choice(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let Some(f) = &mut self.organize.form else {
            return false;
        };
        if !(f.quick == Quick::DraftIcon || (f.picking && f.destination.is_some())) {
            return false;
        }
        f.quick = Quick::Details;
        f.picking = false;
        self.dialog_scroll = ScrollHandle::new();
        self.dialog_focus.focus(w, cx);
        self.preview_effect(cx);
        cx.notify();
        true
    }
    pub(super) fn switch_picker(
        &mut self,
        icons: bool,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let chooser = self
            .organize
            .form
            .as_ref()
            .filter(|_| icons)
            .map(|f| picker::Chooser::new(f, self.form_catalog(f), cx));
        if let Some(f) = &mut self.organize.form {
            f.picking = !icons;
            if icons && f.quick != Quick::Icon {
                f.quick = Quick::DraftIcon;
            }
            f.chooser = chooser.unwrap_or_default();
            f.reading = None;
            f.error = None;
            f.query.update(cx, |v, cx| {
                v.set_placeholder(
                    if icons {
                        "Try a genre, a mood or a thing"
                    } else {
                        "Find a folder"
                    },
                    w,
                    cx,
                );
                v.set_value("", w, cx);
                v.focus(w, cx);
            });
            self.dialog_scroll = ScrollHandle::new();
            cx.notify();
        }
    }
    pub(super) fn destination_choice(&self, f: &Form, cx: &Context<'_, Self>) -> Div {
        let name = f
            .destination
            .as_ref()
            .and_then(|id| self.form_catalog(f).items.get(id))
            .map_or("Choose a folder", |i| i.name.as_str());
        div().child(
            super::toolbar::destination("Choose location", "Location", name)
                .on_click(cx.listener(|v, _, w, cx| v.switch_picker(false, w, cx)))
                .test_support(),
        )
    }
    fn folder_options<'a>(&'a self, f: &'a Form, query: &str, limit: usize) -> Vec<&'a str> {
        let catalog = self.form_catalog(f);
        let mut options = Vec::new();
        let mut stack = vec![f.share_root.as_deref().unwrap_or("root")];
        while let Some(key) = stack.pop() {
            let Some(item) = catalog.items.get(key) else {
                continue;
            };
            if key != "root" && !item.folder() {
                continue;
            }
            if query.is_empty()
                || matches(
                    &catalog
                        .path(key)
                        .iter()
                        .map(|p| p.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" / "),
                    query,
                )
            {
                options.push(key);
                if options.len() > limit {
                    break;
                }
            }
            stack.extend(item.children.iter().rev().map(String::as_str));
        }
        options
    }
    fn destinations(&self, mut body: Div, f: &Form, cx: &Context<'_, Self>) -> Div {
        let query = f.query.read(cx).value();
        let catalog = self.form_catalog(f);
        body = body.child(
            style::input(&f.query)
                .id("folder-query")
                .accessibility_label("Find a folder"),
        );
        body = body.child(note("Find a folder"));
        let tree = Tree::new(&catalog.owned);
        let options = self.folder_options(f, &query, f.limit);
        let more = options.len() > f.limit;
        if options.is_empty() {
            body = body.child(note("No matching folders."));
        }
        for key in options.into_iter().take(f.limit) {
            let path = catalog
                .path(key)
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join("  /  ");
            let item = &catalog.items[key];
            let to = key.to_owned();
            let disabled = if f.mode == Mode::Move {
                if f.base["parentId"] == json!(location(key)) {
                    Some("Current folder".to_owned())
                } else {
                    tree.check_move(&f.key, location(key))
                        .err()
                        .map(|e| reason(&e).into())
                }
            } else {
                check_site(catalog, key, trash::height(&f.base)).err()
            };
            let mut line = div()
                .id(format!("place-{key}"))
                .flex()
                .items_center()
                .p(px(5.))
                .rounded_md()
                .gap(px(8.))
                .child(icon(&item.icon, item.color))
                .child(div().truncate().flex_1().child(path));
            if let Some(problem) = disabled {
                line = line.child(note(problem).text_size(px(11.)));
            } else {
                line = line
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .focus_visible(|s| s.border_2().border_color(rgb(style::FOCUS)))
                    .hover(|h| h.bg(rgb(style::BG_HOVER)))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if let Some(f) = &mut v.organize.form {
                            f.destination = Some(to.clone());
                            f.picking = false;
                            f.error = None;
                        }
                        v.dialog_scroll = ScrollHandle::new();
                        v.dialog_focus.focus(w, cx);
                        v.preview_effect(cx);
                        cx.notify();
                    }));
            }
            body = body.child(line.test_support());
        }
        if more {
            body = body.child(
                button("More folders")
                    .h(px(32.))
                    .child("Show more folders")
                    .on_click(cx.listener(|v, _, _, cx| {
                        if let Some(form) = &mut v.organize.form {
                            form.limit += 80;
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        body
    }

    fn ink(&self, f: &Form) -> u32 {
        if f.color.is_none()
            && let Some(item) = f.parent().and_then(|p| self.form_catalog(f).items.get(p))
        {
            return item.color;
        }
        style::folder(f.color.as_ref())
    }

    fn palette(&self, f: &Form, cx: &Context<'_, Self>) -> Div {
        let mut palette = div().flex().gap(px(6.)).items_center();
        for hue in ContainerColor::ALL {
            let active = f.color.as_ref() == Some(hue);
            palette = palette.child(
                button(hue.as_str())
                    .aria_selected(active)
                    .size(px(30.))
                    .rounded_md()
                    .when(active, |d| d.bg(rgb(style::BG_SELECTED)))
                    .child(
                        div()
                            .size(px(16.))
                            .rounded_full()
                            .bg(rgb(style::folder(Some(hue))))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(active, |d| {
                                d.child(icon("Check", style::BG_APP).size(px(13.)))
                            }),
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(form) = &mut v.organize.form {
                            form.color = Some(hue.clone());
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        let inherited = f
            .parent()
            .and_then(|p| self.form_catalog(f).items.get(p))
            .map_or(style::FG_SECONDARY, |i| i.color);
        palette.child(
            button("Clear color")
                .gap(px(6.))
                .px(px(8.))
                .when(f.color.is_none(), |d| d.bg(rgb(style::BG_SELECTED)))
                .child(icon("folder", inherited))
                .child("Clear")
                .on_click(cx.listener(|v, _, _, cx| {
                    if let Some(form) = &mut v.organize.form {
                        form.color = None;
                    }
                    cx.notify();
                }))
                .test_support(),
        )
    }

    fn details_form(&self, body: Div, f: &Form, cx: &Context<'_, Self>) -> Div {
        let symbol = f.symbol.as_deref().unwrap_or_else(|| {
            if f.base["kind"] == "folder" {
                "folder"
            } else {
                "list"
            }
        });
        let mut body = body.child(note("Name")).child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    button("Choose icon")
                        .bg(rgb(style::BG_SELECTED))
                        .size(px(32.))
                        .tooltip(|_, cx| gpui_cn::Tooltip::build("Choose icon", cx))
                        .child(icon(symbol, self.ink(f)).size(px(18.)))
                        .on_click(cx.listener(|v, _, w, cx| v.switch_picker(true, w, cx)))
                        .test_support(),
                )
                .child(
                    div().flex_1().min_w_0().child(
                        style::input(&f.name)
                            .id("item-name")
                            .accessibility_label("Name"),
                    ),
                ),
        );
        if f.mode != Mode::Edit {
            body = body.child(self.destination_choice(f, cx));
        }
        body.child(note("Color"))
            .child(self.palette(f, cx))
            .child(note("Description · Markdown"))
            .child(
                style::textarea(&f.description)
                    .id("item-description")
                    .accessibility_label("Description")
                    .h(px(90.)),
            )
    }
    pub(super) fn manage_body(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let Some(f) = &self.organize.form else {
            return body;
        };
        if let Some(error) = &f.error {
            body = body.child(note(error.clone()));
        }
        if f.picking {
            return self.destinations(body, f, cx);
        }
        let mut footer = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .justify_end()
            .pt(px(6.));
        let enabled = f.mode == Mode::Move || !f.title(cx).is_empty();
        let label = match f.mode {
            Mode::Folder | Mode::List | Mode::Edit => {
                body = self.details_form(body, f, cx);
                if f.mode == Mode::Edit {
                    for (name, mode) in [("Move to", Mode::Move), ("Move to Trash", Mode::Remove)] {
                        if f.share_root.as_deref() == Some(&f.key) {
                            continue;
                        }
                        let key = Self::route_for(f.share_root.as_deref(), &f.key);
                        footer = footer.child(
                            button(name)
                                .h(px(32.))
                                .px(px(8.))
                                .child(name)
                                .on_click(cx.listener(move |v, _, w, cx| {
                                    v.manage(&key, mode, None, w, cx);
                                }))
                                .test_support(),
                        );
                    }
                    footer = footer.child(div().flex_1());
                    "Save"
                } else {
                    "Create"
                }
            }
            Mode::Move => {
                body = body
                    .child(f.base["name"].as_str().unwrap_or_default().to_owned())
                    .child(self.destination_choice(f, cx));
                "Move"
            }
            _ => return self.trash_prompt(body, f, cx),
        };
        for text in &f.effect {
            body = body.child(note(text.clone()));
        }
        body.child(
            footer
                .child(
                    button("Cancel")
                        .h(px(32.))
                        .px(px(10.))
                        .child("Cancel")
                        .on_click(cx.listener(|v, _, w, cx| v.close(w, cx))),
                )
                .child(
                    super::toolbar::primary("Apply details", label, enabled)
                        .when(enabled, |d| {
                            d.on_click(cx.listener(|v, _, w, cx| v.submit_manage(w, cx)))
                        })
                        .test_support(),
                ),
        )
    }
}

impl Workspace {
    pub(super) fn tree_drop(
        &mut self,
        source: &str,
        dest: &str,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.dialog.is_some() {
            return;
        }
        if !self.field_access() || crate::active_share::root(dest) != self.shared_root() {
            return;
        }
        let dest = super::page::raw(dest);
        if valid_parent(self.scope(), dest) {
            self.manage(source, Mode::Move, Some(dest), w, cx);
            return;
        }
        let from = &self.nav.current.id;
        if !self.can_add()
            || dest == super::page::raw(from)
            || !self
                .scope()
                .items
                .get(dest)
                .is_some_and(|item| item.kind == Some(ContainerKind::List))
            || !self
                .page
                .as_ref()
                .is_some_and(|p| p.route == *from && p.albums.contains_key(source))
        {
            return;
        }
        let mut edits = vec![];
        let Ok(existing) = self.content_copy().memberships(source) else {
            return;
        };
        if !existing.iter().any(|m| m["listId"] == dest) {
            let Ok(add) = command("membership.add", json!({"listId":dest,"albumId":source})) else {
                return;
            };
            edits.push(add);
        }
        if edits.is_empty() {
            self.message = Some("Already in this list".into());
            cx.notify();
            return;
        }
        if w.modifiers().alt
            && from != "unsorted"
            && let Ok(remove) = command(
                "membership.remove",
                json!({"listId":super::page::raw(from),"albumId":source}),
            )
        {
            edits.push(remove);
        }
        {
            let name = &self.scope().items[dest].name;
            let undo = edits.iter().rev().map(inverse).collect::<Option<Vec<_>>>();
            self.organize.undo_entries = undo.map(|items| {
                (
                    format!(
                        "{} {name}",
                        if w.modifiers().alt && from != "unsorted" {
                            "Moved to"
                        } else {
                            "Added to"
                        }
                    ),
                    items,
                )
            });
            self.organize.undo = None;
            self.expire_removal(cx);
            self.content_action(Action::Edit(edits));
        }
        cx.notify();
    }
}

pub(super) fn inverse(item: &Mutation) -> Option<Mutation> {
    let mut value = json!(item);
    let verb = if value["name"] == "membership.add" {
        "membership.remove"
    } else {
        value["args"]["undoRemovalId"] = json!(item.mutation_id);
        "membership.add"
    };
    command(verb, value["args"].clone()).ok()
}
impl Workspace {
    fn remove_memberships(&mut self, cx: &mut Context<'_, Self>) {
        let Some(p) = &self.page else {
            return;
        };
        let mut keys = self
            .inspector
            .checked
            .iter()
            .filter(|id| p.albums.contains_key(*id))
            .collect::<Vec<_>>();
        if keys.is_empty()
            && let Some(id) = self
                .nav
                .current
                .selection
                .as_ref()
                .or(self.cursor_id.as_ref())
                .filter(|id| p.albums.contains_key(*id))
        {
            keys.push(id);
        }
        if keys.is_empty() {
            return;
        }
        let Ok(items) = keys
            .iter()
            .map(|id| {
                command(
                    "membership.remove",
                    json!({"albumId":id,"listId":super::page::raw(&p.route)}),
                )
            })
            .collect::<Result<Vec<_>, _>>()
        else {
            return;
        };
        self.organize.undo_entries =
            items
                .iter()
                .map(inverse)
                .collect::<Option<Vec<_>>>()
                .map(|items| {
                    (
                        format!("Removed from {}", self.catalog.items[&p.route].name),
                        items,
                    )
                });
        self.organize.undo = None;
        self.expire_removal(cx);
        self.content_action(Action::Edit(items));
        self.inspector.checked.clear();
        cx.notify();
    }
    pub(super) fn expire_removal(&mut self, cx: &Context<'_, Self>) {
        let timer = cx
            .background_executor()
            .timer(std::time::Duration::from_secs(8));
        self.organize.expiry = Some(cx.spawn(async move |view, cx| {
            timer.await;
            let _ = view.update(cx, |v, cx| {
                v.organize.undo_entries = None;
                cx.notify();
            });
        }));
    }
    fn undo_message(&self) -> Option<String> {
        let message = if let Some((id, name, share)) = &self.organize.undo {
            if share.is_none() && !self.catalog.trash.iter().any(|u| u.id == *id) {
                return None;
            }
            format!("Moved {name} to Trash")
        } else {
            self.organize.undo_entries.as_ref()?.0.clone()
        };
        Some(message)
    }
    pub(super) fn undo_notice(
        &mut self,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Option<Div> {
        use gpui_kit::base::{Presence, Transition};
        let message = self.undo_message();
        let active = message.is_some();
        if !active && self.organize.notice.is_none() {
            return None;
        }
        let sample = Presence::new("notice", active)
            .transition(Transition::new(motion::NOTICE))
            .sample(w, cx);
        if !sample.should_render() {
            self.organize.notice = None;
            return None;
        }
        if active {
            self.organize.notice = message;
        }
        let message = self.organize.notice.clone()?;
        Some(
            div()
                .absolute()
                .opacity(sample.progress)
                .bottom(px(sample.progress.mul_add(10., 10.)))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .occlude()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .rounded_md()
                        .py(px(6.))
                        .px(px(12.))
                        .bg(rgb(style::BG_RAISED))
                        .shadow_md()
                        .border_1()
                        .border_color(rgb(style::BORDER_SUBTLE))
                        .child(
                            div()
                                .id("undo-message")
                                .role(gpui_kit::Role::Status)
                                .aria_label(message.clone())
                                .a11y_synthetic_children(|b| {
                                    b.parent_node().set_live(gpui_kit::accesskit::Live::Polite);
                                })
                                .max_w(px(310.))
                                .truncate()
                                .child(message),
                        )
                        .child(
                            button("Undo")
                                .tab_stop(active)
                                .px(px(6.))
                                .child("Undo")
                                .on_click(cx.listener(|v, _, w, cx| {
                                    if let Some((key, _, share)) = v.organize.undo.take() {
                                        if share.is_some() {
                                            if let Ok(restore) =
                                                command("trash.recover", json!({"unitId":key}))
                                            {
                                                v.action_for(
                                                    share.as_deref(),
                                                    Action::Edit(vec![restore]),
                                                );
                                            }
                                        } else {
                                            v.restore(&key, w, cx);
                                        }
                                    } else if let Some((_, edits)) = v.organize.undo_entries.take()
                                    {
                                        v.content_action(Action::Edit(edits));
                                    }
                                    cx.notify();
                                }))
                                .test_support(),
                        )
                        .child(
                            button("Dismiss notice")
                                .tab_stop(active)
                                .child(icon("X", style::FG_SECONDARY))
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.organize.undo = None;
                                    v.organize.undo_entries = None;
                                    cx.notify();
                                })),
                        )
                        .when(!active, |d| d.child(div().absolute().inset_0().occlude())),
                ),
        )
    }
}
