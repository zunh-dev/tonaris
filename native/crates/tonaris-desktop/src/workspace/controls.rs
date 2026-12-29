use super::motion;
use crate::style;
use gpui_kit::{Div, FontWeight, Stateful, div, prelude::*, px, rgb};

pub(super) fn action(id: impl Into<String>, label: impl Into<String>) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id.into())
        .map(motion::press)
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .h(px(28.))
        .px(px(10.))
        .rounded_md()
        .cursor_pointer()
        .text_size(px(12.))
        .font_weight(FontWeight(540.))
        .bg(rgb(style::BG_SELECTED))
        .text_color(rgb(style::FG_PRIMARY))
        .hover(|d| d.bg(rgb(style::BORDER_SUBTLE)))
        .focusable()
        .tab_stop(true)
        .focus_visible(|d| d.border_2().border_color(rgb(style::FOCUS)))
        .child(label)
}
pub(super) fn line() -> Div {
    div().flex().items_center().gap(px(8.)).min_w_0()
}
pub(super) fn column() -> Div {
    div().flex().flex_col().gap(px(8.)).min_w_0()
}
pub(super) fn block() -> Div {
    column()
        .py(px(14.))
        .border_b_1()
        .border_color(rgb(style::BORDER_SUBTLE))
}
pub(super) fn title(text: impl Into<String>) -> Div {
    div()
        .font_weight(FontWeight(570.))
        .child(style::label(text))
}
pub(super) fn character_count(count: usize, limit: usize) -> String {
    let number = |n: usize| {
        if n < 1000 {
            n.to_string()
        } else {
            format!("{},{:03}", n / 1000, n % 1000)
        }
    };
    format!("{} / {}", number(count), number(limit))
}

pub(super) fn muted(text: impl Into<String>) -> Div {
    super::content::note(text.into())
        .text_size(px(12.))
        .line_height(px(17.))
}

pub(super) fn press(
    id: impl Into<String>,
    label: impl Into<String>,
    cx: &gpui_kit::Context<'_, super::Workspace>,
    run: impl Fn(
        &mut super::Workspace,
        &mut gpui_kit::Window,
        &mut gpui_kit::Context<'_, super::Workspace>,
    ) + 'static,
) -> gpui_kit::base::ObservedElement<Stateful<Div>> {
    use gpui_kit::TestSupportExt as _;
    action(id, label)
        .h(px(32.))
        .on_click(cx.listener(move |v, _, w, cx| {
            run(v, w, cx);
            cx.notify();
        }))
        .test_support()
}
pub(super) fn avatar(name: &str, hue: Option<u64>) -> Div {
    let first = name.trim().chars().next().unwrap_or('?');
    let background = style::avatar_color(name, hue);
    line()
        .size(px(30.))
        .flex_shrink_0()
        .justify_center()
        .rounded_full()
        .bg(background)
        .text_color(rgb(style::FG_PRIMARY))
        .child(first.to_uppercase().collect::<String>())
}

// Keep the live node mounted. AT-SPI announces changes to the node's name
// even when focus stays in a text field or another part of the window.
pub(super) fn announcement(id: &'static str, text: impl Into<String>) -> impl IntoElement {
    use gpui_kit::TestSupportExt as _;
    div()
        .id(id)
        .role(gpui_kit::Role::Status)
        .aria_label(text.into())
        .a11y_synthetic_children(|b| b.parent_node().set_live(gpui_kit::accesskit::Live::Polite))
        .absolute()
        .size(px(1.))
        .test_support()
}

