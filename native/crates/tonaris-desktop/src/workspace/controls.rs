use crate::style;
use gpui_kit::{Div, FontWeight, Stateful, div, prelude::*, px, rgb};

pub(super) fn action(id: impl Into<String>, label: impl Into<String>) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id.into())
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
}
impl Choices {
    const fn options(self) -> (&'static str, &'static [(&'static str, &'static str)]) {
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
        let mut group = segmented().w_full();
        for &(name, key) in options {
            let id = if prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{prefix}-{name}")
            };
            group = group.child(
                segment(id, name, key, key == selected)
                    .on_click(cx.listener(move |v, _, w, cx| choose(v, key, w, cx)))
                    .test_support(),
            );
        }
        column()
            .w_full()
            .flex_shrink_0()
            .gap(px(5.))
            .child(muted(heading))
            .child(group)
    }
}
pub(super) fn segmented() -> Div {
    line()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(7.))
        .border_1()
        .border_color(rgb(style::BORDER_SUBTLE))
}
pub(super) fn segment(id: String, name: &'static str, key: &str, selected: bool) -> Stateful<Div> {
    let glyph = match key {
        "rows" => Some("Rows3"),
        "grid" => Some("LayoutGrid"),
        "gatefold" => Some("GalleryHorizontal"),
        "asc" => Some("ArrowUpNarrowWide"),
        "desc" => Some("ArrowDownWideNarrow"),
        _ => None,
    };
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
        .when(selected, |d| d.bg(rgb(style::BG_SELECTED)))
        .when(!selected, |d| {
            d.hover(|h| {
                h.bg(rgb(style::BG_HOVER))
                    .text_color(rgb(style::FG_PRIMARY))
            })
        })
        .active(|d| d.bg(rgb(style::BG_SELECTED)))
        .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
        .when_some(glyph, |d, g| d.child(style::icon(g, color).size(px(14.))))
        .child(div().min_w_0().truncate().child(name))
}

pub(super) fn checkmark(on: bool) -> Div {
    line()
        .size(px(16.))
        .flex_shrink_0()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(if on {
            style::ACCENT_FILL
        } else {
            style::BORDER_STRONG
        }))
        .bg(rgb(if on {
            style::ACCENT_FILL
        } else {
            style::BG_PANEL
        }))
        .when(on, |d| {
            d.child(style::icon("Check", style::ON_ACCENT).size(px(13.)))
        })
}
