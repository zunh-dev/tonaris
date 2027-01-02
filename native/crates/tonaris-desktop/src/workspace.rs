mod activity;
mod add;
mod art;
#[cfg(test)]
mod benchmark;
mod capture;
#[cfg(test)]
mod chrome_tests;
mod content;
mod controls;
mod dialogs;
mod display;
mod editor;
mod field_form;
mod fields;
mod fold;
mod history;
mod inspector;
mod list;
mod map;
mod markdown;
pub mod motion;
mod moves;
mod organize;
mod page;
mod palette;
mod panes;
mod picker;
mod service;
pub mod settings;
pub mod sharing;
mod sidebar;
#[cfg(test)]
mod stress;
mod toolbar;
mod trash;
mod tree_menu;

use crate::{
    menu,
    navigation::{Catalog, Navigation, Row},
    startup::{Action, Library},
    style,
};
use gpui_kit::{
    Entity, FocusHandle, KeyDownEvent, MouseButton, ScrollHandle, ScrollStrategy, Task,
    UniformListScrollHandle, Window, div, point, prelude::*, px, rgb,
};
use std::sync::Arc;
use tokio::sync::mpsc;
use tonaris_sync::Device;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dialog {
    Tree,
    Activity,
    Sharing,
    Review,
    Shortcuts,
    Field,
    Search,
    Account,
    Sections,
    Path,
    Display,
    Add,
    More,
    ListActions,
    Index,
    Position,
    Manual,
    Services,
    Artwork,
    Destinations,
    Browser,
    Groups,
    Description,
    Manage,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    Sidebar,
    Panel,
}
struct Layout {
    sidebar: f32,
    drawer: bool,
    panel: f32,
    overlay: bool,
    docked: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Opener {
    Default,
    Status,
    Sort,
    More,
    Account { from_more: bool },
}
type Anchor = std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>;

fn anchored_control(anchor: &Anchor, child: impl IntoElement) -> gpui_kit::Div {
    let bounds = anchor.clone();
    div()
        .flex_shrink_0()
        .child(child)
        .on_children_prepainted(move |children, w, _| {
            if let Some(&next) = children.first()
                && bounds.replace(next) != next
            {
                w.on_next_frame(|w, _| w.refresh());
            }
        })
}
pub struct Workspace {
    actions: mpsc::UnboundedSender<Action>,
    library: Library,
    catalog: Catalog,
    nav: Navigation,
    device: Device,
    rows: Vec<Row>,
    cursor: usize,
    tree_prefix: Option<(std::time::Instant, String)>,
    tree: UniformListScrollHandle,
    scroll: ScrollHandle,
    focus: FocusHandle,
    sidebar: FocusHandle,
    dialog_focus: FocusHandle,
    shortcut_focus: FocusHandle,
    account_focus: FocusHandle,
    panel_toggle: FocusHandle,
    more_focus: FocusHandle,
    previous: Option<FocusHandle>,
    panel_opener: Option<FocusHandle>,
    dialog: Option<Dialog>,
    path_cursor: usize,
    path_bounds: Anchor,
    tree_anchor: Anchor,
    row_menu: tree_menu::Menu,
    account_anchor: Anchor,
    display_anchor: Anchor,
    status_anchor: Anchor,
    sort_anchor: Anchor,
    sections_anchor: Anchor,
    opener: Opener,
    reveal: controls::Reveal,
    dialog_scroll: ScrollHandle,
    scroll_save: Option<Task<()>>,
    drawer: bool,
    drag: Option<Edge>,
    panes: panes::Panes,
    service_widths: service::Widths,
    palette: palette::Palette,
    activity: activity::Activity,
    trash: trash::Filter,
    sharing: sharing::Sharing,
    settings: settings::Settings,
    history: history::Model,
    map: map::Map,
    load: Option<Task<()>>,
    pending_share: Option<String>,
    watching: Option<String>,
    keyboard: bool,
    organize: organize::Organizer,
    form: add::Form,
    personal_form: Option<(String, add::Form)>,
    parked: std::collections::HashMap<String, add::Form>,
    recovered: Vec<String>,
    share_notice: Option<&'static str>,
    fields: fields::Fields,
    inspector: inspector::Inspector,
    page: Option<Arc<page::Page>>,
    page_load: Option<Task<()>>,
    covers: art::Covers,
    header: Option<display::Header>,
    drafts: std::collections::HashMap<String, display::Header>,
    reorder_motion: Option<moves::Reorder>,
    move_target: Option<(String, String)>,
    collapsed: std::collections::HashSet<&'static str>,
    index: Entity<gpui_cn::InputState>,
    cursor_id: Option<String>,
    message: Option<String>,
    columns: usize,
    metrics: Vec<content::Band>,
    scrubbing: bool,
    failure: Option<&'static str>,
}

impl Workspace {
    pub fn new(
        library: Library,
        actions: mpsc::UnboundedSender<Action>,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let palette = palette::Palette::new(w, cx);
        let focus = cx.focus_handle();
        focus.focus(w, cx);
        cx.observe_window_activation(w, |v, w, _| {
            if w.is_window_active() {
                v.send(Action::ReloadInbox);
            }
        })
        .detach();
        let device = library.copy.device.clone();
        let catalog = Catalog::default();
        let nav = Navigation::restore(&device, &catalog);
        let index = cx.new(|cx| gpui_cn::InputState::new(w, cx).placeholder("Position or album"));
        cx.subscribe(&index, |_, _, _: &gpui_cn::InputEvent, cx| cx.notify())
            .detach();
        let mut view = Self {
            actions,
            library: library.clone(),
            catalog,
            nav,
            device,
            rows: vec![],
            cursor: 0,
            tree_prefix: None,
            tree: UniformListScrollHandle::new(),
            scroll: ScrollHandle::new(),
            focus,
            sidebar: cx.focus_handle().tab_stop(true),
            dialog_focus: cx.focus_handle(),
            shortcut_focus: cx.focus_handle(),
            account_focus: cx.focus_handle(),
            panel_toggle: cx.focus_handle().tab_stop(true),
            more_focus: cx.focus_handle().tab_stop(true),
            previous: None,
            panel_opener: None,
            dialog: None,
            path_cursor: 0,
            path_bounds: Anchor::default(),
            tree_anchor: Anchor::default(),
            row_menu: tree_menu::Menu::default(),
            account_anchor: Anchor::default(),
            status_anchor: Anchor::default(),
            sort_anchor: Anchor::default(),
            sections_anchor: Anchor::default(),
            display_anchor: Anchor::default(),
            opener: Opener::Default,
            reveal: controls::Reveal::default(),
            dialog_scroll: ScrollHandle::new(),
            scroll_save: None,
            drawer: false,
            drag: None,
            panes: panes::Panes::default(),
            service_widths: service::Widths::new(w),
            palette,
            activity: activity::Activity::default(),
            trash: trash::Filter::new(w, cx),
            sharing: sharing::Sharing::new(w, cx),
            settings: settings::Settings::new(w, cx, library.avatar_hue),
            history: history::Model::restore(&library.copy),
            map: map::Map::new(w, cx),
            load: None,
            pending_share: None,
            watching: None,
            keyboard: false,
            organize: organize::Organizer::default(),
            form: add::Form::new(w, cx),
            personal_form: None,
            parked: std::collections::HashMap::new(),
            recovered: vec![],
            share_notice: None,
            fields: fields::Fields::default(),
            inspector: inspector::Inspector::default(),
            page: None,
            page_load: None,
            covers: art::Covers::default(),
            header: None,
            drafts: std::collections::HashMap::new(),
            reorder_motion: None,
            move_target: None,
            collapsed: std::collections::HashSet::default(),
            index,
            cursor_id: None,
            message: None,
            columns: 1,
            metrics: vec![],
            scrubbing: false,
            failure: None,
        };
        view.receive(library, cx);
        view
    }
    fn announcements(&self) -> gpui_kit::Div {
        use controls::announcement;
        let mode = if self.device.editing {
            "Edit mode"
        } else {
            "View mode"
        };
        let message = self
            .failure
            .or(self.share_notice)
            .or(self.message.as_deref())
            .unwrap_or_default();
        div()
            .absolute()
            .size(px(1.))
            .child(announcement("workspace-mode", mode))
            .child(announcement("connection-state", self.status().0))
            .child(announcement(
                "save-progress",
                self.activity.announcement.clone(),
            ))
            .child(announcement("workspace-update", message))
    }

