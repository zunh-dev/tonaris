//! A single layout drives both the tiles and keyboard movement.
use super::{Form, Quick, Workspace, button};
use crate::{
    navigation::Catalog,
    style::{self, icon},
    workspace::{
        Dialog,
        content::heading,
        motion::{self, Origin},
    },
};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::{
    App, Context, Div, Focusable as _, KeyDownEvent, MouseButton, Role, Stateful,
    TestSupportExt as _, Window, div, prelude::*, px, rgb,
};
use std::collections::HashMap;
use tonaris_sync::core::{
    icons::{self, Entry},
    tables::{DRAWINGS, ICON_KINDS, SHELVES},
};
type Key = &'static str;
const COLUMNS: usize = 11;
enum Line {
    Heading(String),
    Tiles(Vec<Key>, bool),
    Browse,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Position {
    row: usize,
    col: usize,
}
#[derive(Default)]
pub(super) struct Chooser {
    guide: Option<&'static Entry>,
    suggestions: Vec<Key>,
    used: HashMap<String, String>,
    lines: Vec<Line>,
    shelf: usize,
    browsing: Option<usize>,
    pointer: Option<Position>,
    cursor: Option<Position>,
    matched: bool,
}
fn shelf_label(i: usize) -> Key {
    SHELVES.get(i).map_or("All icons", |(_, label, _)| *label)
}
fn caption(text: impl Into<String>) -> Div {
    div()
        .truncate()
        .text_size(px(12.))
        .text_color(rgb(style::FG_SECONDARY))
        .child(text.into())
}
impl Chooser {
    pub(super) fn new(f: &Form, c: &Catalog, cx: &App) -> Self {
        let path = c.path(f.destination.as_deref().unwrap_or("root"));
        let mut names: Vec<_> = path.iter().skip(1).map(|p| p.name.as_str()).collect();
        let name = f.title(cx);
        names.push(&name);
        let guide = icons::guide_for(&names);
        let used = path
            .last()
            .into_iter()
            .flat_map(|parent| {
                std::iter::once(*parent)
                    .chain(parent.children.iter().filter_map(|id| c.items.get(id)))
            })
            .filter(|item| {
                item.id != f.key
                    && item.kind.is_some()
                    && item.icon != "folder"
                    && item.icon != "list"
            })
            .map(|item| (item.icon.clone(), item.name.clone()))
            .collect();
        let shelf = SHELVES
            .iter()
            .position(|(id, _, _)| Some(*id) == guide.map(|e| e.shelf))
            .unwrap_or(SHELVES.len());
        let mut this = Self {
            guide,
            used,
            shelf,
            suggestions: icons::suggestions(&names),
            ..Self::default()
        };
        this.search("");
        this
    }
    fn section(&mut self, label: Key, keys: &[Key], full: bool) {
        if keys.is_empty() {
            return;
        }
        if !label.is_empty() {
            self.lines.push(Line::Heading(label.into()));
        }
        let n = if full || keys.len() < COLUMNS {
            keys.len()
        } else {
            (keys.len() / COLUMNS).min(3) * COLUMNS
        };
        self.lines.extend(
            keys[..n]
                .chunks(COLUMNS)
                .map(|set| Line::Tiles(set.to_vec(), false)),
        );
    }
    fn search(&mut self, q: &str) {
        self.lines.clear();
        self.pointer = None;
        self.cursor = None;
        self.browsing = None;
        let found = icons::search(q, self.guide.map(|e| e.shelf));
        self.matched = found.is_some();
        if !q.is_empty() && found.is_none() {
            self.lines
                .push(Line::Heading(format!("Nothing for “{q}”.")));
        }
        let (entry, mut best) = found.as_ref().map_or_else(
            || (self.guide, self.suggestions.clone()),
            |r| (r.entry, r.best.clone()),
        );
        best.sort_by_key(|key| self.used.contains_key(*key));
        if !best.is_empty() {
            self.lines.push(Line::Heading(entry.map_or_else(
                || format!("Matches for “{q}”"),
                |e| format!("Suggested for {}", e.label),
            )));
            self.lines
                .extend(best.chunks(3).map(|s| Line::Tiles(s.to_vec(), true)));
        }
        if let Some(result) = found {
            self.section("Related", &result.related, false);
        } else {
            self.lines.push(Line::Browse);
            if let Some((_, _, keys)) = SHELVES.get(self.shelf) {
                let rest: Vec<_> = keys.iter().copied().filter(|k| !best.contains(k)).collect();
                self.section("", &rest, false);
            } else {
                for (title, keys) in ICON_KINDS {
                    self.section(title, keys, true);
                }
            }
        }
    }
    fn at(&self, p: Position) -> Option<Key> {
        let Line::Tiles(keys, _) = self.lines.get(p.row)? else {
            return None;
        };
        keys.get(p.col).copied()
    }
    fn first(&self) -> Option<Position> {
        self.lines
            .iter()
            .position(|l| matches!(l, Line::Tiles(..)))
            .map(|row| Position { row, col: 0 })
    }
    fn moved(&self, key: &str) -> Option<Position> {
        let Some(p) = self.cursor else {
            return self.first();
        };
        let mut rows = self.lines.iter().enumerate().filter_map(|(i, l)| match l {
            Line::Tiles(keys, big) => Some((i, keys.len(), if *big { 3 } else { COLUMNS })),
            _ => None,
        });
        if key == "home" {
            return self.first();
        }
        if key == "end" {
            return rows
                .next_back()
                .map(|(row, len, _)| Position { row, col: len - 1 });
        }
        let mut prev = None;
        while let Some((row, len, cols)) = rows.next() {
            if row != p.row {
                prev = Some((row, len, cols));
                continue;
            }
            if key == "left" && p.col > 0 {
                return Some(Position {
                    row,
                    col: p.col - 1,
                });
            }
            if key == "right" && p.col + 1 < len {
                return Some(Position {
                    row,
                    col: p.col + 1,
                });
            }
            let next = if matches!(key, "up" | "left") {
                prev
            } else {
                rows.next()
            };
            let Some((row, count, width)) = next else {
                return (key != "up").then_some(p);
            };
            let col = match key {
                "left" => count - 1,
                "right" => 0,
                _ => ((2 * p.col + 1) * width / (2 * cols)).min(count - 1),
            };
            return Some(Position { row, col });
        }
        None
    }
}

impl Workspace {
    pub(super) fn refresh_icons(
        &mut self,
        query: &gpui_kit::Entity<gpui_cn::InputState>,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(f) = &mut self.organize.form
            && f.quick.icons()
            && f.query == *query
        {
            f.chooser.search(query.read(cx).value().trim());
            self.dialog_scroll.scroll_to_top_of_item(0);
            cx.notify();
        }
    }
    fn set_symbol(&mut self, key: Option<Key>, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(f) = &mut self.organize.form else {
            return;
        };
        if f.quick == Quick::Icon {
            let item = serde_json::json!(key);
            let share = f.share_root.clone();
            if f.base["icon"] != item
                && let Some(edit) = super::edit(
                    "container.setIcon",
                    serde_json::json!({"id":f.key,"icon":item}),
                    serde_json::json!({"icon":f.base["icon"]}),
                )
            {
                self.action_for(share.as_deref(), crate::startup::Action::Edit(vec![edit]));
            }
            self.close(w, cx);
        } else {
            f.symbol = key.map(str::to_owned);
            f.quick = Quick::Details;
            f.name.update(cx, |field, cx| field.focus(w, cx));
            self.dialog_scroll = gpui_kit::ScrollHandle::new();
            cx.notify();
        }
    }
    fn browse_icons(&mut self, index: Option<usize>, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(f) = &mut self.organize.form else {
            return;
        };
        if let Some(index) = index {
            f.chooser.shelf = index;
            f.chooser.search(f.query.read(cx).value().trim());
            f.query.update(cx, |field, cx| field.focus(w, cx));
        } else {
            f.chooser.browsing = Some(f.chooser.shelf);
            f.chooser.cursor = None;
            f.chooser.pointer = None;
            self.dialog_focus.focus(w, cx);
        }
        self.dialog_scroll = gpui_kit::ScrollHandle::new();
        cx.notify();
    }
    pub(in crate::workspace) fn picker_key(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.dialog != Some(Dialog::Manage) {
            return;
        }
        let Some(f) = &mut self.organize.form else {
            return;
        };
        let key = e.keystroke.key.as_str();
        if f.quick == Quick::Rename && key == "enter" {
            self.submit_manage(w, cx);
            cx.stop_propagation();
            return;
        }
        if !f.quick.icons() {
            return;
        }
        let picker = &mut f.chooser;
        let field = f.query.read(cx).focus_handle(cx).is_focused(w);
        let current = picker.shelf;
        if let Some(at) = picker.browsing {
            match key {
                "escape" => self.browse_icons(Some(current), w, cx),
                "enter" | "space" if self.dialog_focus.is_focused(w) => {
                    self.browse_icons(Some(at), w, cx);
                }
                _ if !field => {
                    let index = match key {
                        "up" => at.saturating_sub(2),
                        "down" => (at + 2).min(SHELVES.len()),
                        "left" => at.saturating_sub(1),
                        "right" => (at + 1).min(SHELVES.len()),
                        "home" => 0,
                        "end" => SHELVES.len(),
                        _ => return,
                    };
                    picker.browsing = Some(index);
                    self.dialog_focus.focus(w, cx);
                    self.dialog_scroll.scroll_to_item(1 + index / 2);
                }
                _ => return,
            }
        } else if (key == "enter" || key == "space" && !field)
            && (field || self.dialog_focus.is_focused(w))
        {
            if let Some(pos) = picker
                .cursor
                .or_else(|| (field && picker.matched).then(|| picker.first()).flatten())
                && let Some(symbol) = picker.at(pos)
            {
                self.set_symbol(Some(symbol), w, cx);
            }
        } else if field && key == "down"
            || self.dialog_focus.is_focused(w)
                && matches!(key, "up" | "down" | "left" | "right" | "home" | "end")
        {
            picker.cursor = picker.moved(key);
            picker.pointer = None;
            if let Some(p) = picker.cursor {
                self.dialog_focus.focus(w, cx);
                self.dialog_scroll.scroll_to_item(p.row);
            } else {
                f.query.update(cx, |field, cx| field.focus(w, cx));
            }
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn picker_layer(cx: &Context<'_, Self>) -> Div {
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .flex_col()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _, w, cx| v.close(w, cx))),
            )
    }
    fn icon_dialog(
        &self,
        f: &Form,
        panel: Stateful<Div>,
        title: String,
        cx: &Context<'_, Self>,
    ) -> Stateful<Div> {
        panel
            .aria_label(title.clone())
            .w(px(480.))
            .h(px(480.))
            .p(px(19.))
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .child(heading(title).text_size(px(15.)).min_w_0().truncate())
                    .child(
                        button("Close dialog")
                            .size(px(26.))
                            .child(icon("X", style::FG_SECONDARY))
                            .on_click(cx.listener(|v, _, w, cx| v.close(w, cx)))
                            .test_support(),
                    ),
            )
            .child(
                div().flex_shrink_0().child(
                    style::input(&f.query)
                        .id("symbol-query")
                        .prefix(icon("Search", style::FG_TERTIARY))
                        .accessibility_label("Find an icon"),
                ),
            )
            .child(self.icon_results(f, cx))
            .child(Self::legend(f, cx))
    }
    pub(in crate::workspace) fn quick_popup(
        &self,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Option<Div> {
        let size = w.viewport_size();
        let f = self.organize.form.as_ref()?;
        if f.quick == Quick::Details {
            return None;
        }
        let mut layer = Self::picker_layer(cx);
        let progress = if f.quick.icons() {
            motion::enter("icon-picker", motion::DIALOG, w, cx)
        } else {
            1.
        };
        let panel = motion::surface(
            progress,
            Origin::Center,
            if f.quick.icons() { 12. } else { 9. },
        )
        .id("popup")
        .role(Role::Dialog)
        .occlude()
        .track_focus(&self.dialog_focus)
        .key_context("Dialog")
        .a11y_synthetic_children(|n| n.parent_node().set_modal())
        .flex()
        .flex_col()
        .max_w_full()
        .max_h_full();
        let (panel, trap) = if f.quick.icons() {
            let name = f.title(cx);
            let title = if name.is_empty() {
                "Choose an icon".to_owned()
            } else {
                format!("Icon for {name}")
            };
            layer = layer
                .items_center()
                .justify_center()
                .p(px(12.))
                .bg(rgb(style::BG_APP).opacity(0.6 * progress));
            (self.icon_dialog(f, panel, title.clone(), cx), title)
        } else {
            let b = self.row_menu.anchor;
            let width = (f32::from(b.size.width) + 2.).max(200.);
            let left = f32::from(b.left()).clamp(8., (f32::from(size.width) - width - 8.).max(8.));
            let y = (f32::from(b.top()) - 8.).clamp(8., (f32::from(size.height) - 98.).max(8.));
            let panel = panel
                .aria_label("Rename")
                .absolute()
                .top(px(y))
                .left(px(left))
                .w(px(width))
                .p(px(5.))
                .gap(px(5.))
                .child(
                    style::input(&f.name)
                        .id("rename-row")
                        .accessibility_label("Rename"),
                )
                .when_some(f.error.as_ref(), |d, msg| {
                    d.child(super::note(msg.clone()).text_color(rgb(style::DANGER_TEXT)))
                });
            (panel, "Rename".to_owned())
        };
        Some(
            layer.child(
                panel
                    .focus_trap(format!("modal-{trap}"), &self.dialog_focus)
                    .test_support(),
            ),
        )
    }
    fn icon_results(&self, f: &Form, cx: &Context<'_, Self>) -> impl IntoElement {
        let mut body = div()
            .id("icon-results")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.dialog_scroll);
        if let Some(selected) = f.chooser.browsing {
            body = body.child(caption("Browse by genre").flex_shrink_0().mb(px(6.)));
            for row in (0..=SHELVES.len()).step_by(2) {
                let mut line = div().flex().flex_shrink_0().gap(px(4.));
                for index in row..=(row + 1).min(SHELVES.len()) {
                    let label = shelf_label(index);
                    line = line.child(
                        button(label)
                            .h(px(34.))
                            .flex_1()
                            .justify_between()
                            .px(px(10.))
                            .child(label)
                            .when(selected == index, |d| {
                                d.bg(rgb(style::BG_SELECTED))
                                    .text_color(rgb(style::FG_PRIMARY))
                            })
                            .when(f.chooser.shelf == index, |d| {
                                d.child(icon("Check", style::FG_PRIMARY))
                            })
                            .on_click(
                                cx.listener(move |v, _, w, cx| v.browse_icons(Some(index), w, cx)),
                            )
                            .test_support(),
                    );
                }
                body = body.child(line);
            }
            return body;
        }
        for (row, line) in f.chooser.lines.iter().enumerate() {
            let block = match line {
                Line::Heading(text) => caption(text.clone())
                    .mt(px(if row == 0 { 0. } else { 12. }))
                    .mb(px(5.)),
                Line::Browse => {
                    let label = shelf_label(f.chooser.shelf);
                    div()
                        .flex()
                        .mt(px(if row == 0 { 0. } else { 12. }))
                        .mb(px(7.))
                        .child(
                            button("Browse by genre")
                                .px(px(9.))
                                .gap(px(10.))
                                .bg(rgb(style::BG_SELECTED))
                                .aria_label(format!("Browse by genre, {label}"))
                                .text_color(rgb(style::FG_PRIMARY))
                                .child(label)
                                .child(icon("ChevronsUpDown", style::FG_SECONDARY).size(px(14.)))
                                .on_click(cx.listener(|v, _, w, cx| v.browse_icons(None, w, cx)))
                                .test_support(),
                        )
                }
                Line::Tiles(keys, large) => {
                    let mut line = div()
                        .flex()
                        .gap(px(if *large { 4. } else { 2. }))
                        .h(px(if *large { 48. } else { 40. }))
                        .items_center();
                    for (col, &key) in keys.iter().enumerate() {
                        line = line.child(self.tile(f, Position { row, col }, key, *large, cx));
                    }
                    line
                }
            };
            body = body.child(block.flex_shrink_0());
        }
        body
    }

    fn tile(
        &self,
        f: &Form,
        p: Position,
        key: Key,
        large: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let label = DRAWINGS
            .iter()
            .find(|d| d.icon == key)
            .map_or(key, |d| d.label);
        let selected = f.symbol.as_deref() == Some(key);
        let prefix = if large { "suggestion" } else { "icon" };
        let used = f
            .chooser
            .used
            .get(key)
            .map(|name| format!("Used by {name}"));
        let accessible = used
            .as_ref()
            .map_or_else(|| label.to_owned(), |s| format!("{label}, {s}"));
        let mut tile = div()
            .id(format!("{prefix}-{key}"))
            .role(Role::Button)
            .aria_label(accessible)
            .aria_selected(selected)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .w(px(if large { 144. } else { 38. }))
            .h(px(if large { 44. } else { 38. }))
            .rounded(px(6.))
            .when(selected, |d| {
                d.bg(rgb(style::BG_SELECTED))
                    .border_1()
                    .border_color(rgb(style::BORDER_STRONG))
            })
            .when(f.chooser.cursor == Some(p), |d| {
                d.border_2()
                    .border_color(rgb(style::FOCUS))
                    .aria_active_descendant()
            })
            .hover(|d| d.bg(rgb(style::BG_HOVER)))
            .child(icon(key, self.ink(f)).size(px(24.)))
            .on_hover(cx.listener(move |v, on: &bool, _, cx| {
                if let Some(f) = &mut v.organize.form
                    && (*on || f.chooser.pointer == Some(p))
                {
                    f.chooser.pointer = on.then_some(p);
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |v, _, w, cx| v.set_symbol(Some(key), w, cx)));
        if large {
            tile = tile.justify_start().px(px(8.)).gap(px(8.)).child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .text_color(rgb(style::FG_PRIMARY))
                            .child(label),
                    )
                    .when_some(used, |d, s| {
                        d.child(
                            caption(s)
                                .text_size(px(11.))
                                .text_color(rgb(style::FG_TERTIARY)),
                        )
                    }),
            );
        }
        tile.test_support()
    }
    fn legend(f: &Form, cx: &Context<'_, Self>) -> Div {
        let p = &f.chooser;
        let key = p
            .pointer
            .or(p.cursor)
            .and_then(|at| p.at(at))
            .or(f.symbol.as_deref());
        let mut line = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(8.))
            .h(px(52.));
        let hint = DRAWINGS.iter().find(|d| Some(d.icon) == key).map_or_else(
            || {
                caption("Point at an icon to see what it suits.")
                    .text_color(rgb(style::FG_TERTIARY))
            },
            |d| {
                div()
                    .flex()
                    .flex_col()
                    .child(caption(d.label).text_color(rgb(style::FG_PRIMARY)))
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(rgb(style::FG_SECONDARY))
                            .child(d.suits.join(" · ")),
                    )
            },
        );
        line = line.child(hint.flex_1().min_w_0());
        if f.symbol.is_some() {
            line = line.child(
                button("No icon")
                    .px(px(8.))
                    .gap(px(5.))
                    .child(icon(
                        if f.base["kind"] == "folder" {
                            "folder"
                        } else {
                            "list"
                        },
                        style::FG_SECONDARY,
                    ))
                    .child("No icon")
                    .on_click(cx.listener(|v, _, w, cx| v.set_symbol(None, w, cx)))
                    .test_support(),
            );
        }
        line
    }
}
