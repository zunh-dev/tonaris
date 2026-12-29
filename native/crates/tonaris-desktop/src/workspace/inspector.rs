use super::{
    Dialog, Layout, Workspace,
    content::{heading, note, release, year},
    editor::Editor,
    markdown,
    page::Page,
    picker::Picker,
    sidebar::hint,
    toolbar::button,
};
use crate::style::{self, icon};
use gpui_kit::{Div, ScrollHandle, TestSupportExt as _, Window, div, prelude::*, px, rgb};
use std::collections::{BTreeMap, HashMap};
use tonaris_sync::core::wire::Album;

#[derive(Default)]
pub(super) struct Inspector {
    pub checked: std::collections::BTreeSet<String>,
    pub scroll: ScrollHandle,
    pub editor: Option<Editor>,
    pub picker: Option<Picker>,
    pub description: String,
    pub fallback: Option<String>,
    pub last: HashMap<String, String>,
    pub reveal: Option<String>,
    pub review: bool,
    decades_hidden: bool,
}

#[derive(Default)]
pub(super) struct Stats {
    live: usize,
    no_art: usize,
    no_link: usize,
    decades: BTreeMap<u64, (usize, usize)>,
    missing: Vec<usize>,
}
impl Stats {
    fn adjacent(&self, at: usize, forward: bool) -> Option<usize> {
        let list = &self.missing;
        if list.is_empty() {
            return None;
        }
        let next = if forward {
            list.partition_point(|i| *i <= at)
        } else {
            list.partition_point(|i| *i < at) + list.len() - 1
        };
        Some(list[next % list.len()])
    }
    pub fn read(p: &Page) -> Self {
        let mut stats = Self::default();
        for (index, id) in p.order.iter().enumerate() {
            let Some(a) = p.albums.get(id) else { continue };
            stats.live += usize::from(a.is_live == Some(true));
            let no_art = a.artwork_url.is_none();
            let no_link = !p.links.contains_key(id);
            stats.no_art += usize::from(no_art);
            stats.no_link += usize::from(no_link);
            if no_art || no_link {
                stats.missing.push(index);
            }
            if let Some(y) = a.recording_year_start.or(a.original_year) {
                stats.decades.entry(y / 10 * 10).or_insert((0, index)).0 += 1;
            }
        }
        stats
    }
}
pub(super) fn section(name: &str) -> Div {
    div()
        .w_full()
        .border_t_1()
        .border_color(rgb(style::BORDER_SUBTLE))
        .mt(px(6.))
        .pt(px(14.))
        .child(note(name).text_size(px(12.)))
}
fn pair(name: &str, value: String) -> Div {
    div()
        .w_full()
        .flex()
        .justify_between()
        .gap(px(8.))
        .child(note(name))
        .child(hint(value))
}
impl Workspace {
    pub(super) fn details(&mut self, text: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        text.clone_into(&mut self.inspector.description);
        self.open(Dialog::Description, w, cx);
    }
    fn description(text: &str, cx: &Context<'_, Self>) -> Div {
        let body = text.to_owned();
        div()
            .w_full()
            .child(markdown::render("inspector-text", text))
            .when(text.chars().count() > 160, |b| {
                b.child(
                    button("Expand description")
                        .child("More")
                        .on_click(cx.listener(move |v, _, w, cx| v.details(&body, w, cx))),
                )
            })
    }
    fn list_edit(&self, mut body: Div, p: &Page, cx: &Context<'_, Self>) -> Div {
        if self.catalog.items[&p.route].kind.is_some() {
            body = body.child(
                button("Edit list details")
                    .bg(rgb(style::BG_SELECTED))
                    .child("Edit name and description")
                    .on_click(cx.listener(|v, _, w, cx| v.start_editor(None, w, cx)))
                    .test_support(),
            );
        }
        if self.catalog.items[&p.route].kind.is_some() && !p.route.starts_with("shared/") {
            body = body.child(
                button("Organize")
                    .child("Color, icon and location…")
                    .on_click(cx.listener(|v, _, w, cx| {
                        v.manage(
                            &v.nav.current.id.clone(),
                            super::organize::Mode::Edit,
                            None,
                            w,
                            cx,
                        );
                    }))
                    .test_support(),
            );
        }
        if !p.gatefold {
            body = body.child(button("Header").child("Edit header").on_click(cx.listener(
                |v, _, _, cx| {
                    if let Some(page) = &v.page {
                        v.header = Some(super::display::Header::new(page));
                        v.scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
                        v.nav.current.panel = false;
                    }
                    cx.notify();
                },
            )));
        }
        let stats = &p.stats;
        body = body
            .child(section("Missing details"))
            .child(pair("Artwork", stats.no_art.to_string()))
            .child(pair("Link", stats.no_link.to_string()));
        if let Some(first) = stats.missing.first() {
            let start = *first;
            body = body.child(
                button("Review")
                    .child("Review")
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.open_at(start, w, cx);
                        v.inspector.review = true;
                    }))
                    .test_support(),
            );
        }
        body
    }
    fn statistics(&self, mut body: Div, p: &Page, cx: &Context<'_, Self>) -> Div {
        let stats = &p.stats;
        body = body
            .child(section("Statistics"))
            .child(pair("Albums", p.albums.len().to_string()))
            .child(pair("Live", stats.live.to_string()));
        if let Some((from, to)) = p.years {
            body = body.child(pair(
                "Years",
                if from == to {
                    from.to_string()
                } else {
                    format!("{from}–{to}")
                },
            ));
        }
        if !stats.decades.is_empty() {
            body = body.child(
                button("Decades")
                    .justify_start()
                    .gap(px(6.))
                    .child(icon(
                        if self.inspector.decades_hidden {
                            "ChevronRight"
                        } else {
                            "ChevronDown"
                        },
                        style::FG_TERTIARY,
                    ))
                    .child("Decades")
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.inspector.decades_hidden = !v.inspector.decades_hidden;
                        cx.notify();
                    })),
            );
            if !self.inspector.decades_hidden {
                let peak = stats.decades.values().map(|(n, _)| *n).max().unwrap_or(1);
                for (decade, &(count, index)) in &stats.decades {
                    let width = super::content::units(count) / super::content::units(peak);
                    body = body.child(
                        div()
                            .id(format!("decade-{decade}"))
                            .cursor_pointer()
                            .flex()
                            .gap(px(12.))
                            .items_center()
                            .h(px(23.))
                            .rounded_md()
                            .hover(|d| d.bg(rgb(style::BG_HOVER)))
                            .child(hint(format!("{decade}s")))
                            .child(
                                div().flex_1().child(
                                    div()
                                        .w(gpui_kit::relative(width))
                                        .rounded_full()
                                        .h(px(5.))
                                        .bg(rgb(style::FG_TERTIARY)),
                                ),
                            )
                            .child(hint(count.to_string()))
                            .on_click(cx.listener(move |v, _, w, cx| {
                                v.reveal_at(index, cx);
                                v.focus.focus(w, cx);
                                v.nav.current.panel = false;
                            }))
                            .test_support(),
                    );
                }
            }
        }
        body
    }
    fn list_details(&self, p: &Page, cx: &Context<'_, Self>) -> Div {
        let item = &self.catalog.items[&p.route];
        let mut body = div()
            .flex()
            .flex_col()
            .p(px(18.))
            .gap(px(10.))
            .w_full()
            .child(heading(item.name.clone()));
        if !p.description.is_empty() {
            body = body.child(Self::description(&p.description, cx));
        }
        if self.device.editing
            && !p.route.starts_with("shared/")
            && (item.albums() || item.kind.is_some())
        {
            body = self.list_edit(body, p, cx);
        }
        if item.albums() {
            body = self.statistics(body, p, cx);
        }
        if let Some(last) = self
            .inspector
            .last
            .get(&p.route)
            .and_then(|id| p.albums.get(id))
        {
            let id = last.id.clone();
            body = body.child(section("Last opened")).child(
                button("Last opened")
                    .h(px(46.))
                    .justify_start()
                    .gap(px(10.))
                    .child(self.covers.sleeve(last, 38.))
                    .child(div().min_w_0().truncate().child(last.title.clone()))
                    .on_click(cx.listener(move |v, _, w, cx| v.activate(&id, w, cx)))
                    .test_support(),
            );
        }
        body
    }
    fn album_header(&self, a: &Album, p: &Page, width: f32) -> Div {
        let owned = !p.route.starts_with("shared/");
        let field = |key, d| {
            if owned {
                self.activity.field(&a.id, key, d)
            } else {
                d
            }
        };
        let standalone = self.nav.current.standalone && width > 610.;
        let mut details = div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(px(9.))
            .flex_1()
            .child(field(
                "title",
                heading(a.title.clone())
                    .when(standalone, |d| d.text_size(px(24.)).line_height(px(30.))),
            ))
            .child(field("artistCredit", note(a.artist_credit.clone())))
            .when(owned, |d| d.children(self.activity.marker(&a.id, false)));
        let kind = a
            .release_type
            .as_ref()
            .map_or("Unclassified", |k| release(k.as_str()));
        details = details.child(field(
            "releaseType",
            pair(
                if a.is_live == Some(true) {
                    "Live"
                } else {
                    "Release"
                },
                kind.to_owned(),
            ),
        ));
        if let Some(original) = a.original_year {
            details = details.child(field(
                "originalYear",
                pair("Original year", original.to_string()),
            ));
        }
        if a.recording_year_start.is_some() {
            details = details.child(field("recordingYearStart", pair("Recorded", year(a))));
        }
        div()
            .flex()
            .gap(px(if standalone { 24. } else { 9. }))
            .when(!standalone, gpui_kit::Styled::flex_col)
            .child(
                self.covers
                    .sleeve(a, (width - 36.).min(if standalone { 288. } else { 230. })),
            )
            .child(details)
    }
    fn album_details(&self, a: &Album, p: &Page, width: f32, cx: &Context<'_, Self>) -> Div {
        let mut body = div()
            .flex()
            .flex_col()
            .p(px(18.))
            .gap(px(9.))
            .w_full()
            .max_w(px(940.))
            .child(self.album_header(a, p, width));
        if self.device.editing && !p.route.starts_with("shared/") {
            body = body.child(
                button("Edit album")
                    .bg(rgb(style::BG_SELECTED))
                    .child("Edit album")
                    .on_click(cx.listener(|v, _, w, cx| v.start_editor(None, w, cx)))
                    .test_support(),
            );
            body = body.child(
                button("Delete album from collection")
                    .child("Delete album from collection…")
                    .on_click(cx.listener(|v, _, w, cx| v.ask_album(w, cx)))
                    .test_support(),
            );
            if a.artwork_url.is_some() {
                let id = a.id.clone();
                body = body.child(
                    button("Use as list header")
                        .child("Use as list header")
                        .on_click(cx.listener(move |v, _, _, _| {
                            if let Some(p) = &v.page {
                                v.submit(p.update(
                                    serde_json::json!({"headerAlbumId":id,"headerQuiet":null}),
                                ));
                            }
                        })),
                );
            }
        }
        if let Some(text) = a.description.as_ref().and_then(Option::as_ref) {
            body = body.child(self.activity.field(
                &a.id,
                "description",
                Self::description(text, cx),
            ));
        }
        body = body
            .child(section("Links"))
            .child(Self::service_list(p, &a.id, cx));
        body = self.album_fields(body, &a.id, cx);
        if !p.route.starts_with("shared/")
            && let Ok(rows) = self.library.copy.memberships(&a.id)
        {
            body = body.child(section("Lists"));
            if rows.is_empty() {
                body = body.child(note("Unsorted"));
            }
            let mut chips = div().flex().flex_wrap().gap(px(6.));
            for row in &*rows {
                if let Some(item) = row["listId"]
                    .as_str()
                    .and_then(|key| self.catalog.items.get(key))
                {
                    let key = item.id.clone();
                    chips = chips.child(
                        div()
                            .id(format!("chip-{key}"))
                            .cursor_pointer()
                            .max_w_full()
                            .rounded_md()
                            .px(px(8.))
                            .py(px(4.))
                            .bg(rgb(style::BG_SELECTED))
                            .text_size(px(12.))
                            .truncate()
                            .child(item.name.clone())
                            .on_click(cx.listener(move |v, _, w, cx| v.go(&key, w, cx))),
                    );
                }
            }
            body = body.child(chips);
        }
        body
    }
    fn reveal_at(&mut self, at: usize, cx: &mut Context<'_, Self>) -> Option<String> {
        let p = self.page.as_ref()?;
        let id = p.all().get(at)?.clone();
        if let Some(position) = p.order.iter().position(|key| key == &id) {
            self.choose(position, cx);
        } else {
            self.collapsed
                .remove(tonaris_sync::core::order::group(p.albums.get(&id)?));
            self.inspector.reveal = Some(id.clone());
            self.refresh_page(cx);
        }
        Some(id)
    }
    fn open_at(&mut self, at: usize, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(id) = self.reveal_at(at, cx) else {
            return;
        };
        self.activate(&id, w, cx);
    }
    fn stepping(&self, p: &Page, a: &Album, cx: &Context<'_, Self>) -> Div {
        let at = p
            .all()
            .iter()
            .position(|id| id == &a.id)
            .unwrap_or_default();
        let review = self.inspector.review;
        let list = &p.stats.missing;
        let n = if review { list.len() } else { p.all().len() };
        let i = if review {
            list.partition_point(|j| *j < at).min(n.saturating_sub(1))
        } else {
            at
        };
        let mut bar = div().flex().items_center().gap(px(4.));
        if n == 0 {
            return bar.child(hint("All reviewed"));
        }
        bar = bar.child(hint(if review {
            format!("{n} missing")
        } else {
            format!("{} / {n}", i + 1)
        }));
        for (name, key, next) in [
            ("Previous album", "ChevronLeft", (i + n - 1) % n),
            ("Next album", "ChevronRight", (i + 1) % n),
        ] {
            let target = if review {
                p.stats.adjacent(at, name == "Next album").unwrap_or(at)
            } else {
                next
            };
            bar = bar.child(
                button(name)
                    .w(px(25.))
                    .child(icon(key, style::FG_SECONDARY))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if v.finish_editor(w, cx) {
                            v.open_at(target, w, cx);
                            v.inspector.review = review;
                        }
                    }))
                    .test_support(),
            );
        }
        bar
    }
    pub(super) fn panel(&self, layout: &Layout, p: &Page, cx: &Context<'_, Self>) -> Div {
        let selected = self
            .nav
            .current
            .selection
            .as_ref()
            .and_then(|id| p.albums.get(id));
        let editor = self.inspector.editor.as_ref();
        let mut panel = div()
            .h_full()
            .w(px(layout.panel))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .bg(rgb(style::BG_PANEL))
            .when(layout.overlay, |d| {
                d.absolute().top_0().right_0().occlude().shadow_lg()
            });
        let mut bar = div()
            .h(px(44.))
            .px(px(16.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(if selected.is_some() {
                "Album"
            } else if self.catalog.items[&p.route].albums() {
                "List"
            } else {
                "Details"
            })
            .child(div().flex_1());
        if let Some(a) = selected {
            bar = bar.child(self.stepping(p, a, cx));
        }
        if layout.overlay || selected.is_some() || !self.catalog.items[&p.route].albums() {
            bar = bar.child(
                button("Close panel")
                    .w(px(28.))
                    .child(icon("X", style::FG_SECONDARY))
                    .on_click(cx.listener(|v, _, w, cx| v.toggle_panel(w, cx)))
                    .test_support(),
            );
        }
        let body = editor.map_or_else(
            || {
                selected.map_or_else(
                    || self.list_details(p, cx),
                    |a| self.album_details(a, p, layout.panel, cx),
                )
            },
            |e| self.edit_form(e, cx).p(px(16.)),
        );
        panel = panel.child(bar).child(
            div()
                .id("inspector")
                .overflow_y_scroll()
                .track_scroll(&self.inspector.scroll)
                .flex_1()
                .min_h_0()
                .child(body),
        );
        if let Some(e) = editor {
            panel = panel.child(Self::editor_actions(e, cx));
        }
        panel
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn review_after_repair() {
        let stats = super::Stats {
            missing: vec![2, 4],
            ..Default::default()
        };
        assert_eq!(stats.adjacent(0, true), Some(2));
        assert_eq!(stats.adjacent(2, false), Some(4));
        assert_eq!(stats.adjacent(3, true), Some(4));
    }
}