// Display and Preferences use the same order, iconography and hit targets.
#[derive(Clone, Copy)]
pub(super) enum Choices {
    Sort(bool),
    Direction,
    Grouping,
    Layout(bool),
    Links,
    YesNo,
    Release,
}
impl Choices {
    pub(super) const fn options(self) -> (&'static str, &'static [(&'static str, &'static str)]) {
        match self {
            Self::Sort(true) => (
                "Sort",
                &[("Year", "year"), ("Name", "name"), ("Manual", "manual")],
            ),
            Self::Sort(false) => (
                "Sort",
                &[
                    ("Name", "name"),
                    ("Created", "created"),
                    ("Manual", "manual"),
                ],
            ),
            Self::Direction => ("Direction", &[("Ascending", "asc"), ("Descending", "desc")]),
            Self::Grouping => ("Grouping", &[("None", "false"), ("Release type", "true")]),
            Self::Layout(true) => (
                "Layout",
                &[("Rows", "rows"), ("Grid", "grid"), ("Gatefold", "gatefold")],
            ),
            Self::Layout(false) => ("Layout", &[("Rows", "rows"), ("Grid", "grid")]),
            Self::Release => (
                "Release type",
                &[
                    ("Album", "album"),
                    ("EP", "ep"),
                    ("Single", "single"),
                    ("Compilation", "compilation"),
                    ("Unknown", "unclassified"),
                ],
            ),
            Self::YesNo => ("Value", &[("Yes", "yes"), ("No", "no"), ("Clear", "clear")]),
            Self::Links => ("Open links in", &[("Web page", "web"), ("App", "app")]),
        }
    }
    pub(super) fn group(
        self,
        prefix: &str,
        selected: &str,
        cx: &gpui_kit::Context<'_, super::Workspace>,
        choose: impl Fn(
            &mut super::Workspace,
            &'static str,
            &mut gpui_kit::Window,
            &mut gpui_kit::Context<'_, super::Workspace>,
        ) + Copy
        + 'static,
    ) -> Div {
        use gpui_kit::TestSupportExt as _;
        let (heading, options) = self.options();
        let active = options
            .iter()
            .position(|&(_, key)| key == selected)
            .unwrap_or_default();
        let mut group = motion::indicator(segmented(), "choice", active)
            .w_full()
            .id(format!("choices-{prefix}-{heading}"))
            .role(gpui_kit::Role::RadioGroup)
            .aria_label(heading)
            .focusable()
            .tab_stop(true)
            .focus_visible(|h| h.border_color(rgb(style::FOCUS)))
            .on_key_down(cx.listener(move |v, e: &gpui_kit::KeyDownEvent, w, cx| {
                let count = options.len();
                let next = match e.keystroke.key.as_str() {
                    "right" | "down" => (active + 1) % count,
                    "left" | "up" => (active + count - 1) % count,
                    "home" => 0,
                    "end" => count - 1,
                    _ => return,
                };
                cx.stop_propagation();
                choose(v, options[next].1, w, cx);
            }));
        for (i, &(name, key)) in options.iter().enumerate() {
            let id = if matches!(self, Self::YesNo) {
                format!("{prefix}-{i}")
            } else if prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{prefix}-{name}")
            };
            group = group.child(
                segment(id, name, key, key == selected)
                    .when(matches!(self, Self::Release), |item| {
                        item.flex_none()
                            .flex_grow(1.)
                            .flex_shrink_0()
                            .text_size(px(11.))
                    })
                    .role(gpui_kit::Role::RadioButton)
                    .aria_toggled((key == selected).into())
                    .tab_stop(false)
                    .on_click(cx.listener(move |v, _, w, cx| choose(v, key, w, cx)))
                    .test_support(),
            );
        }
        column()
            .w_full()
            .flex_shrink_0()
            .gap(px(5.))
            .when(!matches!(self, Self::YesNo), |d| d.child(muted(heading)))
            .child(group.test_support())
    }
}
pub(super) fn tabs(
    key: &'static str,
    labels: &[&'static str],
    selected: usize,
    cx: &gpui_kit::Context<'_, super::Workspace>,
    choose: impl Fn(&mut super::Workspace, usize, &mut gpui_kit::Context<'_, super::Workspace>)
    + Copy
    + 'static,
) -> Div {
    use gpui_kit::TestSupportExt as _;
    let mut group = motion::indicator(segmented(), key, selected);
    for (index, &label) in labels.iter().enumerate() {
        group = group.child(
            segment(label.into(), label, "", index == selected)
                .flex_none()
                .px(px(10.))
                .on_click(cx.listener(move |view, _, _, cx| {
                    choose(view, index, cx);
                    cx.notify();
                }))
                .test_support(),
        );
    }
    group
}
pub(super) fn segmented() -> Div {
    line()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(7.))
        .border_1()
        .border_color(rgb(style::BORDER_SUBTLE))
}
pub(super) fn choice_icon(key: &str) -> Option<&'static str> {
    match key {
        "rows" => Some("Rows3"),
        "grid" => Some("LayoutGrid"),
        "gatefold" => Some("GalleryHorizontal"),
        "asc" => Some("ArrowUpNarrowWide"),
        "desc" => Some("ArrowDownWideNarrow"),
        _ => None,
    }
}
pub(super) fn segment(id: String, name: &'static str, key: &str, selected: bool) -> Stateful<Div> {
    let glyph = choice_icon(key);
    let color = if selected {
        style::FG_PRIMARY
    } else {
        style::FG_SECONDARY
    };
    div()
        .id(id)
        .role(gpui_kit::Role::Button)
        .aria_label(name)
        .aria_selected(selected)
        .flex()
        .min_w_0()
        .flex_1()
        .items_center()
        .justify_center()
        .h(px(24.))
        .rounded(px(4.))
        .gap(px(5.))
        .text_size(px(12.))
        .font_weight(FontWeight(500.))
        .text_color(rgb(color))
        .cursor_pointer()
        .focusable()
        .tab_stop(true)
        .when(!selected, |d| {
            d.hover(|h| {
                h.bg(rgb(style::BG_HOVER).opacity(0.55))
                    .text_color(rgb(style::FG_PRIMARY))
            })
        })
        .active(|d| d.bg(rgb(style::BG_SELECTED)))
        .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
        .when_some(glyph, |d, g| d.child(style::icon(g, color).size(px(14.))))
        .child(div().min_w_0().truncate().child(name))
}