    pub const fn ready(&self) -> bool {
        self.page.is_some()
    }

    fn send(&self, action: Action) {
        let _ = self.actions.send(action);
    }
    fn scope(&self) -> &Catalog {
        self.catalog.scope(&self.nav.current.id)
    }
    fn shared_root(&self) -> Option<&str> {
        crate::active_share::root(&self.nav.current.id)
    }
    fn route_in_scope(&self, key: &str) -> String {
        Self::route_for(self.shared_root(), key)
    }
    fn route_for(share_root: Option<&str>, key: &str) -> String {
        share_root.map_or_else(|| key.to_owned(), |root| format!("shared/{root}/{key}"))
    }
    fn content_copy(&self) -> &Arc<tonaris_sync::CollectionSnapshot> {
        self.library
            .shared(&self.nav.current.id)
            .unwrap_or(&self.library.copy)
    }
    fn action_for(&self, share_root: Option<&str>, action: Action) {
        if let Some(root) = share_root {
            if self.shared_root() == Some(root) && self.field_access() {
                self.send(Action::ForShare(root.into(), Box::new(action)));
            }
        } else {
            self.send(action);
        }
    }
    fn content_action(&self, action: Action) {
        self.action_for(self.shared_root(), action);
    }
    fn restore_personal_form(&mut self, park: bool, cx: &gpui_kit::App) {
        if let Some((root, owned)) = self.personal_form.take() {
            let mut form = std::mem::replace(&mut self.form, owned);
            let before = self.recovered.len();
            form.park(cx, &mut self.recovered);
            if park && form.has_drafts(cx) {
                self.parked.insert(root, form);
            } else {
                form.recover(cx, &mut self.recovered);
            }
            if self.recovered.len() > before {
                self.share_notice = Some("Your unsaved text is in Activity.");
            }
        }
    }
    fn switch_form(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let root = self.shared_root().map(str::to_owned);
        if root.as_ref() != self.personal_form.as_ref().map(|(r, _)| r) {
            self.restore_personal_form(true, cx);
            if let Some(root) = root {
                let mut form = self
                    .parked
                    .remove(&root)
                    .unwrap_or_else(|| add::Form::new(w, cx));
                form.results =
                    capture::ResultRow::rows(&self.content_copy().saves().unwrap_or_default());
                self.personal_form = Some((root, std::mem::replace(&mut self.form, form)));
            }
        }
    }
    fn change_share(&mut self, library: &Library, cx: &Context<'_, Self>) -> bool {
        let old = self
            .library
            .share
            .as_ref()
            .filter(|s| s.readable())
            .map(|s| &s.copy);
        let fresh = library
            .share
            .as_ref()
            .filter(|s| s.readable())
            .map(|s| &s.copy);
        let changed = match (old, fresh) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            (None, None) => false,
            _ => true,
        };
        let access_changed =
            old.is_some() && (fresh.is_none() || old.map(|s| s.access) != fresh.map(|s| s.access));
        let missing = old.is_some()
            && self.nav.current.selection.as_ref().is_some_and(|id| {
                fresh.is_some_and(|s| {
                    !matches!(s.record::<serde_json::Value>("album", id), Ok(Some(_)))
                })
            });
        if (access_changed || missing)
            && (self.nav.current.id.starts_with("shared/") || self.nav.current.id == "activity")
        {
            if let Some(editor) = &self.inspector.editor {
                editor.take_input(cx, &mut self.recovered);
            }
            if let Some(fields) = &self.inspector.list {
                fields.recover(cx, &mut self.recovered);
            }
            self.fields.take_input(cx, &mut self.recovered);
            if let Some(f) = &self.organize.form {
                f.take_input(cx, &mut self.recovered);
            }
            self.activity = activity::Activity::default();
            self.restore_personal_form(false, cx);
            if access_changed {
                self.organize = organize::Organizer::default();
                self.share_notice = Some(if self.recovered.is_empty() {
                    "Shared access changed. Check the current permissions."
                } else {
                    "Shared access changed. Your unsaved text is in Activity."
                });
            } else {
                self.organize.form = None;
            }
            self.header = None;
            self.drafts.retain(|route, _| !route.starts_with("shared/"));
            self.nav.current.selection = None;
            self.page = None;
            self.page_load = None;
            self.dialog = None;
            self.panel_opener = None;
            self.fields.close();
            self.inspector = inspector::Inspector::default();
            self.covers = art::Covers::default();
        }
        changed
    }
    fn refused(&mut self, library: &Library) -> bool {
        let refused = library.refused.as_ref().is_some_and(|new| {
            self.library
                .refused
                .as_ref()
                .is_none_or(|old| !Arc::ptr_eq(old, new))
        });
        if refused && let Some(lines) = &library.refused {
            self.recovered.extend(lines.iter().cloned());
            self.share_notice = Some(if lines.is_empty() {
                "Shared access changed. The edit could not be saved."
            } else {
                "The edit could not be saved. Your text is in Activity."
            });
        }

        refused
    }
    fn clear_inbox(&mut self, cx: &gpui_kit::App) {
        self.watching = None;
        self.catalog
            .items
            .retain(|id, _| !id.starts_with("shared/"));
        if let Some(shared) = self.catalog.items.get_mut("shared") {
            shared.children.clear();
        }
        if self.nav.current.id.starts_with("shared/") {
            self.recover_removed_list(cx);
            self.page = None;
            self.page_load = None;
            self.dialog = None;
            self.inspector.description.clear();
            self.inspector.fallback = None;
        }
        self.nav.reconcile(&self.catalog);
        self.rebuild(false);
    }
    pub fn receive(&mut self, library: Library, cx: &mut Context<'_, Self>) {
        let previous_share = self.library.share.as_ref().map(|s| s.copy.clone());
        let inbox_changed = match (&self.library.inbox, &library.inbox) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            (None, None) => false,
            _ => true,
        };
        let changed = self.change_share(&library, cx)
            || inbox_changed
            || self.library.offline != library.offline
            || !Arc::ptr_eq(&self.library.copy, &library.copy);
        let refused = self.refused(&library);
        if !self.catalog.items.is_empty() && !changed && !refused {
            return;
        }
        if self.library.inbox.is_some() && library.inbox.is_none() {
            self.clear_inbox(cx);
        }
        let previous = self.library.copy.clone();
        self.library = library.clone();
        if inbox_changed || self.library.offline {
            self.refresh_access(cx);
        }

