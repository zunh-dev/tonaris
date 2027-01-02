use super::{Dialog, Edge, Workspace};
use crate::{
    navigation::Row,
    style::{self, icon},
};
use gpui_cn::Tooltip;
use gpui_kit::TestSupportExt as _;
use gpui_kit::{
    CursorStyle, Div, FontWeight, KeyDownEvent, MouseButton, Stateful, Window, div, prelude::*, px,
    rgb, svg, uniform_list,
};

pub(super) fn sharing_glyph(badge: crate::navigation::SharingBadge, id: &str) -> impl IntoElement {
    div()
        .id(format!("sharing-{id}"))
        .flex()
        .items_center()
        .gap(px(2.))
        .flex_shrink_0()
        .when(badge.inherited, |d| d.opacity(style::INHERITED_OPACITY))
        .when(badge.people, |d| {
            d.child(icon("Users", style::FG_TERTIARY).size(px(14.)))
        })
        .when(badge.link, |d| {
            d.child(icon("Link2", style::FG_TERTIARY).size(px(14.)))
        })
        .tooltip(move |_, cx| Tooltip::build(badge.label(), cx))
}

impl Workspace {
    pub(super) fn tree_view(&self, width: f32, cx: &Context<'_, Self>) -> Div {
        let list = uniform_list(
            "locations",
            self.rows.len(),
            cx.processor(move |v, range: std::ops::Range<usize>, w, cx| {
                range
                    .map(|index| {
                        v.tree_row(
                            &v.rows[index],
                            width,
                            v.keyboard && v.sidebar.is_focused(w) && v.cursor == index,
                            cx,
                        )
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.tree)
        .flex_1()
        .min_h_0()
        .w_full();
        let brand = self.brand(cx);
        let mut footer = div()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .py(px(8.));
        for id in ["settings", "activity"] {
            footer = footer.child(self.tree_row(
                &Row {
                    id: id.into(),
                    level: 0,
                },
                width,
                false,
                cx,
            ));
        }
        div()
            .flex()
            .flex_col()
            .h_full()
            .flex_shrink_0()
            .w(px(width))
            .bg(rgb(style::BG_APP))
            .border_r_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .child(brand)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .id("location-tree")
                    .role(gpui_kit::Role::Tree)
                    .aria_label("Locations")
                    .track_focus(&self.sidebar)
                    .key_context("Sidebar")
                    .on_key_down(cx.listener(Self::tree_key))
                    .child(list),
            )
            .child(footer)
    }

    fn row_content(
        mut body: Stateful<Div>,
        item: &crate::navigation::Item,
        level: usize,
        expanded: bool,
        cx: &Context<'_, Self>,
    ) -> Stateful<Div> {
        let id = &item.id;
        let symbol = if item.icon == "folder" && expanded {
            "FolderOpen"
        } else {
            &item.icon
        };
        if item.folder() {
            body = body.child(Self::disclosure(item, expanded, cx).test_support());
        } else {
            body = body.pl(px(if level == 0 && item.kind.is_none() {
                8.
            } else {
                20.
            }));
        }
        body = body.child(icon(symbol, item.color)).child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .ml(px(7.))
                .child(item.name.clone()),
        );
        if let Some(badge) = item.sharing {
            body = body.child(
                div()
                    .flex_shrink_0()
                    .mx(px(5.))
                    .child(sharing_glyph(badge, id)),
            );
        }
        if let Some(owner) = &item.owner {
            body = body.child(Self::owner_text(owner));
        }
        body
    }
    fn tree_row(&self, row: &Row, width: f32, focused: bool, cx: &Context<'_, Self>) -> Div {
        let line = div().flex().w_full().h(px(28.)).px(px(8.)).items_center();
        let id = &row.id;
        let Some(item) = self.catalog.items.get(id) else {
            return line
                .pl(px(16.))
                .pt(px(6.))
                .text_color(rgb(style::FG_TERTIARY))
                .text_size(px(11.))
                .font_weight(FontWeight(550.))
                .child(id.trim_start_matches(':').to_owned());
        };
        let expanded = self.nav.expanded.contains(id);
        let selected = self.nav.current.id == *id;
        let active = (self.dialog == Some(Dialog::Tree) && self.row_menu.target == *id)
            || (id == "activity" && self.dialog == Some(Dialog::Activity));
        let anchor = self.row_anchor(id);
        let guides = branches(width, row.level);
        let target = id.clone();
        let mut body = div()
            .id(format!("location-{id}"))
            .role(gpui_kit::Role::TreeItem)
            .aria_label(item.accessible_name())
            .aria_level(row.level + 1)
            .aria_selected(selected)
            .when(item.folder(), |d| d.aria_expanded(expanded))
            .when(id == "activity", |d| d.aria_expanded(active))
            .when(
                focused,
                gpui_kit::StatefulInteractiveElement::aria_active_descendant,
            )
            .when(matches!(id.as_str(), "settings" | "activity"), |d| {
                d.role(gpui_kit::Role::Button)
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
            })
            .flex()
            .items_center()
            .h(px(26.))
            .min_w_0()
            .flex_1()
            .pr(px(8.))
            .rounded(px(5.))
            .cursor_pointer()
            .text_color(rgb(style::FG_SECONDARY))
            .when(active, |d| d.bg(rgb(style::BG_SELECTED)))
            .when(!selected && !active, |d| {
                d.hover(|h| h.bg(rgb(style::BG_HOVER)))
            })
            .when(selected, |d| {
                d.bg(rgb(style::BG_SELECTED))
                    .font_weight(FontWeight(550.))
                    .text_color(rgb(style::FG_PRIMARY))
            })
            .when(focused, |d| d.child(focus_ring()))
            .when(
                self.dialog.is_none()
                    && id == "activity"
                    && self.activity.indicator(self.status()).0 == "Live"
                    && self.recovered.is_empty(),
                |d| d.tooltip(|_, cx| Tooltip::build("Activity · Up to date", cx)),
            )
            .on_click(cx.listener(move |v, _, w, cx| {
                v.keyboard = false;
                v.open_tree_row(&target, w, cx);
            }));
        body = Self::row_content(body, item, row.level, expanded, cx);
        if self.row_editable(id) {
            body = Self::row_trigger(body, item, &anchor, active || focused, cx);
        } else if let Some(count) = item.count {
            body = body.child(Self::row_count(id, count));
        }
        line.child(guides)
            .child(self.tree_actions(body, item, cx).test_support())
            .on_children_prepainted(move |children, _, _| {
                anchor.set(children.last().copied().unwrap_or_default());
            })
    }
    fn row_anchor(&self, id: &str) -> super::Anchor {
        if self.rows.get(self.cursor).is_some_and(|r| r.id == id) {
            self.tree_anchor.clone()
        } else {
            super::Anchor::default()
        }
    }
    fn row_count(id: &str, count: usize) -> Div {
        hint(count.to_string())
            .ml(px(4.))
            .when(matches!(id, "invitations" | "approvals"), |d| {
                d.bg(rgb(style::BG_SELECTED)).rounded_md().px(px(5.))
            })
    }
    fn owner_text(owner: &str) -> Div {
        div()
            .flex_shrink(1.)
            .min_w_0()
            .truncate()
            .text_size(px(12.))
            .text_color(rgb(style::FG_TERTIARY))
            .child(format!(" · {owner}"))
    }
    fn tree_actions(
        &self,
        mut body: Stateful<Div>,
        item: &crate::navigation::Item,
        cx: &Context<'_, Self>,
    ) -> Stateful<Div> {
        let id = &item.id;
        let editable = crate::active_share::root(id) == self.shared_root() && self.field_access();
        if editable && item.kind.is_some() {
            body = body.on_drag(
                super::moves::Drag::tree(id.clone(), item.name.clone()),
                |drag, _, _, cx| cx.new(|_| super::moves::Label(drag.label.clone())),
            );
        }
        if editable && (id == "root" || item.kind.is_some()) {
            let dest = id.clone();
            body = body
                .drag_over::<super::moves::Drag>(|d, _, _, _| d.bg(rgb(style::BG_SELECTED)))
                .on_drop(cx.listener(move |v, drag: &super::moves::Drag, w, cx| {
                    v.tree_drop(&drag.id, &dest, w, cx);
                }));
        }
        body
    }

    fn brand(&self, cx: &Context<'_, Self>) -> Div {
        let name = self.settings.name(&self.library.name).to_owned();
        let demo = self.library.demo.is_some();
        let open = self.dialog == Some(Dialog::Account);
        let logo = div()
            .id("home")
            .role(gpui_kit::Role::Button)
            .aria_label("Open Collection")
            .cursor_pointer()
            .flex()
            .items_center()
            .h(px(44.))
            .gap(px(6.))
            .px(px(8.))
            .font_weight(FontWeight(650.))
            .text_size(px(16.))
            .child(
                svg()
                    .data(include_bytes!("../../assets/chorus.svg"))
                    .w(px(21.))
                    .h(px(17.))
                    .text_color(rgb(style::FG_PRIMARY)),
            )
            .child("Tonaris")
            .on_click(cx.listener(|v, _, w, cx| v.go("root", w, cx)));
        let account = div()
            .id("account")
            .role(gpui_kit::Role::Button)
            .aria_label(format!("Account, {name}"))
            .aria_expanded(open)
            .focusable()
            .tab_stop(true)
            .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
            .flex()
            .min_w_0()
            .h(px(30.))
            .px(px(8.))
            .gap(px(7.))
            .items_center()
            .rounded(px(6.))
            .when(open, |d| d.bg(rgb(style::BG_SELECTED)))
            .when(!open, |d| d.hover(|h| h.bg(rgb(style::BG_HOVER))))
            .text_color(rgb(style::FG_SECONDARY))
            .cursor_pointer()
            .child(
                super::controls::avatar(&name, self.settings.avatar_hue())
                    .size(px(22.))
                    .text_size(px(11.)),
            )
            .child(div().flex_1().min_w_0().truncate().child(name.clone()))
            .when(demo, |d| d.child(hint("Demo")))
            .child(icon("ChevronsUpDown", style::FG_SECONDARY).size(px(14.)))
            .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Account, w, cx)))
            .test_support();
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w_full()
            .px(px(8.))
            .pb(px(10.))
            .child(logo)
            .child(super::anchored_control(
                &self.account_anchor,
                account.w_full(),
            ))
    }
    fn disclosure(
        item: &crate::navigation::Item,
        expanded: bool,
        cx: &Context<'_, Self>,
    ) -> Stateful<Div> {
        let id = &item.id;
        let folder = id.clone();

        div()
            .id(format!("fold-{id}"))
            .role(gpui_kit::Role::Button)
            .aria_label(format!(
                "{} {}",
                if expanded { "Collapse" } else { "Expand" },
                item.name
            ))
            .w(px(20.))
            .flex_shrink_0()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .child(super::motion::Mark::Disclosure(expanded))
            .on_click(cx.listener(move |v, _, w, cx| {
                cx.stop_propagation();
                v.keyboard = false;
                v.sidebar.focus(w, cx);
                v.nav.fold(&folder);
                v.rebuild(false);
                v.cursor = v
                    .rows
                    .iter()
                    .position(|row| row.id == folder)
                    .unwrap_or_default();
                v.save();
                cx.notify();
            }))
    }
    fn open_tree_row(&mut self, id: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        if id == "activity" {
            self.open(Dialog::Activity, w, cx);
            return;
        }
        // Footer actions sit outside the tree. A drawer closes on navigation.
        let layout = self.layout(w.viewport_size().width.into());
        if layout.drawer || layout.sidebar == 0. || id == "settings" {
            self.go(id, w, cx);
        } else if self.catalog.items.contains_key(id) {
            let panel_hidden = self.device.panel_hidden;
            self.navigate_with_focus(
                w,
                cx,
                |nav| nav.open(id.into(), panel_hidden),
                |v| &v.sidebar,
            );
        }
    }

    // Resolve workspace shortcuts first. Unclaimed letters, including J and K,
    // find names without opening them or changing the active page.
    pub(super) fn type_in_tree(&mut self, e: &KeyDownEvent, cx: &mut Context<'_, Self>) -> bool {
        let typed = e.keystroke.key_char.as_deref().unwrap_or(&e.keystroke.key);
        if typed.chars().count() != 1 || typed.trim().is_empty() {
            return false;
        }
        let now = std::time::Instant::now();
        let mut prefix = self
            .tree_prefix
            .take()
            .filter(|(at, _)| now.duration_since(*at) < std::time::Duration::from_millis(700))
            .map_or_else(String::new, |(_, text)| text);
        prefix.push_str(typed);
        self.tree_prefix = Some((now, prefix.clone()));
        if let Some(next) = self.tree_match(&prefix) {
            self.keyboard = true;
            self.cursor = next;
            self.show_cursor();
            cx.notify();
        }
        true
    }

    fn tree_match(&self, prefix: &str) -> Option<usize> {
        use tonaris_sync::core::normalize::latin_key;
        if self.rows.is_empty() {
            return None;
        }
        let mut key = latin_key(prefix);
        let first = key.chars().next()?;
        let cycle = key.chars().all(|c| c == first);
        if cycle {
            key.truncate(first.len_utf8());
        }
        let start = self.cursor + usize::from(cycle);
        (0..self.rows.len())
            .map(|i| (start + i) % self.rows.len())
            .find(|&index| {
                self.catalog
                    .items
                    .get(&self.rows[index].id)
                    .is_some_and(|item| item.search.tier(&key) == Some(0))
            })
    }

    fn tree_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<'_, Self>) {
        if e.keystroke.modifiers.modified() || self.dialog.is_some() {
            return;
        }
        let Some(row) = self.rows.get(self.cursor) else {
            return;
        };
        let id = row.id.clone();
        let Some(item) = self.catalog.items.get(&id) else {
            return;
        };
        let key = e.keystroke.key.as_str();
        let last = self.rows.len().saturating_sub(1);
        let mut next = self.cursor;
        self.keyboard = true;
        match key {
            "home" => next = 0,
            "end" => next = last,
            "up" => {
                next = next.saturating_sub(1);
                if self.rows[next].id.starts_with(':') {
                    next = next.saturating_sub(1);
                }
            }
            "down" => {
                next = (next + 1).min(last);
                if self.rows[next].id.starts_with(':') {
                    next = (next + 1).min(last);
                }
            }
            "left" if self.nav.expanded.contains(&id) && item.folder() => {
                self.nav.fold(&id);
                self.rebuild(false);
                self.save();
            }
            "left" => {
                if let Some(parent) = &item.parent {
                    next = self
                        .rows
                        .iter()
                        .position(|r| r.id == *parent)
                        .unwrap_or_default();
                }
            }
            "right" if item.folder() && !self.nav.expanded.contains(&id) => {
                self.nav.fold(&id);
                self.rebuild(false);
                self.save();
            }
            "right" => {
                if self
                    .rows
                    .get(next + 1)
                    .is_some_and(|child| child.level > row.level)
                {
                    next += 1;
                }
            }
            "enter" => {
                self.open_tree_row(&id, w, cx);
                cx.stop_propagation();
                return;
            }
            _ => return,
        }
        self.tree_prefix = None;
        self.cursor = next.min(self.rows.len().saturating_sub(1));
        self.show_cursor();
        cx.stop_propagation();
        cx.notify();
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(super) fn resize(&mut self, edge: Edge, width: Option<f32>, cx: &mut Context<'_, Self>) {
        match edge {
            Edge::Sidebar => {
                self.device.sidebar_width = width.map(|n| n.round().clamp(200., 360.) as u16);
            }
            Edge::Panel => {
                self.device.panel_width = width.map(|n| n.round().clamp(320., 560.) as u16);
            }
        }
        cx.notify();
    }
    pub(super) fn divider(edge: Edge, width: f32, cx: &Context<'_, Self>) -> Stateful<Div> {
        let sidebar = edge == Edge::Sidebar;
        let label = if sidebar {
            "Resize sidebar"
        } else {
            "Resize panel"
        };
        div()
            .id(label)
            .role(gpui_kit::Role::Splitter)
            .aria_label(label)
            .aria_numeric_value(f64::from(width))
            .tab_stop(true)
            .focusable()
            .cursor(CursorStyle::ResizeLeftRight)
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(8.))
            .when(sidebar, |d| d.left(px(width - 4.)))
            .when(!sidebar, |d| d.right(px(width - 4.)))
            .hover(|h| h.border_l_1().border_color(rgb(style::BORDER_STRONG)))
            .focus_visible(|h| h.bg(rgb(style::FOCUS)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |v, e: &gpui_kit::MouseDownEvent, _, cx| {
                    if e.click_count == 2 {
                        v.drag = None;
                        v.resize(edge, None, cx);
                        v.save();
                    } else {
                        v.drag = Some(edge);
                    }
                    cx.stop_propagation();
                }),
            )
            .on_key_down(cx.listener(move |v, e: &KeyDownEvent, _, cx| {
                if matches!(e.keystroke.key.as_str(), "left" | "right") {
                    v.resize(
                        edge,
                        Some(
                            width
                                + if (e.keystroke.key == "right") == sidebar {
                                    16.
                                } else {
                                    -16.
                                },
                        ),
                        cx,
                    );
                    v.save();
                    cx.stop_propagation();
                }
            }))
    }
}

pub(super) fn hint(label: impl Into<String>) -> Div {
    div()
        .font_family(style::MONO)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(rgb(style::FG_TERTIARY))
        .child(label.into())
}

// Keep the icon, label and menu anchor still as keyboard focus moves.
fn focus_ring() -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(px(5.))
        .border_2()
        .border_color(rgb(style::FOCUS))
}

fn branches(width: f32, level: usize) -> Div {
    let mut guides = div().flex().h_full();
    let mut space = width - 188.;
    for _ in 0..level {
        if space < 12. {
            break;
        }
        guides = guides.child(
            div()
                .w(px(12.))
                .h_full()
                .pl(px(8.))
                .child(div().w(px(1.)).h_full().bg(rgb(style::BORDER_SUBTLE))),
        );
        space -= 12.;
    }
    guides
}
