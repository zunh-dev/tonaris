use crate::style;
use gpui_kit::{Div, FontWeight, Stateful, div, prelude::*, px, rgb};

pub(super) fn action(id: impl Into<String>, label: impl Into<String>) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id.into())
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
    div().font_weight(FontWeight(570.)).child(text.into())
}
pub(super) fn muted(text: impl Into<String>) -> Div {
    super::content::note(text.into())
        .text_size(px(12.))
        .line_height(px(17.))
}