        self.palette.changing();
        let build = cx.background_spawn(async move {
            let empty = crate::navigation::Inbox::default();
            let saves = library.copy.saves().unwrap_or_default();
            let mut activity = activity::Queue::read(&library.copy, &saves);
            activity.changes(&previous, &library.copy);
            if let Some(share) = library
                .share
                .as_ref()
                .filter(|s| s.readable() && s.copy.access == tonaris_sync::Access::Edit)
            {
                let mut queue =
                    activity::Queue::read(&share.copy, &share.copy.saves().unwrap_or_default());
                if let Some(old) = previous_share {
                    queue.changes(&old, &share.copy);
                }
                activity.include(&share.root, queue);
            }
            let results = capture::ResultRow::rows(&saves);
            let operations = trash::operations(&saves);
            let fields = fields::Definitions::read(&library.copy, library.demo.is_some(), &saves)?;
            let mut catalog = Catalog::read(
                &library.copy,
                library.inbox.as_deref().unwrap_or(&empty),
                library.demo.as_deref(),
                library.creator,
            )?;
            catalog.active_share(&library)?;
            let shared = library
                .share
                .as_ref()
                .filter(|s| s.readable() && s.copy.access == tonaris_sync::Access::Edit)
                .map(|s| {
                    (
                        s.root.clone(),
                        capture::ResultRow::rows(&s.copy.saves().unwrap_or_default()),
                    )
                });
            Ok::<_, anyhow::Error>((catalog, results, operations, fields, activity, shared))
        });
        self.load = Some(cx.spawn(async move |view, cx| {
            let next = build.await;
            let _ = view.update(cx, |v, cx| {
                if let Ok((catalog, results, operations, fields, activity, shared)) = next {
                    v.observe_saves(activity, cx);
                    v.fields.data = fields;
                    if let Some((root, owned)) = &mut v.personal_form {
                        owned.results = results;
                        v.form.results = shared
                            .filter(|(r, _)| r == root)
                            .map_or_default(|(_, rows)| rows);
                    } else {
                        v.form.results = results;
                    }
                    v.install(catalog, cx);
                    v.observe_trash(operations);
                    v.refresh_page(cx);
                    v.query(cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
    fn install(&mut self, catalog: Catalog, cx: &gpui_kit::App) {
        if !catalog.items.contains_key(&self.nav.current.id) {
            self.recover_removed_list(cx);
        }
        let initial = self.catalog.items.is_empty();
        if let Some(root) = self.shared_root()
            && !catalog.items.contains_key(&self.nav.current.id)
        {
            let fallback = format!("shared/{root}/{root}");
            if catalog.items.contains_key(&fallback) {
                self.nav.current.id = fallback;
                self.nav.current.selection = None;
            } else {
                self.nav.current.id = "shared".into();
                self.nav.current.selection = None;
                self.send(Action::ReloadInbox);
            }
            self.dialog = None;
            self.panel_opener = None;
            self.inspector = inspector::Inspector::default();
        }
        self.catalog = catalog;
        self.map.invalidate();
        self.drafts
            .retain(|route, _| self.catalog.items.contains_key(route));
        if initial {
            if self.library.demo.is_some() && self.device.last_view.is_none() {
                self.device.expanded.push("shared".into());
                self.device.last_view = self
                    .catalog
                    .items
                    .values()
                    .find(|i| i.name == "Late night")
                    .map(|i| i.id.clone());
            }
            if self.library.inbox.is_none() && !self.library.offline {
                self.pending_share = self
                    .device
                    .last_view
                    .clone()
                    .filter(|s| s.starts_with("shared/"));
            }
            self.nav = Navigation::restore(&self.device, &self.catalog);
            self.scroll
                .set_offset(point(px(0.), px(self.nav.current.scroll)));
        } else {
            self.nav.reconcile(&self.catalog);
        }
        if self.library.inbox.is_some()
            && let Some(id) = self.pending_share.take()
            && self.catalog.items.contains_key(&id)
        {
            self.nav.current.id = id;
            self.nav.reveal(&self.catalog);
        }
        self.rebuild(initial);
    }
    fn watch_current_share(&mut self) {
        let root = if self.nav.current.id == "activity" {
            self.watching.as_deref()
        } else {
            crate::active_share::root(&self.nav.current.id)
        };
        if self.library.demo.is_none() && self.watching.as_deref() != root {
            self.watching = root.map(str::to_owned);
            self.send(Action::OpenShare(self.watching.clone()));
        }
    }
    fn refresh_page(&mut self, cx: &Context<'_, Self>) {
        self.check_fields(cx);
        self.check_history(cx);
        self.check_sharing(cx);
        self.map_update(self.page.as_ref().is_none_or(|p| p.route != "map"), cx);
        self.watch_current_share();
        let Some(item) = self.catalog.items.get(&self.nav.current.id).cloned() else {
            return;
        };
        if self.page.as_ref().is_none_or(|p| p.route != item.id) {
            self.page = None;
            self.reorder_motion = None;
            if self
                .inspector
                .editor
                .as_ref()
                .is_some_and(|e| e.route != item.id)
            {
                self.inspector.editor = None;
                self.inspector.picker = None;
                self.dialog = None;
            }
            self.inspector.list = None;
            self.inspector.checked.clear();
            self.inspector.reveal = None;
            self.stash_header();
            if self.device.editing {
                self.header = self.drafts.remove(&item.id);
            }
            self.collapsed.clear();
            self.cursor_id = None;
        }
        self.failure = None;
        let library = self.library.clone();
        let data = cx.background_spawn(async move { page::Page::read(&library, &item) });
        self.page_load = Some(cx.spawn(async move |view, cx| {
            let result = data.await;
            let _ = view.update(cx, |v, cx| {
                if result.as_ref().is_ok_and(|p| {
                    v.nav.current.id != p.route || !v.catalog.items.contains_key(&p.route)
                }) {
                    return;
                }
                v.failure = result.is_err().then_some("Couldn’t load this view.");
                v.page = result.ok().map(|mut p| {
                    p.collapse(&v.collapsed);
                    Arc::new(p)
                });
                if let Some(page) = &v.page {
                    if let Some(editor) = &mut v.inspector.editor {
                        editor.reload = true;
                    }
                    if let Some(fields) = &mut v.inspector.list {
                        fields.reload_covers(page, cx);
                    }
                    if v.cursor_id
                        .as_ref()
                        .is_none_or(|id| !page.order.contains(id))
                    {
                        v.cursor_id = v
                            .nav
                            .current
                            .selection
                            .clone()
                            .filter(|id| page.order.contains(id));
                    }
                    let waiting_for_share = page.route.starts_with("shared/")
                        && v.library.demo.is_none()
                        && v.library.shared(&page.route).is_none();
                    if v.nav
                        .current
                        .selection
                        .as_ref()
                        .is_some_and(|id| !page.albums.contains_key(id))
                        && !waiting_for_share
                    {
                        v.nav.current.standalone = false;
                        v.nav.current.selection = None;
                        if v.inspector.editor.as_ref().is_some_and(|e| e.album)
                            && let Some(e) = v.inspector.editor.take()
                        {
                            e.take_input(cx, &mut v.recovered);
                        }
                        v.inspector.picker = None;
                        if matches!(v.dialog, Some(Dialog::Artwork | Dialog::Destinations)) {
                            v.dialog = None;
                        }
                        v.message = Some("The album left this view.".into());
                    }
                    if !waiting_for_share
                        && let Some(id) = v.inspector.reveal.take()
                        && let Some(i) = page.order.iter().position(|key| key == &id)
                    {
                        v.cursor_id = Some(id);
                        v.choose(i, cx);
                    }
                }
                cx.notify();
            });
        }));
    }
    fn rebuild(&mut self, reveal: bool) {
        let cursor = self.rows.get(self.cursor).map(|row| row.id.clone());
        self.rows = self.catalog.visible(&self.nav.expanded);
        let target = if reveal {
            Some(&self.nav.current.id)
        } else {
            cursor.as_ref()
        };
        self.cursor = self
            .rows
            .iter()
            .position(|row| Some(&row.id) == target)
            .unwrap_or_default();
        if reveal {
            self.show_cursor();
        }
    }
    fn show_cursor(&self) {
        self.tree
            .scroll_to_item(self.cursor, ScrollStrategy::Nearest);
    }
    fn remember_scroll(&mut self, cx: &Context<'_, Self>) {
        let timer = cx
            .background_executor()
            .timer(std::time::Duration::from_millis(180));
        self.scroll_save = Some(cx.spawn(async move |view, cx| {
            timer.await;
            let _ = view.update(cx, |v, _| v.save());
        }));
    }
    fn save(&mut self) {
        self.device
            .selected_album
            .clone_from(&self.nav.current.selection);
        #[allow(clippy::cast_possible_truncation)]
        {
            self.device.scroll_offset = f32::from(self.scroll.offset().y).round() as i32;
        }
        self.device.last_view = Some(self.nav.current.id.clone());
        self.device.expanded = self.nav.expanded.iter().cloned().collect();
        self.device.expanded.sort();
        self.send(Action::Remember(self.device.clone()));
    }
    fn go(&mut self, id: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.catalog.items.contains_key(id) {
            let panel_hidden = self.device.panel_hidden;
            self.navigate(w, cx, |nav| nav.open(id.into(), panel_hidden));
        }
    }
    fn navigate(
        &mut self,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
        change: impl FnOnce(&mut Navigation),
    ) {
        self.navigate_with_focus(w, cx, change, |v| &v.focus);
    }
    fn navigate_with_focus(
        &mut self,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
        change: impl FnOnce(&mut Navigation),
        focus: fn(&Self) -> &FocusHandle,
    ) {
        if !self.finish_editor(w, cx) {
            if self.dialog.is_some() {
                self.close(w, cx);
            }
            return;
        }
        if matches!(
            self.nav.current.id.as_str(),
            "shared" | "people" | "invitations"
        ) {
            self.reset_query(w, cx);
        }
        self.tree_prefix = None;
        self.message = None;
        self.inspector.scroll = gpui_kit::ScrollHandle::new();
        self.inspector.review = false;
        self.pending_share = None;
        self.nav.current.scroll = self.scroll.offset().y.into();
        let root = self.shared_root().map(str::to_owned);
        change(&mut self.nav);
        if root.as_deref() != self.shared_root() {
            self.restore_personal_form(true, cx);
            self.organize = organize::Organizer::default();
        }
        self.scroll
            .set_offset(point(px(0.), px(self.nav.current.scroll)));
        self.nav.reveal(&self.catalog);
        self.rebuild(true);
        self.refresh_page(cx);
        self.drawer = false;
        self.panel_opener = None;
        self.close(w, cx);
        focus(self).focus(w, cx);
        self.save();
        cx.notify();
    }
    pub(super) fn supports_panel(&self) -> bool {
        !matches!(
            self.nav.current.id.as_str(),
            "settings" | "approvals" | "admin"
        )
    }
    fn can_dock_panel(&self, width: f32) -> bool {
        width >= 1100.
            && self.supports_panel()
            && self
                .catalog
                .items
                .get(&self.nav.current.id)
                .is_some_and(|item| item.albums() && self.field_access())
    }
    fn layout(&self, width: f32) -> Layout {
        let drawer = width < 760.;
        let sidebar = if (drawer && !self.drawer) || (!drawer && self.device.sidebar_hidden) {
            0.
        } else {
            f32::from(
                self.device
                    .sidebar_width
                    .unwrap_or(if width < 1100. { 200 } else { 240 }),
            )
            .clamp(200., 360.)
        };
        let narrow = width < 1100.;
        let current = &self.nav.current;
        if current.standalone && current.panel && current.selection.is_some() {
            return Layout {
                sidebar,
                drawer,
                panel: width - if drawer { 0. } else { sidebar },
                overlay: false,
                docked: false,
            };
        }
        let dockable = self.can_dock_panel(width);
        let docked = dockable && !current.panel_hidden;
        let overlay = narrow || (dockable && current.panel_hidden);
        let panel = if !self.supports_panel() {
            0.
        } else if docked || current.panel {
            f32::from(self.device.panel_width.unwrap_or(380)).clamp(320., 560.)
        } else {
            0.
        };
        let sidebar = if overlay || sidebar == 0. {
            sidebar
        } else {
            sidebar.min((width - 440. - panel).max(200.))
        };
        let panel = if overlay {
            panel.min(width)
        } else {
            panel.min(width - 440. - sidebar)
        };
        Layout {
            sidebar,
            drawer,
            panel,
            overlay,
            docked,
        }
    }
    fn toggle_sidebar(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let narrow = w.viewport_size().width < px(760.);
        if narrow {
            if !self.finish_editor(w, cx) {
                return;
            }
            self.drawer = !self.drawer;
            self.panel_opener = None;
            self.nav.current.panel = false;
            self.nav.current.selection = None;
            self.nav.current.standalone = false;
        } else {
            self.device.sidebar_hidden = !self.device.sidebar_hidden;
            self.save();
        }
        if (narrow && !self.drawer) || (!narrow && self.device.sidebar_hidden) {
            self.focus.focus(w, cx);
        } else {
            self.sidebar.focus(w, cx);
        }
        cx.notify();
    }
    fn update_panel(
        &mut self,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
        change: impl FnOnce(&mut Self, f32, bool),
    ) -> bool {
        if self.dialog.is_some() || !self.finish_editor(w, cx) {
            return false;
        }
        let width = f32::from(w.viewport_size().width);
        let open = self.layout(width).panel > 0.;
        self.inspector.review = false;
        self.inspector.scroll = gpui_kit::ScrollHandle::new();
        self.drawer = false;
        self.nav.current.standalone = false;
        self.nav.current.selection = None;
        change(self, width, open);
        self.save();
        cx.notify();
        true
    }
    fn close_panel(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.update_panel(w, cx, |v, _, _| v.nav.current.panel = false) {
            return;
        }
        let closed = self.layout(f32::from(w.viewport_size().width)).panel <= 0.;
        if closed && let Some(trigger) = self.panel_opener.take() {
            trigger.focus(w, cx);
        } else {
            if closed {
                self.panel_opener = None;
            }
            self.focus.focus(w, cx);
        }
    }
    fn toggle_panel(&mut self, keyboard: bool, w: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.supports_panel() {
            return;
        }
        let trigger = keyboard.then(|| w.focused(cx).unwrap_or_else(|| self.panel_toggle.clone()));
        let mut opened = false;
        let mut docked_scope = false;
        if !self.update_panel(w, cx, |v, width, open| {
            opened = !open;
            docked_scope = v.can_dock_panel(width);
            if docked_scope {
                v.device.panel_hidden = open;
                v.nav.current.panel_hidden = open;
                v.nav.current.panel = false;
            } else {
                v.nav.current.panel = !open;
            }
        }) {
            return;
        }
        if opened && !docked_scope {
            self.panel_opener.clone_from(&trigger);
        } else {
            self.panel_opener = None;
        }
        if let Some(handle) = trigger {
            handle.focus(w, cx);
        } else {
            self.focus.focus(w, cx);
        }
    }
    fn stash_header(&mut self) {
        if let Some(h) = self.header.take()
            && h.start != h.draft
            && self.catalog.items.contains_key(&h.route)
        {
            self.drafts.insert(h.route.clone(), h);
        }
    }
    fn toggle_edit(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.dialog.is_some() || !self.finish_editor(w, cx) {
            return;
        }
        if self.inspector.review {
            self.nav.current.selection = None;
            self.inspector.review = false;
            self.focus.focus(w, cx);
        }
        self.inspector.scroll = gpui_kit::ScrollHandle::new();
        if self.nav.current.id.starts_with("shared/") && !self.field_access() {
            return;
        }
        self.device.editing = !self.device.editing;
        if self.device.editing {
            self.header = self.drafts.remove(&self.nav.current.id);
        } else {
            self.stash_header();
            self.inspector.checked.clear();
        }
        self.save();
        cx.notify();
    }
    fn can_add(&self) -> bool {
        let id = &self.nav.current.id;
        self.catalog
            .items
            .get(id)
            .is_some_and(|i| i.albums() && self.field_access())
            && (id == "unsorted"
                || self
                    .content_copy()
                    .record::<serde_json::Value>("container", page::raw(id))
                    .ok()
                    .flatten()
                    .is_some_and(|v| v["kind"] == "list"))
    }
    fn open(&mut self, dialog: Dialog, w: &mut Window, cx: &mut Context<'_, Self>) {
        if (dialog == Dialog::Add && !self.can_add())
            || (dialog == Dialog::Display && !self.can_display())
        {
            return;
        }
        if self.dialog == Some(dialog) {
            self.close(w, cx);
            return;
        }
        if self.dialog.is_none() {
            self.previous = w.focused(cx);
        }
        self.dialog_scroll = ScrollHandle::new();
        self.path_cursor = self
            .catalog
            .path(&self.nav.current.id)
            .len()
            .saturating_sub(1);
        if dialog == Dialog::Path {
            self.dialog_scroll.scroll_to_item(self.path_cursor);
        }
        self.opener = if self.dialog == Some(Dialog::Account) && dialog == Dialog::Shortcuts {
            Opener::Account {
                from_more: self.opener == Opener::More,
            }
        } else if self.dialog == Some(Dialog::More) {
            Opener::More
        } else {
            Opener::Default
        };
        self.dialog = Some(dialog);
        self.inspector.service_album = None;
        self.dialog_focus.focus(w, cx);
        if dialog == Dialog::Add {
            self.device.editing = true;
            self.save();
            self.switch_form(w, cx);
            self.form.open(page::raw(&self.nav.current.id), w, cx);
        }
        if dialog == Dialog::Position {
            self.move_target = self.page.as_ref().and_then(|p| {
                p.order
                    .get(self.active_index(p))
                    .map(|key| (p.route.clone(), key.clone()))
            });
        }
        if matches!(dialog, Dialog::Index | Dialog::Position) {
            self.index.update(cx, |f, cx| {
                f.set_value("", w, cx);
                f.focus(w, cx);
            });
        }
        if dialog == Dialog::Search {
            self.open_palette(w, cx);
        }
        cx.notify();
    }
    fn close(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.dialog == Some(Dialog::Search) {
            self.palette.clear();
        }
        if self.dialog == Some(Dialog::Destinations) {
            self.clear_destinations();
        }
        if self.dialog == Some(Dialog::Review) {
            self.activity.review = None;
        }
        if self.dialog == Some(Dialog::Field) {
            self.fields.close();
        }
        if self.dialog == Some(Dialog::Artwork) {
            self.inspector.picker = None;
        }

        if self.dialog == Some(Dialog::Manage) {
            if self.previous_choice(w, cx) {
                return;
            }
            self.organize.form = None;
        }
        let sharing = self.dialog == Some(Dialog::Sharing);
        if self.dialog.take().is_some() {
            if sharing {
                self.reset_query(w, cx);
                self.check_sharing(cx);
            }
            self.previous
                .take()
                .unwrap_or_else(|| self.focus.clone())
                .focus(w, cx);
            cx.notify();
        }
    }
    fn resize_drag(
        &mut self,
        e: &gpui_kit::MouseMoveEvent,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(edge) = self.drag {
            let width = if edge == Edge::Sidebar {
                e.position.x
            } else {
                w.viewport_size().width - e.position.x
            };
            self.resize(edge, Some(width.into()), cx);
        }
    }
    fn finish_drag(
        &mut self,
        _: &gpui_kit::MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.map.release();
        self.scrubbing = false;
        if self.drag.take().is_some() {
            self.save();
            cx.notify();
        }
    }
    fn path_key(&mut self, key: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        let items = self.catalog.path(&self.nav.current.id);
        let last = items.len().saturating_sub(1);
        match key {
            "up" => self.path_cursor = self.path_cursor.saturating_sub(1),
            "down" => self.path_cursor = (self.path_cursor + 1).min(last),
            "home" => self.path_cursor = 0,
            "end" => self.path_cursor = last,
            "enter" => {
                if let Some(row) = items.get(self.path_cursor) {
                    self.go(&row.id.clone(), w, cx);
                    return;
                }
            }
            _ => return,
        }
        self.dialog_scroll.scroll_to_item(self.path_cursor);
        cx.notify();
    }
    // A focused GPUI text field binds the platform submit chord before key-down.
    fn submit_input(
        &mut self,
        action: &gpui_kit::base::input::Enter,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.dialog == Some(Dialog::Search) && action.secondary {
            self.open_standalone(w, cx);
            cx.stop_propagation();
            return;
        }
        if self.dialog == Some(Dialog::Field) && action.secondary {
            self.save_field(false, w, cx);
            cx.stop_propagation();
            return;
        }
        if !action.secondary {
            return;
        }
        if self.dialog.is_none() && self.list_submit(w, cx) {
            cx.stop_propagation();
            return;
        }
        if self.dialog == Some(Dialog::Manage) {
            self.submit_manage(w, cx);
            cx.stop_propagation();
            return;
        }
        if self.dialog == Some(Dialog::Add) {
            self.submit_add(w, cx);
            cx.stop_propagation();
        } else if self.dialog.is_none()
            && self
                .inspector
                .editor
                .as_ref()
                .is_some_and(|e| e.focused(w, cx))
        {
            self.save_editor(w, cx);
            cx.stop_propagation();
        }
    }
    fn capture_input_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<'_, Self>) {
        match self.dialog {
            Some(Dialog::Tree) => self.row_key(e, w, cx),
            Some(Dialog::Manage) => self.picker_key(e, w, cx),
            Some(Dialog::Destinations) => self.destination_key(e, w, cx),
            Some(Dialog::Search) => self.palette_key(e, w, cx),
            _ => self.map_key(e, w, cx),
        }
    }
    fn dialog_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<'_, Self>) {
        let key = e.keystroke.key.as_str();
        if self.dialog == Some(Dialog::Shortcuts) && self.scroll_shortcuts(key) {
            cx.stop_propagation();
            cx.notify();
            return;
        }

        if key == "enter" && (e.keystroke.modifiers.platform || e.keystroke.modifiers.control) {
            match self.dialog {
                Some(Dialog::Field) => self.save_field(false, w, cx),
                Some(Dialog::Manage) => self.submit_manage(w, cx),
                Some(Dialog::Add) => self.submit_add(w, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if self.dialog.is_some_and(|d| d.menu() && d != Dialog::Path)
            && matches!(key, "up" | "down")
        {
            if key == "up" {
                w.focus_prev(cx);
            } else {
                w.focus_next(cx);
            }
            cx.stop_propagation();
            return;
        }
        if self.dialog == Some(Dialog::Path) && key != "escape" {
            self.path_key(key, w, cx);
            return;
        }
        if matches!(self.dialog, Some(Dialog::Index | Dialog::Position)) && key == "enter" {
            self.jump(w, cx);
            return;
        }
        if key == "escape" {
            match (self.dialog, self.opener) {
                (Some(Dialog::Shortcuts), Opener::Account { from_more }) => {
                    self.open(Dialog::Account, w, cx);
                    if from_more {
                        self.opener = Opener::More;
                    }
                    self.shortcut_focus.focus(w, cx);
                }
                (Some(Dialog::Account), Opener::More) => {
                    self.open(Dialog::More, w, cx);
                    self.account_focus.focus(w, cx);
                }
                _ => self.close(w, cx),
            }
        }
    }
    fn album_open(&self) -> bool {
        self.nav.current.panel
            && !self.drawer
            && self.field_access()
            && self.nav.current.selection.as_ref().is_some_and(|id| {
                self.page
                    .as_ref()
                    .is_some_and(|p| p.albums.contains_key(id))
            })
    }
    fn edit_open_album(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        if !self.album_open() || !self.finish_editor(w, cx) {
            return false;
        }
        if !self.device.editing {
            self.toggle_edit(w, cx);
        }
        if let Some(page) = self.page.clone() {
            self.prepare_album(&page, w, cx);
        }
        self.inspector
            .editor
            .as_ref()
            .is_some_and(editor::Editor::panel)
    }
    fn field_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let key = e.keystroke.key.as_str();
        if self.dialog.is_none()
            && self.nav.current.id == "settings"
            && (e.keystroke.modifiers.platform || e.keystroke.modifiers.control)
            && self.section_key(key, w, cx)
        {
            cx.stop_propagation();
            return true;
        }
        if self.dialog.is_none() && self.nav.current.id == "trash" && self.trash_key_input(w, cx) {
            if key == "escape" {
                self.focus.focus(w, cx);
                cx.stop_propagation();
            }
            return true;
        }
        if self.dialog.is_none() && (self.settings.focused(w, cx) || self.list_key(e, w, cx)) {
            return true;
        }
        if self.dialog.is_some() {
            self.dialog_key(e, w, cx);
            return true;
        }
        if self
            .inspector
            .editor
            .as_ref()
            .is_some_and(|e| e.focused(w, cx))
        {
            if key == "escape" {
                self.revert_field(w, cx);
            }
            if key == "enter" && (e.keystroke.modifiers.platform || e.keystroke.modifiers.control) {
                self.save_editor(w, cx);
            }
            return true;
        }
        false
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<'_, Self>) {
        let key = e.keystroke.key.as_str();
        if self.field_key(e, w, cx) {
            return;
        }
        if key == "v"
            && (e.keystroke.modifiers.platform || e.keystroke.modifiers.control)
            && self.can_add()
        {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                if !self.paste_album_links(&text, w, cx) {
                    self.pasted(&text, w, cx);
                }
                cx.stop_propagation();
            }
            return;
        }
        if key == "l" && (e.keystroke.modifiers.platform || e.keystroke.modifiers.control) {
            self.open(Dialog::Path, w, cx);
            cx.stop_propagation();
            return;
        }
        if key == "l"
            && e.keystroke.modifiers == gpui_kit::Modifiers::default()
            && self.album_open()
        {
            self.open_destinations(w, cx);
            cx.stop_propagation();
            return;
        }
        if self.organize_key(e, w, cx) {
            cx.stop_propagation();
            return;
        }
        if !self.sidebar.is_focused(w) && self.collection_key(e, w, cx) {
            cx.stop_propagation();
            return;
        }
        if e.keystroke.modifiers.platform
            || e.keystroke.modifiers.control
            || e.keystroke.modifiers.alt
        {
            return;
        }
        match key {
            "escape" if self.drawer => self.toggle_sidebar(w, cx),
            "escape" if self.nav.current.panel => self.close_panel(w, cx),
            "[" => self.toggle_sidebar(w, cx),

            "f6" => {
                self.tree_prefix = None;
                self.keyboard = true;
                if self.sidebar.is_focused(w) {
                    self.focus.focus(w, cx);
                } else if self.layout(w.viewport_size().width.into()).sidebar > 0. {
                    if let Some(position) =
                        self.rows.iter().position(|r| r.id == self.nav.current.id)
                    {
                        self.cursor = position;
                    }
                    self.show_cursor();
                    self.sidebar.focus(w, cx);
                } else {
                    self.toggle_sidebar(w, cx);
                }
                cx.notify();
            }
            "e" => self.toggle_edit(w, cx),
            "?" => self.open(Dialog::Shortcuts, w, cx),
            "v" => self.open(Dialog::Display, w, cx),
            "c" => self.open(Dialog::Add, w, cx),
            _ if self.sidebar.is_focused(w) && self.type_in_tree(e, cx) => {
                cx.stop_propagation();
                return;
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Workspace {
    fn visible_page(&self) -> Option<Arc<page::Page>> {
        self.page
            .clone()
            .filter(|p| p.route == self.nav.current.id && self.catalog.items.contains_key(&p.route))
    }
    fn history_step(&mut self, forward: bool, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.dialog.is_none() {
            self.navigate(w, cx, |nav| nav.step(forward));
        }
    }
}
fn workspace_body() -> gpui_kit::Div {
    div()
        .flex()
        .relative()
        .w_full()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
}
impl Render for Workspace {
    fn render(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        style::begin_labels();
        let width = f32::from(w.viewport_size().width);
        let layout = self.layout(width);
        let mut frame = div()
            .id("workspace")
            .role(gpui_kit::Role::Group)
            .aria_label("Tonaris workspace")
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(style::BG_PANEL))
            .track_focus(&self.focus)
            .key_context("Workspace")
            .capture_action(cx.listener(Self::submit_input))
            .capture_key_down(cx.listener(Self::capture_input_key))
            .on_key_down(cx.listener(Self::key))
            .on_drop(cx.listener(Self::dropped))
            .on_action(cx.listener(|v, _: &menu::Search, w, cx| v.open(Dialog::Search, w, cx)))
            .on_action(cx.listener(|v, _: &menu::Sidebar, w, cx| v.toggle_sidebar(w, cx)))
            .on_action(cx.listener(|v, _: &menu::ToggleEdit, w, cx| v.toggle_edit(w, cx)))
            .on_action(cx.listener(|v, _: &menu::Display, w, cx| v.open(Dialog::Display, w, cx)))
            .on_action(cx.listener(|v, _: &menu::AddAlbums, w, cx| v.open(Dialog::Add, w, cx)))
            .on_action(cx.listener(|v, _: &menu::GoBack, w, cx| {
                v.history_step(false, w, cx);
            }))
            .on_action(cx.listener(|v, _: &menu::GoForward, w, cx| {
                v.history_step(true, w, cx);
            }))
            .on_action(cx.listener(|v, _: &menu::Settings, w, cx| {
                v.select_area(settings::Area::Preferences, w, cx);
            }))
            .on_action(|_: &menu::Minimize, w, _| w.minimize_window())
            .on_action(|_: &menu::Zoom, w, _| w.zoom_window())
            .on_action(cx.listener(|v, _: &menu::Help, _, _| v.send(Action::Help)))
            .on_mouse_move(cx.listener(Self::resize_drag))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_drag))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_drag));
        if self.catalog.items.is_empty() {
            return frame.child(div().m_auto().child("Opening your collection…"));
        }
        self.visit_settings(w, cx);
        frame = frame.child(self.toolbar(width, &layout, w, cx));
        frame = frame.children(self.access_banner(cx));
        let body = self.panes(width, &layout, w, cx);
        frame = frame
            .child(body)
            .children(self.undo_notice(w, cx))
            .child(self.announcements());
        if let Some(dialog) = self.dialog {
            frame = frame.child(self.popup(dialog, &layout, w, cx));
        }
        self.schedule_art(cx);
        frame
    }
}
#[cfg(test)]
pub mod tests;
