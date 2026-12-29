use super::{Dialog, Layout, Workspace, sidebar::hint};
use crate::style::{self, icon};
use gpui_cn::Tooltip;
use gpui_kit::TestSupportExt as _;
use gpui_kit::{Div, FontWeight, MouseButton, Stateful, Window, div, prelude::*, px, rgb};
use tonaris_sync::Status;

pub(super) fn button(id: &'static str) -> Stateful<Div> {
    plain(id).hover(|h| {
        h.bg(rgb(style::BG_HOVER))
            .text_color(rgb(style::FG_PRIMARY))
    })
}
fn plain(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui_kit::Role::Button)
        .aria_label(id)
        .flex()
        .h(px(28.))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .text_size(px(12.))
        .font_weight(FontWeight(510.))
        .cursor_pointer()
        .text_color(rgb(style::FG_SECONDARY))
        .focusable()
        .tab_stop(true)
        .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
}
fn tool(id: &'static str, key: &str, enabled: bool) -> Stateful<Div> {
    button(id)
        .w(px(28.))
        .tooltip(move |_, cx| Tooltip::build(id, cx))
        .when(!enabled, |d| {
            d.cursor_default()
                .tab_stop(false)
                .a11y_synthetic_children(|b| b.parent_node().set_disabled())
        })
        .child(icon(
            key,
            if enabled {
                style::FG_SECONDARY
            } else {
                style::FG_DISABLED
            },
        ))
}