pub(super) const fn checkmark(on: bool) -> motion::Mark {
    motion::Mark::Check(on)
}

// Reveal just the newly focused group. Let the user scroll away afterwards.
#[derive(Default)]
pub(super) struct Reveal {
    handles: std::cell::RefCell<std::collections::BTreeMap<&'static str, gpui_kit::FocusHandle>>,
    last: std::rc::Rc<std::cell::RefCell<Option<gpui_kit::FocusHandle>>>,
}
impl Reveal {
    pub(super) fn group(
        &self,
        id: &'static str,
        body: impl IntoElement,
        scroll: &gpui_kit::ScrollHandle,
        cx: &gpui_kit::App,
    ) -> impl IntoElement {
        let focus = self
            .handles
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| cx.focus_handle())
            .clone();
        let key = focus.clone();
        let scroll = scroll.clone();
        let last = self.last.clone();
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .min_w_0()
            .child(body)
            .on_children_prepainted(move |children, w, cx| {
                let Some(bounds) = children.first() else {
                    return;
                };
                if !key.contains_focused(w, cx) {
                    return;
                }
                let current = w.focused(cx);
                if current == *last.borrow() {
                    return;
                }
                *last.borrow_mut() = current;
                let frame = scroll.bounds();
                if frame.size.height <= px(0.) {
                    return;
                }
                let dy = if bounds.top() < frame.top() {
                    frame.top() - bounds.top() + px(10.)
                } else if bounds.bottom() > frame.bottom() {
                    frame.bottom() - bounds.bottom() - px(10.)
                } else {
                    return;
                };
                let mut offset = scroll.offset();
                offset.y += dy;
                scroll.set_offset(offset);
                w.on_next_frame(|w, _| w.refresh());
            })
            .id(id)
            .track_focus(&focus)
            .tab_stop(false)
    }
}
