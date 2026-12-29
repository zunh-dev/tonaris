use super::{
    Dialog, Layout, Workspace,
    content::{book, heading, note, recording, release, sort_hint, units},
    controls::{column, line},
    editor::Editor,
    markdown,
    page::Page,
    picker::Picker,
    sidebar::hint,
    toolbar::button,
};
use crate::style::{self, icon};
use gpui_kit::{
    App, Div, FocusHandle, ScrollHandle, TestSupportExt as _, Window, div, prelude::*, px, rgb,
};
use std::collections::{BTreeMap, HashMap};
use tonaris_sync::core::wire::Album;

/// GPUI moves focus on Tab but leaves horizontal scroll offsets unchanged.
#[derive(Default)]
pub(super) struct ScrollingRow {
    pub scroll: ScrollHandle,
    pub targets: Vec<FocusHandle>,
    active: Option<usize>,
}
impl ScrollingRow {
    pub fn prepare(&mut self, count: usize, w: &Window, cx: &App) {
        self.targets
            .resize_with(count, || cx.focus_handle().tab_stop(true));
        let next = self.targets.iter().position(|f| f.is_focused(w));
        if next != self.active
            && let Some(i) = next
            && w.last_input_was_keyboard()
        {
            self.scroll.scroll_to_item(i);
        }
        self.active = next;
    }
}

#[derive(Default)]
pub(super) struct Inspector {
    pub list: Option<super::list::ListPanel>,
    pub checked: std::collections::BTreeSet<String>,
    pub scroll: ScrollHandle,
    pub editor: Option<Editor>,
    pub picker: Option<Picker>,
    pub description: String,
    pub service_album: Option<String>,
    pub fallback: Option<String>,
    pub last: HashMap<String, String>,
    pub reveal: Option<String>,
    pub review: bool,
    gap: Gap,
    decades_hidden: bool,
    pub decades: ScrollingRow,
}