impl Workspace {
    fn path(&self, width: f32, cx: &Context<'_, Self>) -> Div {
        let mut path = div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(4.))
            .overflow_hidden();
        let items = self.catalog.path(&self.nav.current.id);
        let full = items
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(" / ");
        let mut ancestors = items.iter().take(items.len().saturating_sub(1)).peekable();
        if width > 1100. && items.len() <= 4 {
            for parent in ancestors {
                let target = parent.id.clone();
                path = path
                    .child(
                        div()
                            .id(format!("crumb-{target}"))
                            .role(gpui_kit::Role::Button)
                            .aria_label(parent.name.clone())
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .text_color(rgb(style::FG_SECONDARY))
                            .hover(|h| h.text_color(rgb(style::FG_PRIMARY)))
                            .child(parent.name.clone())
                            .on_click(cx.listener(move |v, _, w, cx| v.go(&target, w, cx))),
                    )
                    .child(icon("ChevronRight", style::FG_TERTIARY).size(px(12.)));
            }
        } else if width >= 740. && ancestors.peek().is_some() {
            path = path
                .child(
                    tool("Show path", "Ellipsis", true)
                        .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Path, w, cx))),
                )
                .child(icon("ChevronRight", style::FG_TERTIARY).size(px(12.)));
        }
        if let Some(item) = items.last() {
            path = path.child(
                div()
                    .id("path")
                    .role(gpui_kit::Role::Button)
                    .aria_label(full.clone())
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                    .on_key_down(cx.listener(|v, e: &gpui_kit::KeyDownEvent, w, cx| {
                        if e.keystroke.key == "enter" {
                            v.open(Dialog::Path, w, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .truncate()
                    .font_weight(FontWeight(600.))
                    .cursor_pointer()
                    .min_w_0()
                    .child(item.name.clone())
                    .tooltip(move |_, cx| Tooltip::build(full.clone(), cx))
                    .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Path, w, cx))),
            );
        }
        path
    }

    pub(super) fn status(&self) -> (String, u32) {
        if self.library.demo.is_some() {
            return ("Demo".into(), style::SUCCESS);
        }
        if self.library.offline && self.library.copy.status != Status::Reconnecting {
            return ("Offline".into(), style::WARNING);
        }
        match self.library.copy.status {
            Status::Connecting => ("Connecting".into(), style::INFO),
            Status::CatchingUp(n) => (format!("Catching up · {n}"), style::INFO),
            Status::Live => ("Live".into(), style::SUCCESS),
            Status::Reconnecting => ("Reconnecting".into(), style::WARNING),
            Status::Stopped | Status::SignedOut => ("Offline".into(), style::WARNING),
        }
    }

    fn mode(&self, cx: &Context<'_, Self>) -> Div {
        let mut mode = div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .p(px(2.))
            .rounded(px(7.))
            .bg(rgb(style::BG_RAISED))
            .border_1()
            .border_color(rgb(style::BORDER_SUBTLE));
        for (label, editing) in [("View", false), ("Edit", true)] {
            let active = self.device.editing == editing;
            mode = mode.child(
                plain(label)
                    .aria_selected(active)
                    .h(px(24.))
                    .px(px(11.))
                    .child(label)
                    .when(!active, |d| d.hover(|h| h.bg(rgb(style::BG_HOVER))))
                    .when(active, |d| {
                        d.bg(rgb(style::ACCENT_FILL))
                            .text_color(rgb(style::ON_ACCENT))
                            .hover(|h| {
                                h.bg(rgb(style::ACCENT_FILL))
                                    .text_color(rgb(style::ON_ACCENT))
                            })
                    })
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if v.device.editing != editing {
                            v.toggle_edit(w, cx);
                        }
                    })),
            );
        }
        mode
    }
    fn badges(&self, cx: &Context<'_, Self>) -> Div {
        let mut badges = div().flex().items_center();
        let approvals = self
            .catalog
            .items
            .get("approvals")
            .and_then(|i| i.count)
            .unwrap_or_default();
        for (n, title, key, id) in [
            (approvals, "Pending approvals", "ShieldCheck", "approvals"),
            (
                self.catalog.conflicts,
                "Conflicts",
                "CircleAlert",
                "activity",
            ),
        ] {
            if n > 0 {
                badges = badges.child(
                    button(title)
                        .px(px(5.))
                        .gap(px(4.))
                        .child(icon(key, style::WARNING))
                        .child(n.to_string())
                        .tooltip(move |_, cx| Tooltip::build(title, cx))
                        .on_click(cx.listener(move |v, _, w, cx| v.go(id, w, cx))),
                );
            }
        }
        badges
    }

    pub(super) fn toolbar(
        &self,
        width: f32,
        layout: &Layout,
        w: &Window,
        cx: &Context<'_, Self>,
    ) -> Div {
        let (left, right) = controls(w, cx);
        let wide = width >= 1100.;
        let small = width < 760.;
        let tight = width < 640.;
        let (status, color) = self.activity.indicator(self.status());
        let search = Self::search(wide, width, cx);
        let strip = div()
            .h(px(52.))
            .px(px(12.))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(if small { 2. } else { 6. }))
            .border_b_1()
            .border_color(rgb(if self.device.editing {
                style::FOCUS
            } else {
                style::BORDER_SUBTLE
            }))
            .when(cfg!(target_os = "macos") && !w.is_fullscreen(), |d| {
                d.pl(px(82.))
            })
            .children(left)
            .child(
                tool("Toggle sidebar", "PanelLeft", true)
                    .on_click(cx.listener(|v, _, w, cx| v.toggle_sidebar(w, cx))),
            )
            .when(!small, |d| {
                d.child(
                    tool("Back", "ChevronLeft", !self.nav.back.is_empty())
                        .on_click(cx.listener(|v, _, w, cx| {
                            if !v.nav.back.is_empty() {
                                v.navigate(w, cx, |nav| nav.step(false));
                            }
                        }))
                        .test_support(),
                )
                .child(
                    tool("Forward", "ChevronRight", !self.nav.forward.is_empty())
                        .on_click(cx.listener(|v, _, w, cx| {
                            if !v.nav.forward.is_empty() {
                                v.navigate(w, cx, |nav| nav.step(true));
                            }
                        }))
                        .test_support(),
                )
            })
            .child(self.path(width, cx))
            .child(div().flex_1().min_w(px(8.)).h_full().on_mouse_down(
                MouseButton::Left,
                |e, w, _| {
                    if e.click_count == 2 {
                        w.titlebar_double_click();
                    } else {
                        w.start_window_move();
                    }
                },
            ))
            .when(!tight, |d| d.child(search.test_support()))
            .when(
                !tight || self.library.demo.is_some() && layout.sidebar == 0.,
                |d| {
                    d.child(
                        button("Sync status")
                            .aria_label(format!("Sync status, {status}"))
                            .test_support()
                            .px(px(5.))
                            .gap(px(6.))
                            .child(div().rounded_full().size(px(7.)).bg(rgb(color)))
                            .when(
                                wide || layout.sidebar == 0. && self.library.demo.is_some(),
                                |b| b.child(hint(status.clone())),
                            )
                            .tooltip(move |_, cx| Tooltip::build(status.clone(), cx))
                            .on_click(cx.listener(|v, _, w, cx| v.go("activity", w, cx))),
                    )
                },
            )
            .when(!small, |d| d.child(self.badges(cx)))
            .when_some(self.shared_root(), |d, root| {
                d.child(self.owner_label(root, wide))
            })
            .when(
                self.field_access()
                    && !matches!(
                        self.nav.current.id.as_str(),
                        "settings" | "approvals" | "admin" | "shared"
                    ),
                |d| d.child(self.mode(cx)),
            )
            .child(
                tool("Display", "SlidersHorizontal", true)
                    .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Display, w, cx))),
            );
        self.end_tools(strip, small, layout, cx).children(right)
    }
    fn owner_label(&self, root: &str, wide: bool) -> Div {
        let owner = self
            .catalog
            .items
            .get(&format!("shared/{root}/{root}"))
            .and_then(|i| i.owner.clone())
            .unwrap_or_else(|| "Shared".into());
        let role = if self.field_access() {
            "Can edit"
        } else {
            "View only"
        };
        let label = format!("{owner} · {role}");
        div()
            .max_w(px(if wide { 180. } else { 125. }))
            .child(hint(label).truncate())
    }
    fn end_tools(&self, strip: Div, small: bool, layout: &Layout, cx: &Context<'_, Self>) -> Div {
        strip
            .when(
                self.library.demo.is_none() && self.library.shared(&self.nav.current.id).is_some(),
                |d| {
                    d.child(
                        tool("Copy to my collection", "Copy", true)
                            .on_click(cx.listener(|v, _, w, cx| v.copy_current(w, cx)))
                            .test_support(),
                    )
                },
            )
            .when(
                self.library.demo.is_none()
                    && !self.nav.current.id.starts_with("shared/")
                    && (!self.is_list()
                        || layout.panel == 0.
                        || self.nav.current.selection.is_some())
                    && self
                        .catalog
                        .items
                        .get(&self.nav.current.id)
                        .is_some_and(|i| i.kind.is_some()),
                |d| {
                    d.child(
                        tool("Share", "Users", true)
                            .on_click(cx.listener(|v, _, w, cx| v.share_current(w, cx)))
                            .test_support(),
                    )
                },
            )
            .when(self.can_add() && !small, |d| {
                d.child(
                    tool("Add albums", "Plus", true)
                        .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Add, w, cx))),
                )
            })
            .when(
                !small
                    && !matches!(
                        self.nav.current.id.as_str(),
                        "settings" | "approvals" | "admin"
                    ),
                |d| {
                    d.child(
                        tool("Toggle panel", "PanelRight", true)
                            .on_click(cx.listener(|v, _, w, cx| v.toggle_panel(w, cx)))
                            .test_support(),
                    )
                },
            )
            .when(small, |d| {
                d.child(
                    tool("More actions", "Ellipsis", true)
                        .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::More, w, cx))),
                )
            })
    }
    fn search(wide: bool, width: f32, cx: &Context<'_, Self>) -> Stateful<Div> {
        tool("Search", "Search", true)
            .when(wide, |d| {
                d.w(px(if width >= 1380. { 228. } else { 170. }))
                    .px(px(9.))
                    .gap(px(7.))
                    .border_1()
                    .border_color(rgb(style::BORDER_SUBTLE))
                    .bg(rgb(style::BG_RAISED))
                    .child(div().flex_1().child("Search"))
                    .child(hint(if cfg!(target_os = "macos") {
                        "⌘ K"
                    } else {
                        "Ctrl K"
                    }))
            })
            .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Search, w, cx)))
    }
}

