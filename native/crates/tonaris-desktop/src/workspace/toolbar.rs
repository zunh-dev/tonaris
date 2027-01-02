use super::{Dialog, Layout, Workspace, sidebar::hint};
use crate::style::{self, icon};
use gpui_cn::Tooltip;
use gpui_kit::TestSupportExt as _;
use gpui_kit::{Div, FontWeight, MouseButton, Stateful, Window, div, prelude::*, px, rgb};
use tonaris_sync::Status;

pub(super) fn button(id: &'static str) -> Stateful<Div> {
    super::motion::press(plain(id)).hover(|h| {
        h.bg(rgb(style::BG_HOVER))
            .text_color(rgb(style::FG_PRIMARY))
    })
}
pub(super) fn primary(id: &'static str, label: impl Into<String>, enabled: bool) -> Stateful<Div> {
    let label = label.into();
    base_button(id)
        .when(enabled, super::motion::press)
        .aria_label(label.clone())
        .h(px(32.))
        .px(px(16.))
        .font_weight(FontWeight(560.))
        .bg(rgb(style::ACCENT_FILL))
        .text_color(rgb(style::ON_ACCENT))
        .when(enabled, |d| {
            d.hover(|d| d.bg(rgb(style::FG_PRIMARY)))
                .active(|d| d.bg(rgb(style::FOCUS)))
        })
        .when(!enabled, |d| {
            d.tab_stop(false)
                .opacity(0.45)
                .cursor_default()
                .a11y_synthetic_children(|n| n.parent_node().set_disabled())
        })
        .focus_visible(|h| h.border_2().border_color(rgb(style::BORDER_STRONG)))
        .child(label)
}
pub(super) fn destination(id: &'static str, label: &'static str, name: &str) -> Stateful<Div> {
    button(id)
        .aria_label(format!("{label}, {name}"))
        .justify_between()
        .px(px(8.))
        .h(px(32.))
        .w_full()
        .gap(px(12.))
        .border_1()
        .border_color(rgb(style::BORDER_SUBTLE))
        .bg(rgb(style::BG_FIELD))
        .child(super::content::note(label).flex_shrink_0())
        .child(
            super::controls::line()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(name.to_owned())
                        .text_color(rgb(style::FG_PRIMARY)),
                )
                .child(icon("ChevronDown", style::FG_SECONDARY).size(px(14.))),
        )
}
pub(super) fn plain(id: &'static str) -> Stateful<Div> {
    base_button(id).focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
}
fn base_button(id: &'static str) -> Stateful<Div> {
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
}
fn tool(id: &'static str, key: &str, enabled: bool) -> Stateful<Div> {
    plain(id)
        .when(enabled, |d| {
            super::motion::press(d).hover(|h| h.bg(rgb(style::BG_HOVER)))
        })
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

fn separator() -> gpui_kit::Svg {
    icon("ChevronRight", style::FG_TERTIARY).size(px(12.))
}

fn crumb_width(label: &str, current: bool, w: &Window) -> f32 {
    let name = label.replace(['\n', '\r'], " ");
    let mut run = w.text_style().to_run(name.len());
    run.font.family = style::UI.into();
    run.font.weight = if current {
        FontWeight(550.)
    } else {
        FontWeight::NORMAL
    };
    let text = w
        .text_system()
        .shape_line(name.into(), px(13.), &[run], None);
    // Each parent has 8 px of padding, a 12 px chevron and two 4 px gaps.
    f32::from(text.width).ceil() + if current { 8. } else { 28. }
}

// Return whether to show the root separately and where the contiguous tail starts.
fn fit_path(widths: &[f32], room: f32) -> (bool, usize) {
    if widths.len() < 2 || widths.iter().sum::<f32>() <= room {
        return (false, 0);
    }
    let mut start = widths.len() - 1;
    let mut left = room - widths[start] - 48.;
    while start > 1 && widths[start - 1] <= left {
        left -= widths[start - 1];
        start -= 1;
    }
    (start > 1 && widths[0] <= left, start)
}

impl Workspace {
    fn path(&self, w: &Window, cx: &Context<'_, Self>) -> Div {
        let items = self.catalog.path(&self.nav.current.id);
        let Some(current) = items.last() else {
            return div().flex_1();
        };
        let full = items
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(" / ");
        let mut path = div()
            .flex()
            .min_w_0()
            .items_center()
            .text_size(px(13.))
            .gap(px(4.))
            .overflow_hidden();
        let widths: Vec<_> = items
            .iter()
            .map(|p| crumb_width(&p.name, p.id == current.id, w))
            .collect();
        let room = f32::from(self.path_bounds.get().size.width) - 16.;
        let (keep_first, start) = fit_path(&widths, room);
        for (i, parent) in items.iter().take(items.len() - 1).enumerate() {
            if i < start && !(keep_first && i == 0) {
                if i == usize::from(keep_first) && room >= 100. {
                    path = path
                        .child(
                            tool("Show path", "Ellipsis", true)
                                .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Path, w, cx)))
                                .test_support(),
                        )
                        .child(separator());
                }
                continue;
            }
            let target = parent.id.clone();
            path = path
                .child(
                    div()
                        .id(format!("crumb-{target}"))
                        .role(gpui_kit::Role::Button)
                        .aria_label(parent.name.clone())
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .focusable()
                        .tab_stop(true)
                        .rounded(px(5.))
                        .px(px(4.))
                        .cursor_pointer()
                        .text_color(rgb(style::FG_SECONDARY))
                        .hover(|d| {
                            d.bg(rgb(style::BG_HOVER))
                                .text_color(rgb(style::FG_PRIMARY))
                        })
                        .focus_visible(|d| d.border_2().border_color(rgb(style::FOCUS)))
                        .child(parent.name.clone())
                        .on_click(cx.listener(move |v, _, w, cx| v.go(&target, w, cx)))
                        .test_support(),
                )
                .child(separator());
        }
        let location = div()
            .id("path")
            .role(gpui_kit::Role::Button)
            .aria_label(full.clone())
            .focusable()
            .tab_stop(true)
            .rounded(px(5.))
            .px(px(4.))
            .h(px(28.))
            .line_height(px(28.))
            .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
            .hover(|d| d.bg(rgb(style::BG_HOVER)))
            .truncate()
            .font_weight(FontWeight(550.))
            .cursor_pointer()
            .min_w_0()
            .child(current.name.clone())
            .tooltip(move |_, cx| Tooltip::build(full.clone(), cx))
            .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Path, w, cx)))
            .test_support();
        self.path_slot(path.child(location))
    }
    fn path_slot(&self, path: Div) -> Div {
        let bounds = self.path_bounds.clone();
        let drag =
            div()
                .flex_1()
                .min_w(px(8.))
                .h_full()
                .on_mouse_down(MouseButton::Left, |e, w, _| {
                    if e.click_count == 2 {
                        w.titlebar_double_click();
                    } else {
                        w.start_window_move();
                    }
                });
        // Measure the slot after layout so decorations, badges and share labels take their real widths.
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                div()
                    .w_full()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(path)
                    .child(drag),
            )
            .on_children_prepainted(move |children, w, _| {
                if let Some(&next) = children.first()
                    && bounds.replace(next) != next
                {
                    w.on_next_frame(|w, _| w.refresh());
                }
            })
    }

    pub(super) fn can_display(&self) -> bool {
        self.catalog
            .items
            .get(&self.nav.current.id)
            .is_some_and(|i| i.id == "root" || i.kind.is_some() || i.albums())
    }
    fn sync_indicator(&self, wide: bool, layout: &Layout, cx: &Context<'_, Self>) -> Option<Div> {
        let (status, color) = self.activity.indicator(self.status());
        if status == "Live" {
            return None;
        }
        if self.library.demo.is_some() {
            return (layout.sidebar == 0.).then(|| div().child(hint("Demo")));
        }
        let description = format!("Sync status, {status}. Open Activity");
        let tooltip = format!("{status}. Open Activity to review changes.");
        Some(super::anchored_control(
            &self.status_anchor,
            button("Sync status")
                .aria_expanded(self.dialog == Some(Dialog::Activity))
                .aria_label(description)
                .px(px(6.))
                .gap(px(6.))
                .when(wide, |d| {
                    d.child(div().rounded_full().size(px(7.)).bg(rgb(color)))
                        .child(status.clone())
                })
                .when(!wide, |d| {
                    d.child(icon(
                        match status.as_str() {
                            "Offline" | "Reconnecting" => "CloudOff",
                            "Connecting" | "Saving…" => "Activity",
                            _ if status.starts_with("Catching up") => "Activity",
                            _ => "CircleAlert",
                        },
                        color,
                    ))
                })
                .tooltip(move |_, cx| Tooltip::build(tooltip.clone(), cx))
                .on_click(cx.listener(|v, _, w, cx| {
                    v.open(Dialog::Activity, w, cx);
                    v.opener = super::Opener::Status;
                }))
                .test_support(),
        ))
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

    fn mode(&self, w: &mut Window, cx: &mut Context<'_, Self>) -> Div {
        use super::motion;
        const WIDTH: f32 = 48.;
        let t = gpui_kit::base::transition(
            "mode-pill",
            f32::from(self.device.editing),
            motion::slide(motion::duration(motion::MODE, w)),
            w,
            cx,
        );
        let x = px((t * WIDTH).round());
        let resting = x == px(f32::from(self.device.editing) * WIDTH);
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
                base_button(label)
                    .rounded(px(5.))
                    .aria_selected(active)
                    .h(px(24.))
                    .w(px(WIDTH))
                    .child(label)
                    .when(!active, |d| d.hover(|h| h.bg(rgb(style::BG_HOVER))))
                    .when(active && resting, |d| {
                        d.bg(rgb(style::ACCENT_FILL))
                            .text_color(rgb(style::ON_ACCENT))
                    })
                    .focus_visible(move |h| {
                        h.border_2().border_color(rgb(if active {
                            style::BORDER_STRONG
                        } else {
                            style::FOCUS
                        }))
                    })
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if v.device.editing != editing {
                            v.toggle_edit(w, cx);
                        }
                    }))
                    .test_support(),
            );
        }
        if resting {
            return mode;
        }
        // Clip the inverse labels to the moving thumb so text always
        // contrasts with the surface directly behind it.
        let mut labels = div()
            .absolute()
            .left(-x)
            .h_full()
            .flex()
            .text_size(px(12.))
            .font_weight(FontWeight(510.))
            .text_color(rgb(style::ON_ACCENT));
        for label in ["View", "Edit"] {
            labels = labels.child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(WIDTH))
                    .h_full()
                    .items_center()
                    .justify_center()
                    .child(label),
            );
        }
        mode.relative().child(
            div()
                .absolute()
                .left(px(2.) + x)
                .top(px(2.))
                .rounded(px(5.))
                .w(px(WIDTH))
                .h(px(24.))
                .overflow_hidden()
                .bg(rgb(style::ACCENT_FILL))
                .child(labels),
        )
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
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Div {
        let (left, right) = controls(w, cx);
        let wide = width >= 1100.;
        let small = width < 760.;
        let tight = width < 640.;
        let search = Self::search(wide, width, cx);
        let mode = self.field_access()
            && !matches!(
                self.nav.current.id.as_str(),
                "settings" | "approvals" | "admin" | "shared"
            );
        let strip = div()
            .h(px(52.))
            .px(px(12.))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(if small { 2. } else { 6. }))
            .border_b_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .when(cfg!(target_os = "macos") && !w.is_fullscreen(), |d| {
                d.pl(px(82.))
            })
            .children(left)
            .child(
                tool("Toggle sidebar", "PanelLeft", true)
                    .on_click(cx.listener(|v, _, w, cx| v.toggle_sidebar(w, cx)))
                    .test_support(),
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
            .child(self.path(w, cx))
            .when(!tight, |d| d.child(search.test_support()))
            .children(self.sync_indicator(wide, layout, cx))
            .when(!small, |d| d.child(self.badges(cx)))
            .when_some(self.shared_root(), |d, root| {
                d.child(self.owner_label(root, wide))
            })
            .when(mode, |d| d.child(self.mode(w, cx)))
            .when(self.can_display(), |d| {
                d.child(super::anchored_control(
                    &self.display_anchor,
                    tool("Display", "SlidersHorizontal", true)
                        .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Display, w, cx)))
                        .test_support(),
                ))
            });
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
                            .aria_expanded(layout.panel > 0.)
                            .on_click(cx.listener(|v, _, w, cx| v.toggle_panel(w, cx)))
                            .test_support(),
                    )
                },
            )
            .when(small, |d| {
                d.child(
                    tool("More actions", "Ellipsis", true)
                        .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::More, w, cx)))
                        .test_support(),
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