#[derive(Default, Copy, Clone)]
enum Gap {
    #[default]
    Any,
    Artwork,
    Link,
}
#[derive(Default)]
pub(super) struct Stats {
    live: usize,
    no_art: Vec<usize>,
    no_link: Vec<usize>,
    decades: BTreeMap<u64, (usize, usize)>,
    missing: Vec<usize>,
}
impl Stats {
    pub(super) fn decade_count(&self) -> usize {
        self.decades.len()
    }
    fn for_gap(&self, gap: Gap) -> &[usize] {
        match gap {
            Gap::Any => &self.missing,
            Gap::Artwork => &self.no_art,
            Gap::Link => &self.no_link,
        }
    }
    fn adjacent(list: &[usize], at: usize, forward: bool) -> Option<usize> {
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
            if no_art {
                stats.no_art.push(index);
            }
            if no_link {
                stats.no_link.push(index);
            }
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
        if self.catalog.items[&p.route].kind.is_some() && self.field_access() {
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
        Self::gaps(body, p, cx)
    }
    fn gaps(body: Div, p: &Page, cx: &Context<'_, Self>) -> Div {
        let stats = &p.stats;
        let Some(&first) = stats.missing.first() else {
            return body;
        };
        let review = button("Review")
            .px(px(6.))
            .gap(px(4.))
            .child("Review")
            .child(icon("ChevronRight", style::FG_SECONDARY).size(px(14.)))
            .on_click(cx.listener(move |v, _, w, cx| v.start_review(first, Gap::Any, w, cx)))
            .test_support();
        let mut choices = line();
        for (gap, name, key) in [
            (Gap::Artwork, "Artwork", "Image"),
            (Gap::Link, "Link", "Link2"),
        ] {
            let indices = stats.for_gap(gap);
            if let Some(&start) = indices.first() {
                choices = choices.child(
                    button(name)
                        .aria_label(format!("Missing {name}, {}", indices.len()))
                        .px(px(8.))
                        .gap(px(6.))
                        .bg(rgb(style::BG_RAISED))
                        .child(icon(key, style::FG_SECONDARY).size(px(15.)))
                        .child(name)
                        .child(indices.len().to_string())
                        .on_click(cx.listener(move |v, _, w, cx| v.start_review(start, gap, w, cx)))
                        .test_support(),
                );
            }
        }
        body.child(
            column()
                .id("missing-details")
                .border_t_1()
                .border_color(rgb(style::BORDER_SUBTLE))
                .pt(px(8.))
                .child(
                    line()
                        .justify_between()
                        .child("Missing details")
                        .child(review),
                )
                .child(choices)
                .test_support(),
        )
    }
    fn start_review(&mut self, first: usize, gap: Gap, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.finish_list(w, cx) {
            self.open_at(first, w, cx);
            self.inspector.review = true;
            self.inspector.gap = gap;
        }
    }
    fn statistics(&self, mut body: Div, p: &Page, width: f32, cx: &Context<'_, Self>) -> Div {
        if p.albums.is_empty() {
            return body;
        }
        let stats = &p.stats;
        let years = p.years.map_or_else(
            || "—".to_owned(),
            |(a, b)| {
                if a == b {
                    a.to_string()
                } else {
                    format!("{a}–{b}")
                }
            },
        );
        let hidden = self.inspector.decades_hidden;
        let mut summary = button("Decades")
            .h(px(68.))
            .w_full()
            .gap(px(9.))
            .justify_start()
            .aria_label(format!(
                "{} Albums, {} Live, Years {years}. Albums by decade",
                p.albums.len(),
                stats.live
            ))
            .aria_expanded(!hidden);
        for (name, value) in [
            ("Albums", p.albums.len().to_string()),
            ("Live", stats.live.to_string()),
            ("Years", years),
        ] {
            summary = summary.child(
                column()
                    .gap(px(4.))
                    .when(name != "Years", gpui_kit::Styled::flex_1)
                    .child(
                        book(if width < 350. { 21. } else { 26. })
                            .font_weight(gpui_kit::FontWeight::NORMAL)
                            .text_color(rgb(style::FG_PRIMARY))
                            .child(style::label(value)),
                    )
                    .child(note(name).text_size(px(12.))),
            );
        }
        body = body.child(
            div()
                .border_t_1()
                .border_color(rgb(style::BORDER_SUBTLE))
                .child(
                    summary
                        .child(icon(
                            if hidden { "ChevronDown" } else { "ChevronUp" },
                            style::FG_SECONDARY,
                        ))
                        .on_click(cx.listener(|v, _, _, cx| {
                            v.inspector.decades_hidden = !v.inspector.decades_hidden;
                            cx.notify();
                        }))
                        .test_support(),
                ),
        );
        if !hidden && !stats.decades.is_empty() {
            body = body.child(self.chart(stats, cx));
        }
        body
    }
    fn chart(&self, stats: &Stats, cx: &Context<'_, Self>) -> Div {
        let peak = stats.decades.values().map(|(n, _)| *n).max().unwrap_or(1);
        let mut chart = div()
            .id("decade-chart")
            .flex()
            .w_full()
            .h(px(94.))
            .overflow_x_scroll()
            .track_scroll(&self.inspector.decades.scroll);
        for ((&decade, &(n, index)), target) in
            stats.decades.iter().zip(&self.inspector.decades.targets)
        {
            let height = (42. * units(n) / units(peak)).max(1.);
            chart = chart.child(
                div()
                    .id(format!("decade-{decade}"))
                    .role(gpui_kit::Role::Button)
                    .aria_label(format!("Jump to the {decade}s, {n} albums"))
                    .track_focus(target)
                    .tab_stop(true)
                    .flex_1()
                    .min_w(px(48.))
                    .h_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_end()
                    .gap(px(4.))
                    .py(px(4.))
                    .rounded_md()
                    .text_size(px(12.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(style::BG_HOVER)))
                    .focus_visible(|d| d.border_1().border_color(rgb(style::FOCUS)))
                    .child(style::label(n.to_string()))
                    .child(
                        div()
                            .w(px(28.))
                            .h(px(height))
                            .rounded_t(px(4.))
                            .bg(rgb(style::FG_SECONDARY)),
                    )
                    .child(note(format!("{decade}s")))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if v.finish_list(w, cx) {
                            v.reveal_at(index, cx);
                            v.focus.focus(w, cx);
                            v.nav.current.panel = false;
                        }
                    }))
                    .test_support(),
            );
        }
        column()
            .gap(px(2.))
            .text_size(px(12.))
            .child("Albums by decade")
            .child(chart.test_support())
    }
    fn list_details(&self, p: &Page, width: f32, cx: &Context<'_, Self>) -> Div {
        let item = &self.catalog.items[&p.route];
        let mut body = column().p(px(16.)).gap(px(12.)).w_full();
        if let Some(fields) = self.list_fields(p, cx) {
            body = Self::gaps(body.child(fields), p, cx);
        } else {
            let mut title = line().gap(px(12.));
            if self.is_list()
                && p.saved["headerQuiet"] != true
                && let Some(a) = p.header(&p.saved)
            {
                title = title.child(self.covers.sleeve(a, 56.));
            }
            body = body.child(title.child(heading(item.name.clone()).min_w_0()));
            if !p.description.is_empty() {
                body = body.child(Self::description(&p.description, cx));
            }
            if self.device.editing
                && self.field_access()
                && (item.albums() || item.kind.is_some())
                && !self.is_list()
            {
                body = self.list_edit(body, p, cx);
            }
        }
        if item.albums() {
            body = self.statistics(body, p, width, cx);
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
    fn album_header(&self, a: &Album, width: f32) -> Div {
        let field = |key, d| self.activity.field(&a.id, key, d);
        let standalone = self.nav.current.standalone && width > 610.;
        let mut details = div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(px(9.))
            .when(standalone, gpui_kit::Styled::flex_1)
            .child(field(
                "title",
                heading(a.title.clone())
                    .when(standalone, |d| d.text_size(px(24.)).line_height(px(30.))),
            ))
            .child(field("artistCredit", note(a.artist_credit.clone())))
            .children(self.activity.marker(&a.id, false));
        let kind = a
            .release_type
            .as_ref()
            .map_or("Unclassified", |k| release(k.as_str()));
        details = details.child(field("releaseType", pair("Release type", kind.to_owned())));
        if let Some(live) = a.is_live {
            details = details.child(field(
                "isLive",
                pair("Live", if live { "Yes" } else { "No" }.to_owned()),
            ));
        }
        if let Some(original) = a.original_year {
            details = details.child(field(
                "originalYear",
                pair("Original release year", original.to_string()),
            ));
        }
        if let Some(recorded) = recording(a) {
            details = details.child(field("recordingYearStart", pair("Recorded", recorded)));
        }
        if a.original_year.is_some() || a.recording_year_start.is_some() {
            details = details.child(
                note(sort_hint(
                    a.recording_year_start.is_some(),
                    a.is_live == Some(true),
                ))
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(rgb(style::FG_TERTIARY)),
            );
        }
        div()
            .flex()
            .gap(px(if standalone { 24. } else { 9. }))
            .when(!standalone, gpui_kit::Styled::flex_col)
            .child(
                self.covers
                    .sleeve(a, (width - 36.).min(if standalone { 288. } else { 348. })),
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
            .child(self.album_header(a, width));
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
        if self.field_access()
            && let Ok(rows) = self.content_copy().memberships(&a.id)
        {
            body = body.child(section("Lists"));
            if rows.is_empty() {
                body = body.child(note("Unsorted"));
            }
            let mut chips = div().flex().flex_wrap().gap(px(6.));
            for row in &*rows {
                if let Some(item) = row["listId"]
                    .as_str()
                    .and_then(|key| self.scope().items.get(key))
                {
                    let key = self.route_in_scope(&item.id);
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
        if self.field_access() {
            let count = self
                .content_copy()
                .memberships(&a.id)
                .map_or(0, |rows| rows.len());
            let links = p
                .links
                .get(&a.id)
                .into_iter()
                .flatten()
                .map(|l| super::service::label(&l.service));
            body = body.child(Self::album_properties(&a.id, count, links));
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
        let list = p.stats.for_gap(self.inspector.gap);
        let n = if review { list.len() } else { p.all().len() };
        let i = if review {
            list.partition_point(|j| *j < at).min(n.saturating_sub(1))
        } else {
            at
        };
        let mut bar = div().flex().flex_1().items_center().gap(px(4.));
        if n == 0 {
            return bar.child(hint("All reviewed"));
        }
        bar = bar.child(hint(if review {
            format!("{n} missing")
        } else {
            format!("{} / {n}", i + 1)
        }));
        bar = bar.child(div().flex_1());
        let editing = self.field_access() && self.device.editing;
        if editing {
            bar = bar.child(self.album_actions(a, cx));
        }
        for (name, key, next) in [
            ("Previous album", "ChevronLeft", (i + n - 1) % n),
            ("Next album", "ChevronRight", (i + 1) % n),
        ] {
            let target = if review {
                Stats::adjacent(list, at, name == "Next album").unwrap_or(at)
            } else {
                next
            };
            bar = bar.child(
                button(name)
                    .w(px(26.))
                    .when(target == at, |d| {
                        d.opacity(0.35)
                            .tab_stop(false)
                            .cursor_default()
                            .a11y_synthetic_children(|b| b.parent_node().set_disabled())
                    })
                    .tooltip(move |_, cx| gpui_cn::Tooltip::build(name, cx))
                    .child(icon(key, style::FG_SECONDARY))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if target != at && v.finish_editor(w, cx) {
                            v.open_at(target, w, cx);
                            v.inspector.review = review;
                        }
                    }))
                    .test_support(),
            );
        }
        if editing {
            bar = bar.child(self.album_delete(cx));
        }
        bar
    }
    pub(super) fn panel(&self, layout: &Layout, p: &Page, cx: &Context<'_, Self>) -> Div {
        let selected = self
            .panes
            .selection
            .as_ref()
            .and_then(|id| p.albums.get(id));
        let editor = self
            .inspector
            .editor
            .as_ref()
            .or(self.panes.leaving.as_ref());
        let mut panel = div()
            .h_full()
            .w(px(self.panes.panel))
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
            .h(px(48.))
            .text_size(px(14.))
            .px(px(16.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .flex()
            .items_center()
            .gap(px(8.))
            .when(selected.is_none() && self.is_list(), |b| {
                b.child(icon("list", style::FG_SECONDARY))
            })
            .child(if selected.is_some() {
                "Album"
            } else if self.catalog.items[&p.route].albums() {
                "List"
            } else {
                "Details"
            })
            .when(selected.is_none(), |bar| bar.child(div().flex_1()));
        if let Some(a) = selected {
            bar = bar.child(self.stepping(p, a, cx));
        } else if self.is_list() {
            bar = self.list_bar(bar, cx);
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
                    || self.list_details(p, self.panes.panel, cx),
                    |a| self.album_details(a, p, self.panes.panel, cx),
                )
            },
            |e| {
                if e.panel() {
                    self.album_edit_form(e, p, cx)
                } else {
                    e.body(cx)
                        .p(px(16.))
                        .children(e.error.map(|(_, m)| note(m).text_color(rgb(style::DANGER))))
                }
            },
        );
        panel = panel.child(bar).child(
            div()
                .id("inspector")
                .overflow_y_scroll()
                .track_scroll(&self.panes.scroll)
                .flex_1()
                .min_h_0()
                .child(body),
        );
        if let Some(e) = editor.filter(|e| !e.album) {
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
        assert_eq!(super::Stats::adjacent(&stats.missing, 0, true), Some(2));
        assert_eq!(super::Stats::adjacent(&stats.missing, 2, false), Some(4));
        assert_eq!(super::Stats::adjacent(&stats.missing, 3, true), Some(4));
        assert_eq!(super::Stats::adjacent(&[4], 2, true), Some(4));
        assert_eq!(super::Stats::adjacent(&[4], 4, true), Some(4));
    }
}
