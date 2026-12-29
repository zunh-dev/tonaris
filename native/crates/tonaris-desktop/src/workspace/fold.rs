use super::{
    Dialog, Workspace,
    content::{book, count, note, units, year},
    page::Page,
    toolbar::button,
};
use crate::style::{self, icon};
use gpui_kit::{
    Div, MouseButton, TestSupportExt as _, Window, div, linear_color_stop, linear_gradient,
    prelude::*, px, rgb,
};
use tonaris_sync::core::normalize::search_key;

fn matches(p: &Page, query: &str) -> Vec<usize> {
    let query = query.trim();
    if let Ok(n) = query.parse::<usize>() {
        return n
            .checked_sub(1)
            .filter(|i| *i < p.order.len())
            .into_iter()
            .collect();
    }
    let term = search_key(query);
    p.order
        .iter()
        .enumerate()
        .filter(|(_, id)| {
            p.albums.get(*id).is_some_and(|a| {
                term.is_empty()
                    || search_key(&format!("{} {}", a.title, a.artist_credit)).contains(&term)
            })
        })
        .take(12)
        .map(|(i, _)| i)
        .collect()
}
impl Workspace {
    fn moving(&self, p: &Page) -> Option<usize> {
        let (route, id) = self.move_target.as_ref()?;
        if route != &p.route || p.sort.as_str() != "manual" {
            return None;
        }
        p.order.iter().position(|key| key == id)
    }
    pub(super) fn jump(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(p) = self.page.clone() else { return };
        let text = self.index.read(cx).value();
        if self.dialog == Some(Dialog::Position) {
            let Some(from) = self.moving(&p) else {
                self.close(w, cx);
                return;
            };
            let Some(span) = p.group(from) else { return };
            let Some(pos) = text
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|n| *n > 0 && *n <= span.len())
            else {
                return;
            };
            let to = span.start + pos - 1;
            self.reorder(from, to, from < to, cx);
        } else if let Some(i) = matches(&p, &text).first() {
            self.choose(*i, cx);
        } else {
            return;
        }
        self.close(w, cx);
    }
    pub(super) fn index_form(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let Some(p) = &self.page else { return body };
        if self.dialog == Some(Dialog::Position) {
            let Some(index) = self.moving(p) else {
                return body.child(note("This item is no longer available to move."));
            };
            let Some(span) = p.group(index) else {
                return body;
            };
            return body
                .child(note(format!(
                    "Position {} of {}",
                    index + 1 - span.start,
                    span.len()
                )))
                .child(style::input(&self.index).accessibility_label("Position"))
                .child(
                    button("Move")
                        .child("Move")
                        .on_click(cx.listener(|v, _, w, cx| v.jump(w, cx)))
                        .test_support(),
                );
        }
        body = body.child(style::input(&self.index).accessibility_label("Position or album"));
        let results = matches(p, &self.index.read(cx).value());
        if results.is_empty() {
            return body.child(note("No matches."));
        }
        for i in results {
            let Some(a) = p.albums.get(&p.order[i]) else {
                continue;
            };
            let key = a.id.clone();
            body = body.child(
                div()
                    .id(format!("index-{i}"))
                    .role(gpui_kit::Role::Button)
                    .aria_label(format!("{}, {}", a.title, a.artist_credit))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .rounded_md()
                    .hover(|d| d.bg(rgb(style::BG_HOVER)))
                    .child(note((i + 1).to_string()).w(px(32.)))
                    .child(self.covers.sleeve(a, 32.))
                    .child(
                        div()
                            .truncate()
                            .child(format!("{} · {}", a.title, a.artist_credit)),
                    )
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if let Some(i) = v
                            .page
                            .as_ref()
                            .and_then(|p| p.order.iter().position(|k| *k == key))
                        {
                            v.choose(i, cx);
                        }
                        v.close(w, cx);
                    }))
                    .test_support(),
            );
        }
        body
    }
    fn steps(total: usize, index: usize, cx: &Context<'_, Self>) -> Div {
        let mut controls = div().flex().items_center().gap(px(12.));
        for (label, glyph, to) in [
            ("Previous", "ChevronLeft", (index + total - 1) % total),
            ("Index", "Search", index),
            ("Next", "ChevronRight", (index + 1) % total),
        ] {
            if label == "Index" {
                controls = controls.child(
                    button(label)
                        .gap(px(8.))
                        .px(px(8.))
                        .child(format!("{} / {total}", index + 1))
                        .child(icon(glyph, style::FG_SECONDARY).size(px(13.)))
                        .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Index, w, cx)))
                        .test_support(),
                );
            } else {
                controls = controls.child(
                    button(label)
                        .w(px(32.))
                        .child(icon(
                            glyph,
                            if total > 1 {
                                style::FG_PRIMARY
                            } else {
                                style::FG_DISABLED
                            },
                        ))
                        .when(total > 1, |b| {
                            b.on_click(cx.listener(move |v, _, _, cx| v.choose(to, cx)))
                        })
                        .test_support(),
                );
            }
        }
        controls
    }
    fn selector(&self, p: &Page, left: f32, width: f32, cx: &Context<'_, Self>) -> Div {
        let total = p.order.len();
        let index = self.active_index(p);
        let n = total.min(21).min(count((width - 40.) / 28.)).max(1);
        let size = ((width - 40.) / units(n)).min(46.);
        let first = index.saturating_sub(n / 2).min(total - n);
        let mut strip = div().flex().gap(px(4.)).items_center();
        for i in first..first + n {
            let a = &p.albums[&p.order[i]];
            strip = strip.child(
                div()
                    .id(format!("select-{i}"))
                    .role(gpui_kit::Role::Button)
                    .aria_label(a.title.clone())
                    .aria_selected(i == index)
                    .cursor_pointer()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(if i == index {
                        style::FOCUS
                    } else {
                        style::BG_PANEL
                    }))
                    .p(px(2.))
                    .child(self.covers.sleeve(a, size - 10.))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |v, _, _, cx| {
                            v.scrubbing = true;
                            v.choose(i, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(move |v, _, _, cx| {
                        if v.scrubbing {
                            v.choose(i, cx);
                        }
                    }))
                    .test_support(),
            );
        }
        let controls = Self::steps(total, index, cx);
        let mut dock = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .pb(px(10.))
            .child(strip);
        if total > n {
            let span = width - 60.;
            let scrub = move |x: f32| {
                count(
                    ((x - left - 30.) / span)
                        .clamp(0., 1.)
                        .mul_add(units(total - 1), 0.5),
                )
            };
            dock = dock.child(
                div()
                    .id("scrubber")
                    .w(px(span))
                    .h(px(15.))
                    .relative()
                    .cursor_pointer()
                    .child(
                        div()
                            .absolute()
                            .top(px(7.))
                            .h(px(2.))
                            .w_full()
                            .bg(rgb(style::BORDER_STRONG)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(3.))
                            .left(px(span * units(index) / units(total - 1) - 5.))
                            .rounded_full()
                            .size(px(10.))
                            .bg(rgb(style::ACCENT_FILL)),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |v, e: &gpui_kit::MouseDownEvent, _, cx| {
                            v.scrubbing = true;
                            v.choose(scrub(e.position.x.into()), cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(move |v, e: &gpui_kit::MouseMoveEvent, _, cx| {
                        if v.scrubbing {
                            v.choose(scrub(e.position.x.into()), cx);
                        }
                    }))
                    .test_support(),
            );
        }
        dock.child(controls)
    }
    pub(super) fn fold(
        &self,
        p: &Page,
        width: f32,
        left: f32,
        height: f32,
        cx: &Context<'_, Self>,
    ) -> Div {
        let id = &p.order[self.active_index(p)];
        let a = &p.albums[id];
        let size = (width - 64.).min(height - 354.).clamp(108., 540.);
        let color = self
            .covers
            .image(a, size)
            .map_or(style::BG_PANEL, |(_, color)| color);
        let album = id.clone();
        let mut main = div()
            .flex_1()
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .w_full()
            .px(px(20.))
            .gap(px(6.))
            .child(
                div()
                    .id("active-sleeve")
                    .role(gpui_kit::Role::Button)
                    .aria_label(format!("{}, {}", a.title, a.artist_credit))
                    .aria_active_descendant()
                    .cursor_pointer()
                    .rounded_md()
                    .shadow_lg()
                    .mb(px(10.))
                    .child(self.covers.sleeve(a, size))
                    .on_click(cx.listener(move |v, _, w, cx| v.activate(&album, w, cx)))
                    .test_support(),
            )
            .child(
                book(if width > 580. { 38. } else { 30. })
                    .max_w_full()
                    .child(a.title.clone()),
            )
            .child(
                note(format!("{}   ·   {}", a.artist_credit, year(a)))
                    .truncate()
                    .max_w_full(),
            )
            .child(Self::services(p, id, width < 580., cx));
        if let Some(msg) = &self.message {
            main = main.child(note(msg.clone()));
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .bg(rgb(style::BG_PANEL))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(rgb(color).opacity(0.33), 0.),
                        linear_color_stop(rgb(style::BG_PANEL), 1.),
                    ))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .px(px(20.))
                            .pt(px(10.))
                            .when(p.grouped, |d| {
                                d.child(button("Groups").px(px(10.)).child("Groups").on_click(
                                    cx.listener(|v, _, w, cx| v.open(Dialog::Groups, w, cx)),
                                ))
                            })
                            .child(self.layouts(p, cx)),
                    )
                    .child(main),
            )
            .child(self.selector(p, left, width, cx))
    }
}
