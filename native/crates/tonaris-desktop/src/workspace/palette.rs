use super::{
    Dialog, Workspace,
    content::{note, units, year},
};
use crate::{
    browse::{self, Command, Group, Results, SharedResult, Target},
    style,
};
use gpui_cn::{InputEvent, InputState};
use gpui_kit::{
    Context, Div, Entity, FontWeight, HighlightStyle, KeyDownEvent, ScrollStrategy, StyledText,
    Task, TestSupportExt as _, UniformListScrollHandle, Window, div, prelude::*, px, rgb,
    uniform_list,
};

use std::{collections::HashSet, time::Duration};
use tonaris_sync::core::{
    normalize::{SearchText, latin_key, space},
    wire::Album,
};

pub(super) struct Palette {
    input: Entity<InputState>,
    query: String,
    key: String,
    expanded: HashSet<Group>,
    expanding: Option<Group>,
    local: Option<Task<()>>,
    remote: Option<Task<()>>,
    hits: Results,
    shared: Vec<SharedResult>,
    offline: bool,
    rows: Vec<Row>,
    empty_message: Option<String>,
    cursor: usize,
    restore: Option<Target>,
    scroll: UniformListScrollHandle,
}
enum Row {
    Heading(Group),
    Option(usize),
}
impl Palette {
    pub fn new(w: &mut Window, cx: &mut Context<'_, Workspace>) -> Self {
        let input =
            cx.new(|cx| InputState::new(w, cx).placeholder("Search, or type > for commands…"));
        cx.subscribe(&input, |view, input, event: &InputEvent, cx| {
            if view.dialog == Some(Dialog::Search) && matches!(event, InputEvent::Change) {
                let value = input.read(cx).value().trim_matches(space).to_owned();
                if value != view.palette.query {
                    view.palette.restore = None;
                    view.palette.query = value;
                    view.palette.expanded.clear();
                    view.palette.expanding = None;
                    view.query(cx);
                }
            }
        })
        .detach();
        Self {
            input,
            query: String::new(),
            key: String::new(),
            expanded: HashSet::new(),
            expanding: None,
            local: None,
            remote: None,
            hits: Results::default(),
            shared: vec![],
            offline: false,
            rows: vec![],
            empty_message: None,
            cursor: 0,
            restore: None,
            scroll: UniformListScrollHandle::new(),
        }
    }
    pub fn changing(&mut self) {
        let prior = self
            .target(self.cursor)
            .filter(|target| !matches!(target, Target::Shared(_)))
            .cloned()
            .or_else(|| self.restore.take());
        self.clear();
        self.restore = prior;
    }
    fn cancel_search(&mut self) {
        self.local = None;
        self.remote = None;
        self.shared.clear();
    }
    pub fn clear(&mut self) {
        self.cancel_search();
        self.hits.items.clear();
        self.rows.clear();
        self.empty_message = None;
        self.cursor = 0;
    }
    fn show(&self) {
        self.scroll
            .scroll_to_item(self.cursor, ScrollStrategy::Nearest);
    }
    fn move_cursor(&mut self, down: bool) {
        if self.local.is_some() {
            return;
        }
        let n = self.rows.len();
        for _ in 0..n {
            self.cursor = if down {
                (self.cursor + 1) % n
            } else {
                (self.cursor + n - 1) % n
            };
            if matches!(self.rows.get(self.cursor), Some(Row::Option(_))) {
                self.show();
                break;
            }
        }
    }
    fn target(&self, i: usize) -> Option<&Target> {
        let Row::Option(index) = self.rows.get(i)? else {
            return None;
        };
        self.hits.items.get(*index).map(|p| &p.1)
    }
}
impl Workspace {
    pub(super) fn open_palette(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        self.palette.restore = None;
        self.palette.expanded.clear();
        self.palette.expanding = None;
        self.palette.query.clear();
        self.palette.input.update(cx, |v, cx| {
            v.set_value("", w, cx);
            v.focus(w, cx);
        });
        self.query(cx);
    }
    pub(super) fn query(&mut self, cx: &Context<'_, Self>) {
        if self.dialog != Some(Dialog::Search) {
            return;
        }
        // Cancel superseded work without tearing down the visible list between frames.
        // Closing the palette or changing the library still clears it immediately.
        self.palette.cancel_search();
        self.palette.offline = self.library.offline;
        let q = &self.palette.query;
        if q.is_empty() || q.starts_with('>') {
            let mut hits = Results::default();
            if q.is_empty() {
                let mut seen = HashSet::new();
                for place in self.nav.back.iter().rev() {
                    if place.id != "admin"
                        && !place.id.starts_with("shared/")
                        && self.catalog.items.contains_key(&place.id)
                        && seen.insert(&place.id)
                    {
                        hits.items
                            .push((Group::Recent, Target::Item(place.id.clone())));
                        if seen.len() >= 4 {
                            break;
                        }
                    }
                }
            }
            self.replace_results(hits);
            return;
        }
        let query = q.clone();
        let copy = self.library.copy.clone();
        let expanded = self.palette.expanded.clone();
        let task = cx.background_spawn(async move { Results::owned(&copy, &query, &expanded) });
        self.palette.local = Some(cx.spawn(async move |view, cx| {
            let hits = task.await;
            let _ = view.update(cx, |v, cx| {
                v.replace_results(hits.unwrap_or_default());
                cx.notify();
            });
        }));
        self.search_shared(cx);
    }
    fn replace_results(&mut self, hits: Results) {
        let p = &mut self.palette;
        p.local = None;
        p.key = latin_key(p.query.strip_prefix('>').unwrap_or(&p.query).trim_start());
        p.hits = hits;
        // Old row indices belong to the previous query, even if the new list is as long.
        p.rows.clear();
        self.fill_results();
    }
    fn search_shared(&mut self, cx: &Context<'_, Self>) {
        let query = browse::shared_query(&self.palette.query);
        if self.library.offline {
            return;
        }
        if let Some(data) = &self.library.demo {
            self.palette.shared = browse::demo(data, &query);
            return;
        }
        let Some(remote) = self.library.artwork.clone() else {
            return;
        };

        let timer = cx.background_executor().timer(Duration::from_millis(150));
        self.palette.remote = Some(cx.spawn(async move |view, cx| {
            timer.await;
            let res = remote
                .runtime
                .spawn(async move { browse::shared(&remote.api, &query).await })
                .await;
            let _ = view.update(cx, |v, cx| {
                v.palette.remote = None;
                if let Ok(Ok(hits)) = res {
                    v.palette.shared = hits;
                } else {
                    v.palette.offline = true;
                }
                if v.palette.local.is_none() {
                    v.fill_results();
                }
                cx.notify();
            });
        }));
    }
    fn enabled(&self, command: Command) -> bool {
        let Some(item) = self.catalog.items.get(&self.nav.current.id) else {
            return false;
        };
        let collection = self.can_display();
        match command {
            Command::Go(id) => self.catalog.items.contains_key(id),
            Command::Toggle => !item.id.starts_with("shared/") || self.field_access(),
            Command::Add => self.can_add(),
            Command::Layout("gatefold") | Command::Sort("year") => item.albums(),
            Command::Sort("created") => collection && !item.albums(),
            Command::Display | Command::Layout(_) | Command::Sort(_) => collection,
            Command::Shortcuts | Command::Sidebar => true,
            Command::Create(_) => {
                item.id == "root" || item.kind.is_some() && !item.id.starts_with("shared/")
            }
            Command::Rename | Command::Move => {
                item.kind.is_some() && !item.id.starts_with("shared/")
            }
        }
    }
    fn fill_results(&mut self) {
        let commands = Command::ALL
            .iter()
            .copied()
            .filter(|&cmd| self.enabled(cmd))
            .filter(|cmd| {
                self.palette.key.is_empty()
                    || SearchText::new(&cmd.label(&self.catalog))
                        .tier(&self.palette.key)
                        .is_some()
            })
            .map(Target::Command)
            .collect::<Vec<_>>();
        let p = &mut self.palette;
        let active = p.restore.take().or_else(|| p.target(p.cursor).cloned());
        p.hits
            .items
            .retain(|(group, _)| !matches!(group, Group::Shared | Group::Commands));
        let shared = p
            .shared
            .iter()
            .filter(|row| self.catalog.items.contains_key(&row.route))
            .cloned()
            .map(|r| Target::Shared(Box::new(r)))
            .collect::<Vec<_>>();
        let total = shared.len();
        p.hits
            .group(Group::Shared, shared.into_iter(), total, &p.expanded);
        let count = commands.len();
        p.hits
            .group(Group::Commands, commands.into_iter(), count, &p.expanded);
        p.empty_message = (p.hits.items.is_empty() && p.remote.is_none())
            .then(|| format!("No results for ‘{}’.", p.query));
        p.rows.clear();
        let mut previous = None;
        for (i, (group, _)) in p.hits.items.iter().enumerate() {
            if previous != Some(group) {
                p.rows.push(Row::Heading(*group));
                previous = Some(group);
            }
            p.rows.push(Row::Option(i));
        }
        p.cursor = active
            .and_then(|t| {
                p.rows
                    .iter()
                    .enumerate()
                    .find_map(|(i, _)| (p.target(i) == Some(&t)).then_some(i))
            })
            .unwrap_or(1);
        if let Some(group) = p.expanding
            && let Some(row) = p
                .rows
                .iter()
                .position(|row| matches!(row,Row::Heading(g) if *g==group))
        {
            let next = row + 1 + browse::PREVIEW;
            if p.target(next).is_some() {
                p.cursor = next;
            }
            p.expanding = None;
        }
        p.show();
    }
    pub(super) fn palette_key(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.dialog != Some(Dialog::Search) {
            return;
        }
        let key = e.keystroke.key.as_str();
        match key {
            "up" | "down" => self.palette.move_cursor(key == "down"),
            "enter" => self.pick(
                self.palette.cursor,
                e.keystroke.modifiers.platform || e.keystroke.modifiers.control,
                w,
                cx,
            ),
            "escape" => self.close(w, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
    pub(super) fn open_standalone(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        self.pick(self.palette.cursor, true, w, cx);
    }
    fn pick(&mut self, i: usize, standalone: bool, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.palette.local.is_some() {
            return;
        }
        let Some(target) = self.palette.target(i).cloned() else {
            return;
        };
        let (route, album) = match target {
            Target::Expand(group, _) => {
                self.palette.expanded.insert(group);
                self.palette.expanding = Some(group);
                self.query(cx);
                cx.notify();
                return;
            }
            Target::Command(cmd) => {
                self.close(w, cx);
                self.command(cmd, w, cx);
                return;
            }
            Target::Item(id) => (id, None),
            Target::Album(id) => {
                let Some((list, _)) = browse::album_place(&self.library.copy, &self.catalog, &id)
                else {
                    return;
                };
                (list, Some(id))
            }
            Target::Shared(hit) => (hit.route, hit.album),
        };
        if !self.catalog.items.contains_key(&route) {
            return;
        }
        let panel_hidden = self.device.panel_hidden;
        self.navigate(w, cx, |nav| {
            if standalone && album.is_some() && route == nav.current.id {
                nav.back.push(nav.current.clone());
                nav.forward.clear();
            }
            nav.open(route, panel_hidden);
            nav.current.standalone = standalone && album.is_some();
            nav.current.panel = album.is_some();
            nav.current.selection.clone_from(&album);
        });
        self.inspector.reveal = album;
    }
    fn command(&mut self, cmd: Command, w: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.enabled(cmd) {
            return;
        }
        match cmd {
            Command::Go(id) => self.go(id, w, cx),
            Command::Toggle => self.toggle_edit(w, cx),
            Command::Sidebar => self.toggle_sidebar(w, cx),
            Command::Create(folder) => {
                let route = &self.nav.current.id;
                let i = &self.catalog.items[route];
                let parent = if i.albums() {
                    i.parent.clone().unwrap_or_else(|| "root".into())
                } else {
                    route.clone()
                };
                self.new_container(folder, &parent, w, cx);
            }
            Command::Rename | Command::Move => {
                use super::organize::Mode;
                let mode = if cmd == Command::Move {
                    Mode::Move
                } else {
                    Mode::Edit
                };
                self.manage(&self.nav.current.id.clone(), mode, None, w, cx);
            }
            Command::Add => self.open(Dialog::Add, w, cx),
            Command::Shortcuts => self.open(Dialog::Shortcuts, w, cx),
            Command::Display => self.open(Dialog::Display, w, cx),
            Command::Sort(_) | Command::Layout(_) => {
                if let Some(page) = &self.page {
                    let changes = match cmd {
                        Command::Sort(key) => super::display::sort_choice(page, key),
                        Command::Layout(key) => super::display::layout_choice(
                            key,
                            self.catalog.items[&page.route].albums(),
                        ),
                        _ => return,
                    };
                    self.submit(page.update(changes));
                }
            }
        }
    }
}
pub(super) fn marked(text: String, key: &str) -> StyledText {
    let range = SearchText::highlight(&text, key);
    let highlight = HighlightStyle {
        color: Some(rgb(style::FG_PRIMARY).into()),
        background_color: Some(rgb(style::BG_SELECTED).into()),
        font_weight: Some(FontWeight(650.)),
        ..HighlightStyle::default()
    };
    StyledText::new(text).with_highlights(range.map(|r| (r, highlight)))
}
impl Workspace {
    pub(super) fn palette_body(&self, cx: &Context<'_, Self>) -> Div {
        let p = &self.palette;
        let mut body = div().flex().flex_col().gap(px(8.)).child(
            style::input(&p.input)
                .id("find")
                .h(px(40.))
                .px(px(10.))
                .text_size(px(15.))
                .line_height(px(22.))
                .prefix(
                    style::icon("Search", style::FG_SECONDARY)
                        .size(px(18.))
                        .mr(px(3.)),
                )
                .accessibility_label("Search"),
        );
        if p.rows.is_empty() {
            let message = p.empty_message.as_deref().unwrap_or("Searching…");
            body = body.child(
                div()
                    .h(px(42.))
                    .flex()
                    .items_center()
                    .px(px(8.))
                    .child(note(message).truncate()),
            );
        } else {
            let list = uniform_list(
                "results",
                p.rows.len(),
                cx.processor(|v, range: std::ops::Range<usize>, _, cx| {
                    range.map(|i| v.result(i, cx)).collect()
                }),
            )
            .track_scroll(&p.scroll)
            .w_full()
            .h_full();
            body = body.child(
                div()
                    .id("matches")
                    .h(px(42. * units(p.rows.len().min(9))))
                    .min_h_0()
                    .overflow_hidden()
                    .role(gpui_kit::Role::ListBox)
                    .aria_label("Results")
                    .child(list),
            );
        }
        let mut info = super::controls::line()
            .id("search-hints")
            .flex_shrink_0()
            .px(px(5.))
            .pt(px(8.))
            .border_t_1()
            .border_color(rgb(style::BORDER_SUBTLE));
        if p.offline {
            info = info.child(super::controls::muted(
                "Only your collection · Shared search unavailable",
            ));
        } else {
            for (key, action) in [("↑ ↓", "Choose"), ("Enter", "Open"), ("Esc", "Close")] {
                info = info
                    .child(keycap(key))
                    .child(super::controls::muted(action).mr(px(6.)));
            }
        }
        let selected = p.target(p.cursor).map_or_else(
            || {
                if p.local.is_none() && p.remote.is_none() {
                    "No results".into()
                } else {
                    String::new()
                }
            },
            |t| self.label(t),
        );
        body.child(info.test_support())
            .child(super::controls::announcement("search-selection", selected))
    }
    fn command_icon(&self, cmd: &Command) -> &str {
        match cmd {
            Command::Go(id) => self
                .catalog
                .items
                .get(*id)
                .map_or("Library", |item| item.icon.as_str()),
            Command::Toggle | Command::Rename => "Pencil",
            Command::Display => "SlidersHorizontal",
            Command::Add => "Plus",
            Command::Shortcuts => "Keyboard",
            Command::Sidebar => "PanelLeft",
            Command::Create(true) => "folder",
            Command::Create(false) => "list",
            Command::Move => "FolderOpen",
            Command::Layout("grid") => "LayoutGrid",
            Command::Layout("rows") => "Rows3",
            Command::Layout(_) => "GalleryHorizontal",
            Command::Sort(_) => "ArrowUpNarrowWide",
        }
    }
    fn result(&self, index: usize, cx: &Context<'_, Self>) -> Div {
        let row = div().w_full().h(px(42.)).flex().items_center();
        let p = &self.palette;
        if let Some(Row::Heading(group)) = p.rows.get(index) {
            return row.px(px(8.)).child(
                note(group.title())
                    .text_size(px(12.))
                    .font_weight(FontWeight(600.)),
            );
        }
        let Some(target) = p.target(index) else {
            return row;
        };
        let option = div()
            .w_full()
            .h(px(42.))
            .flex()
            .items_center()
            .id(format!("hit-{index}"))
            .role(gpui_kit::Role::ListBoxOption)
            .aria_label(self.label(target))
            .aria_selected(index == p.cursor)
            .cursor_pointer()
            .rounded_md()
            .px(px(8.))
            .gap(px(10.))
            .when(index == p.cursor, |d| d.bg(rgb(style::BG_SELECTED)))
            .on_mouse_move(cx.listener(move |v, _, _, cx| {
                if v.palette.local.is_none() && v.palette.cursor != index {
                    v.palette.cursor = index;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |v, _, w, cx| v.pick(index, false, w, cx)))
            .test_support();
        let icon = |name: &str, tint| {
            super::controls::line()
                .size(px(24.))
                .justify_center()
                .child(style::icon(name, tint))
        };
        let (glyph, title, sub, place) = match target {
            Target::Item(id) => {
                let Some(item) = self.catalog.items.get(id) else {
                    return row;
                };
                let path = item
                    .parent
                    .as_deref()
                    .map_or_default(|k| browse::path(&self.catalog, k));
                (
                    icon(&item.icon, item.color),
                    item.name.clone(),
                    String::new(),
                    path,
                )
            }
            Target::Album(id) => {
                let Ok(Some(a)) = self.library.copy.record::<Album>("album", id) else {
                    return row;
                };
                let path = browse::album_place(&self.library.copy, &self.catalog, id)
                    .map_or_default(|p| p.1);
                let date = year(&a);
                let mut sub = a.artist_credit.clone();
                if !date.is_empty() {
                    sub.push_str(" · ");
                    sub.push_str(&date);
                }
                (self.covers.sleeve(&a, 24.), a.title, sub, path)
            }
            Target::Shared(r) => (
                icon("Users", style::FG_SECONDARY),
                r.title.clone(),
                r.sub.clone(),
                r.place.clone(),
            ),
            Target::Command(cmd) => (
                icon(self.command_icon(cmd), style::FG_SECONDARY),
                cmd.label(&self.catalog),
                String::new(),
                cmd.shortcut().to_owned(),
            ),
            Target::Expand(_, total) => {
                return div().child(option.child(note(format!("Show all {total}"))));
            }
        };
        let title = lines(title, sub, &p.key);
        div().child(
            option
                .child(glyph)
                .child(title)
                .when(!place.is_empty(), |d| {
                    if matches!(target, Target::Command(_)) {
                        d.child(keycap(&place))
                    } else {
                        d.child(note(place).max_w(px(220.)).truncate().text_size(px(12.)))
                    }
                }),
        )
    }
    fn label(&self, target: &Target) -> String {
        match target {
            Target::Item(id) => self
                .catalog
                .items
                .get(id)
                .map_or_default(crate::navigation::Item::label),
            Target::Album(id) => self
                .library
                .copy
                .record::<Album>("album", id)
                .ok()
                .flatten()
                .map_or_default(|a| format!("{} · {}", a.title, a.artist_credit)),
            Target::Shared(r) => format!("{} · {} · {}", r.title, r.sub, r.place),
            Target::Command(cmd) => cmd.label(&self.catalog),
            Target::Expand(_, total) => format!("Show all {total}"),
        }
    }
    pub(super) fn scroll_shortcuts(&self, key: &str) -> bool {
        let scroll = &self.dialog_scroll;
        let mut at = scroll.offset();
        let page = (scroll.bounds().size.height - px(32.)).max(px(24.));
        let end = -scroll.max_offset().y;
        at.y = match key {
            "up" => at.y + px(48.),
            "down" => at.y - px(48.),
            "pageup" => at.y + page,
            "pagedown" => at.y - page,
            "home" => px(0.),
            "end" => end,
            _ => return false,
        }
        .clamp(end, px(0.));
        scroll.set_offset(at);
        true
    }

    pub(super) fn shortcuts(body: Div, wide: bool) -> Div {
        let column = |groups: &[ShortcutGroup]| {
            super::controls::column()
                .flex_1()
                .gap(px(18.))
                .children(groups.iter().map(|&(heading, rows)| {
                    super::controls::column()
                        .gap(px(4.))
                        .flex_shrink_0()
                        .child(
                            super::controls::title(heading)
                                .pb(px(5.))
                                .mb(px(3.))
                                .border_b_1()
                                .border_color(rgb(style::BORDER_SUBTLE)),
                        )
                        .children(rows.iter().map(|(label, key)| shortcut(label, key)))
                }))
        };
        if wide {
            let (left, right) = SHORTCUTS.split_at(3);
            body.flex_row()
                .gap(px(32.))
                .child(column(left))
                .child(column(right))
        } else {
            body.child(column(SHORTCUTS))
        }
    }
}
type ShortcutGroup = (&'static str, &'static [(&'static str, &'static str)]);
const HISTORY_KEYS: &str = if cfg!(target_os = "macos") {
    "⌘[ / ⌘]"
} else {
    "Alt+← / →"
};
const SHORTCUTS: &[ShortcutGroup] = &[
    (
        "Navigation",
        &[
            ("Search", "⌘K"),
            ("Previous / next location", HISTORY_KEYS),
            ("Path", "⌘L"),
            ("Toggle sidebar", "["),
            ("Switch focus between tree and page", "F6"),
            ("Toggle View and Edit", "E"),
            ("Display", "V"),
            ("Keyboard shortcuts", "?"),
            ("Close or cancel", "Esc"),
        ],
    ),
    (
        "Search",
        &[
            ("Show commands", ">"),
            ("Choose a result", "↑ / ↓"),
            ("Open result", "Enter"),
            ("Open album on its own", "⌘Enter"),
        ],
    ),
    (
        "Folders and lists",
        &[
            ("Find a visible name in the tree", "Type letters"),
            ("Previous / next item", "↑ / ↓"),
            ("Collapse or go to parent", "←"),
            ("Expand or go to first child", "→"),
            ("First / last item", "Home / End"),
            ("Open", "Enter"),
            ("Open tree menu", "Shift+F10"),
            ("New list", "N"),
            ("New folder", "Shift+N"),
            ("Rename", "F2"),
            ("Move to", "M"),
            ("Share", "Shift+S"),
            ("Delete selected item", "Backspace / Delete"),
        ],
    ),
    (
        "Collection",
        &[
            ("Move selection", "← ↑ ↓ →"),
            ("Next / previous item", "J / K"),
            ("Start / end of row or list", "Home / End"),
            ("First / last item", "⌘Home / ⌘End"),
            ("Open selection", "Enter"),
            ("Open in a streaming service", "O"),
            ("Gatefold index", "/"),
            ("Move up / down", "Alt+↑ / ↓"),
            ("Move to first / last position", "Alt+Shift+↑ / ↓"),
        ],
    ),
    (
        "Editing",
        &[
            ("Add albums", "C"),
            ("Paste links", "⌘V"),
            ("Add open album to a list", "L"),
            ("Submit form", "⌘Enter"),
            ("Revert current field", "Esc"),
            ("Remove from list in Edit", "Backspace"),
            ("Delete album from collection", "⌘Backspace"),
        ],
    ),
    (
        "Trash",
        &[
            ("Restore focused or selected item", "R"),
            ("Review permanent deletion", "Backspace"),
        ],
    ),
    (
        "Map",
        &[
            ("Find a branch", "/ or ⌘F"),
            ("Move between branches", "← ↑ ↓ →"),
            ("Pan", "Shift+arrows"),
            ("Zoom in / out", "+ / −"),
            ("Reset view", "0"),
        ],
    ),
    (
        "Settings",
        &[
            ("Open Settings", "⌘,"),
            ("Select section", "⌘1–6"),
            ("Move focused service", "Alt+↑ / ↓"),
        ],
    ),
];
fn keycap(key: &str) -> Div {
    note(key)
        .text_size(px(11.))
        .font_family(style::MONO)
        .px(px(5.))
        .line_height(px(17.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(style::BORDER_SUBTLE))
        .bg(rgb(style::BG_FIELD))
}
fn shortcut(label: &'static str, key: &str) -> Div {
    let key = if cfg!(target_os = "macos") {
        key.replace("Alt+", "⌥")
            .replace("Shift+", "⇧")
            .replace("Backspace", "⌫")
    } else {
        key.replace('⌘', "Ctrl+")
    };
    div()
        .gap(px(8.))
        .text_size(px(12.))
        .text_color(rgb(style::FG_SECONDARY))
        .flex()
        .items_center()
        .justify_between()
        .child(label)
        .child(keycap(&key).flex_shrink_0())
}

fn lines(title: String, sub: String, key: &str) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(div().truncate().child(marked(title, key)))
        .when(!sub.is_empty(), |d| {
            d.child(
                div()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(rgb(style::FG_SECONDARY))
                    .child(marked(sub, key)),
            )
        })
}

#[cfg(test)]
pub(super) fn palette_frames(
    cx: &mut gpui_kit::TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    shell: &Entity<Workspace>,
) -> anyhow::Result<()> {
    use gpui_kit::test::TestWindowExt as _;
    use std::{io::Write as _, time::Instant};
    cx.update_window(window, |_, w, cx| {
        shell.update(cx, |v, cx| v.open(Dialog::Search, w, cx));
        w.render_frame(cx);
    })?;
    cx.run_until_parked();
    let mut samples = vec![];
    for _ in 0..6 {
        for q in ["s", "se", "sea", "a", "ar", "art", "o", "e", "zzz", "00"] {
            let (prefix, last) = q.split_at(q.len() - 1);
            cx.update_window(window, |_, w, cx| {
                let field = shell.read(cx).palette.input.clone();
                field.update(cx, |v, cx| v.set_value(prefix, w, cx));
                w.render_frame(cx);
            })?;
            let start = Instant::now();
            cx.update_window(window, |_, w, cx| w.press(last, cx))?;
            cx.run_until_parked();
            cx.update_window(window, |_, w, cx| {
                w.render_frame(cx);
                let p = &shell.read(cx).palette;
                assert_eq!(p.query, q);
                assert!(p.local.is_none());
            })?;
            samples.push(start.elapsed());
            cx.run_until_parked();
        }
    }
    cx.update_window(window, |_, w, cx| shell.update(cx, |v, cx| v.close(w, cx)))?;
    samples.sort_unstable();
    writeln!(
        std::io::stdout(),
        "Palette input through GPUI frame p95 {:?} max {:?}",
        samples[56],
        samples.last()
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::demo_window;
    use super::*;
    use gpui_kit::{TestAppContext, test::TestWindowExt as _};
    fn open_search(w: &mut Window, cx: &mut gpui_kit::App) {
        w.render_frame(cx);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-k"
            } else {
                "ctrl-k"
            },
            cx,
        );
        w.render_frame(cx);
    }
    #[gpui_kit::test]
    fn compact_search(cx: &mut TestAppContext) {
        let run = compact(cx);
        assert!(run.is_ok(), "{run:?}");
    }
    fn compact(cx: &mut TestAppContext) -> anyhow::Result<()> {
        let (shell, window, _events) = super::super::tests::demo_window_at(cx, false, 540., 480.)?;
        cx.update_window(window, |_, w, cx| {
            open_search(w, cx);
            w.input(">", cx);
            w.render_frame(cx);
            w.press("up", cx);
            w.render_frame(cx);
            w.render_frame(cx);
            let field = w.find_all("find")[0].bounds();
            let footer = w.find_all("search-hints")[0].bounds();
            assert!(footer.bottom() <= px(480.), "{footer:?}");
            let index = shell.read(cx).palette.cursor;
            let selected = w.find_all(format!("hit-{index}"))[0].bounds();
            assert!(selected.bottom() <= footer.top());
            assert!(selected.top() >= field.bottom());
            assert_eq!(field.size.height, px(40.));
        })?;
        Ok(())
    }
    #[gpui_kit::test]
    fn search_keeps_the_previous_frame_while_typing(cx: &mut TestAppContext) {
        let run = typing(cx);
        assert!(run.is_ok(), "{run:?}");
    }

    fn typing(cx: &mut TestAppContext) -> anyhow::Result<()> {
        let (shell, window, _events) = demo_window(cx, false)?;
        cx.update_window(window, |_, w, cx| open_search(w, cx))?;
        cx.run_until_parked();
        for letter in ["j", "a", "z", "z"] {
            let before = cx.update_window(window, |_, w, cx| {
                w.render_frame(cx);
                let p = &shell.read(cx).palette;
                let frame = (
                    w.find_all("find")[0].bounds(),
                    w.find_all("search-hints")[0].bounds(),
                    p.target(p.cursor).cloned(),
                    p.key.clone(),
                );
                w.input(letter, cx);
                frame
            })?;
            // Draw before giving the background search a chance to finish.
            cx.update_window(window, |_, w, cx| {
                // Simulate the shared-search debounce that the demo normally skips.
                shell.update(cx, |v, cx| {
                    v.palette.remote =
                        Some(cx.background_executor().timer(Duration::from_millis(150)));
                    cx.notify();
                });
                w.render_frame(cx);
                let p = &shell.read(cx).palette;
                assert!(p.local.is_some());
                assert_eq!(w.find_all("find")[0].bounds(), before.0);
                assert_eq!(w.find_all("search-hints")[0].bounds(), before.1);
                assert_eq!(p.target(p.cursor), before.2.as_ref());
                assert_eq!(p.key, before.3);
                assert!(!w.find_all("hit-1").is_empty());
                w.press("enter", cx);
                assert!(shell.read(cx).dialog == Some(Dialog::Search));
            })?;
            cx.run_until_parked();
        }
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            let view = shell.read(cx);
            let p = &view.palette;
            assert!(p.local.is_none());
            assert_eq!(p.key, "jazz");
            assert!(matches!(p.target(p.cursor), Some(Target::Item(id)) if view.catalog.items[id].name == "Jazz"));
            w.input("xyz", cx);
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            let p = &shell.read(cx).palette;
            assert_eq!(
                p.empty_message.as_deref(),
                Some("No results for ‘jazzxyz’.")
            );
            let footer = w.find_all("search-hints")[0].bounds();
            for _ in 0..3 {
                w.press("backspace", cx);
                assert_eq!(w.find_all("search-hints")[0].bounds(), footer);
            }
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            let p = &shell.read(cx).palette;
            assert_eq!(p.key, "jazz");
            assert!(p.empty_message.is_none());
            assert!(!w.find_all("hit-1").is_empty());
        })?;
        Ok(())
    }

    #[gpui_kit::test]
    fn native_search(cx: &mut TestAppContext) {
        let run = exercise(cx);
        assert!(run.is_ok(), "{run:?}");
    }
    #[gpui_kit::test]
    fn inbox_refresh_keeps_active_command(cx: &mut TestAppContext) {
        let run = refresh(cx);
        assert!(run.is_ok(), "{run:?}");
    }
    fn refresh(cx: &mut TestAppContext) -> anyhow::Result<()> {
        let (shell, window, _events) = demo_window(cx, false)?;
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.click("Search", cx);
            w.render_frame(cx);
            w.input(">", cx);
        })?;
        cx.run_until_parked();
        let before = cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            for _ in 0..3 {
                w.press("down", cx);
            }
            let p = &shell.read(cx).palette;
            let command = p.target(p.cursor).cloned();
            shell.update(cx, |v, cx| {
                let mut next = v.library.clone();
                next.inbox = Some(std::sync::Arc::default());
                v.receive(next, cx);
            });
            command
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            let p = &shell.read(cx).palette;
            assert!(before.is_some());
            assert_eq!(p.target(p.cursor), before.as_ref());
        })?;
        Ok(())
    }
    fn check_selection(w: &mut Window, cx: &mut gpui_kit::App) {
        let selection = |w: &Window| {
            w.find_all("search-selection")
                .first()
                .and_then(|item| item.label())
                .map(str::to_owned)
        };
        let before = selection(w);
        w.press("up", cx);
        w.render_frame(cx);
        let last = selection(w);
        assert!(last.is_some() && last != before);
    }
    fn exercise(cx: &mut TestAppContext) -> anyhow::Result<()> {
        let (shell, window, _events) = demo_window(cx, true)?;
        cx.update_window(window, |_, w, cx| {
            open_search(w, cx);
            assert!(shell.read(cx).dialog == Some(Dialog::Search));
            assert_eq!(w.find_all("find")[0].bounds().size.height, px(40.));
            w.input("a", cx);
        })?;
        cx.run_until_parked();
        let total = cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            let p = &shell.read(cx).palette;
            assert!(p.offline && p.shared.is_empty() && p.remote.is_none());
            let n = p.rows.len();
            assert!(n > 10, "{} rows for {:?}", n, p.query);
            check_selection(w, cx);
            assert_eq!(shell.read(cx).palette.cursor, n - 1);
            w.press("down", cx);
            assert_eq!(shell.read(cx).palette.cursor, 1);
            for _ in 0..n {
                let p = &shell.read(cx).palette;
                if let Some(Target::Expand(Group::Albums, count)) = p.target(p.cursor) {
                    let count = *count;
                    w.press("enter", cx);
                    return count;
                }
                w.press("down", cx);
            }
            0
        })?;
        assert!(total > 8);
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            let p = &shell.read(cx).palette;
            assert_eq!(
                p.hits
                    .items
                    .iter()
                    .filter(|(g, _)| *g == Group::Albums)
                    .count(),
                total
            );
            w.press("escape", cx);
            w.render_frame(cx);
            w.click("Search", cx);
            w.render_frame(cx);
            w.input("Hymns", cx);
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.press(
                if cfg!(target_os = "macos") {
                    "cmd-enter"
                } else {
                    "ctrl-enter"
                },
                cx,
            );
            let view = shell.read(cx);
            assert!(view.nav.current.standalone);
            assert!(
                view.dialog.is_none()
                    && view.nav.current.panel
                    && view.nav.current.selection.is_some()
            );
            w.render_frame(cx);
            w.click("Search", cx);
            w.render_frame(cx);
            w.input(">trash", cx);
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            assert_eq!(shell.read(cx).palette.query, ">trash");
            w.render_frame(cx);
            assert!(
                shell
                    .read(cx)
                    .palette
                    .hits
                    .items
                    .iter()
                    .all(|(g, _)| *g == Group::Commands)
            );
            w.press("enter", cx);
            assert_eq!(shell.read(cx).nav.current.id, "trash");
        })?;
        Ok(())
    }
}
