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