#[cfg(not(target_os = "linux"))]
const fn controls(_: &Window, _: &gpui_kit::App) -> (Option<Div>, Option<Div>) {
    (None, None)
}
#[cfg(target_os = "linux")]
fn controls(w: &Window, cx: &gpui_kit::App) -> (Option<Div>, Option<Div>) {
    use gpui_kit::{Decorations, WindowButton, WindowButtonLayout};
    if !matches!(w.window_decorations(), Decorations::Client { .. }) {
        return (None, None);
    }
    let layout = cx
        .button_layout()
        .unwrap_or_else(WindowButtonLayout::linux_default);
    let allowed = w.window_controls();
    let buttons = |keys: &[Option<WindowButton>]| {
        let mut row = div().flex().flex_shrink_0();
        for key in keys.iter().flatten().copied() {
            let (id, icon) = match key {
                WindowButton::Close => ("Close window", "X"),
                WindowButton::Minimize if allowed.minimize => ("Minimize window", "Minus"),
                WindowButton::Maximize if allowed.maximize => ("Maximize window", "Square"),
                _ => continue,
            };
            row = row.child(tool(id, icon, true).on_click(move |_, w, _| match key {
                WindowButton::Close => w.remove_window(),
                WindowButton::Minimize => w.minimize_window(),
                WindowButton::Maximize => w.zoom_window(),
            }));
        }
        row
    };
    (Some(buttons(&layout.left)), Some(buttons(&layout.right)))
}
