use super::{Dialog, Layout, Workspace, page::Page, sidebar::hint, toolbar::button};
use crate::style::{self, icon};
use gpui_kit::{
    Div, FontWeight, ObjectFit, TestSupportExt as _, div, img, linear_color_stop, linear_gradient,
    prelude::*, px, rgb,
};
use tonaris_sync::core::{order, wire::Album};

pub(super) use super::markdown::plain;
pub(super) fn heading(text: impl Into<String>) -> Div {
    div()
        .text_size(px(16.))
        .line_height(px(22.))
        .font_weight(FontWeight(620.))
        .child(style::label(text))
}
pub(super) fn note(text: impl Into<String>) -> Div {
    div()
        .text_color(rgb(style::FG_SECONDARY))
        .child(style::label(text))
}

impl Workspace {
    fn destination(
        &self,
        body: Div,
        item: &crate::navigation::Item,
        cx: &Context<'_, Self>,
    ) -> Div {
        match item.id.as_str() {
            "activity" => self.activity_page(body, cx),
            "history" => self.history_page(body, cx),

            "people" | "invitations" | "shared" if self.library.demo.is_none() => {
                if self.dialog == Some(Dialog::Sharing) {
                    body
                } else {
                    self.sharing_body(body, cx)
                }
            }
            "shared" if self.library.offline => body.child(note("Reconnect to see shared lists.")),
            "shared" if self.library.inbox.is_none() => body.child(note("Checking shared access…")),
            "shared" if item.children.is_empty() => body.child(note("No shared folders or lists.")),
            "root" if item.children.is_empty() => {
                body.child(note("Your folders and lists appear here."))
            }
            _ => body,
        }
    }
}

// Each section has fixed geometry. Skip all rows outside the viewport except
// one on either side, retaining the full extent for scrolling and history.
pub(super) struct Band {
    pub top: f32,
    pub height: f32,
    pub range: std::ops::Range<usize>,
}
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) const fn count(n: f32) -> usize {
    n.max(0.).floor() as usize
}
#[allow(clippy::cast_precision_loss)]
pub(super) const fn units(n: usize) -> f32 {
    n as f32
}

pub(super) fn book(size: f32) -> Div {
    div()
        .font_family(if cfg!(target_os = "macos") {
            "Iowan Old Style"
        } else {
            "DejaVu Serif"
        })
        .text_size(px(size))
        .line_height(px(size * 1.12))
        .truncate()
}
pub(super) fn release(k: &str) -> &'static str {
    match k {
        "album" => "Album",
        "single" => "Single",
        "ep" => "EP",
        "compilation" => "Compilation",
        "live" => "Live",
        _ => "Unclassified",
    }
}
fn release_badge(a: &Album) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(kind) = a.release_type.as_ref() {
        match kind.as_str() {
            "single" => parts.push("SINGLE"),
            "ep" => parts.push("EP"),
            "compilation" => parts.push("COMPILATION"),
            _ => {}
        }
    }
    if a.is_live == Some(true) {
        parts.push("LIVE");
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}
pub(super) const fn sort_hint(recorded: bool, live: bool) -> &'static str {
    if recorded {
        "Sorts by its recording year."
    } else if live {
        "Sorts by its release year, as the recording year is unknown."
    } else {
        "Sorts by its original release year."
    }
}

pub(super) fn recording(a: &Album) -> Option<String> {
    let y = a.recording_year_start?;
    Some(
        a.recording_year_end
            .filter(|e| *e != y)
            .map_or_else(|| y.to_string(), |end| format!("{y}–{end}")),
    )
}
pub(super) fn year(a: &Album) -> String {
    if let Some(recorded) = recording(a) {
        return format!("rec. {recorded}");
    }
    match a.original_year {
        Some(y) if a.is_live == Some(true) => format!("rel. {y}"),
        Some(y) => y.to_string(),
        None => String::new(),
    }
}
impl Workspace {
    fn panorama(&self, p: &Page, width: f32, height: f32) -> Div {
        let item = &self.catalog.items[&p.route];
        let mut banner = div()
            .relative()
            .flex()
            .flex_col()
            .justify_end()
            .overflow_hidden()
            .h(px(height))
            .px(px(20.))
            .pb(px(15.))
            .gap(px(5.))
            .w_full()
            .flex_shrink_0()
            .bg(rgb(style::BG_APP));
        let choice = self.header_preview(p);
        if let Some((source, color)) = p.header(choice).and_then(|a| self.covers.image(a, width)) {
            banner = banner.bg(rgb(color));
            if choice["headerQuiet"] != true {
                let focus = f32::from(
                    choice["headerPosition"]
                        .as_u64()
                        .and_then(|v| u8::try_from(v).ok())
                        .unwrap_or(50),
                ) / 100.;
                banner = banner.child(
                    img(source)
                        .absolute()
                        .top(px((height - width) * focus))
                        .left_0()
                        .size(px(width))
                        .object_fit(ObjectFit::Cover),
                );
            }
            banner = banner.child(div().absolute().inset_0().bg(linear_gradient(
                90.,
                linear_color_stop(rgb(style::BG_APP).opacity(0.91), 0.),
                linear_color_stop(rgb(style::BG_APP).opacity(0.65), 1.),
            )));
        }
        let n = p.albums.len();
        let mut details = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .text_size(px(12.))
            .child(format!("{n} {}", if n == 1 { "album" } else { "albums" }));
        if let Some((first, last)) = p.years
            && first < last
        {
            details = details.child(format!("{first}–{last}"));
        }
        banner
            .child(book(if height <= 96. { 34. } else { 42. }).child(item.name.clone()))
            .child(details)
    }
    fn creation_tools(cx: &Context<'_, Self>) -> Div {
        let mut tools = div().flex().gap(px(4.));
        for (folder, title) in [(false, "New list"), (true, "New folder")] {
            tools = tools.child(
                button(title)
                    .px(px(6.))
                    .child(title)
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.new_container(folder, &v.nav.current.id.clone(), w, cx);
                    }))
                    .test_support(),
            );
        }
        tools
    }
    fn strip(&self, p: &Page, cx: &Context<'_, Self>) -> Div {
        let label = match p.sort.as_str() {
            "manual" => "Manual",
            "name" => "Name",
            "created" => "Created",
            _ => "Year",
        };
        let mut row = div()
            .flex()
            .h(px(54.))
            .flex_shrink_0()
            .items_center()
            .px(px(20.))
            .gap(px(8.))
            .child(super::anchored_control(
                &self.sort_anchor,
                button("Sort")
                    .px(px(6.))
                    .gap(px(6.))
                    .child(icon(
                        if p.sort.as_str() == "manual" {
                            "MoveVertical"
                        } else if p.dir.as_str() == "asc" {
                            "ArrowUpNarrowWide"
                        } else {
                            "ArrowDownWideNarrow"
                        },
                        style::FG_SECONDARY,
                    ))
                    .child(label)
                    .child(icon("ChevronDown", style::FG_TERTIARY).size(px(11.)))
                    .on_click(cx.listener(|v, _, w, cx| {
                        v.open(Dialog::Display, w, cx);
                        v.opener = super::Opener::Sort;
                    }))
                    .test_support(),
            ));
        if self.device.editing && p.route != "root" && !self.is_list() {
            row = row.child(
                button("Edit header")
                    .px(px(6.))
                    .child("Edit header")
                    .on_click(cx.listener(|v, _, _, cx| {
                        if v.header.is_none() {
                            v.header = v.page.as_deref().map(super::display::Header::new);
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        if (p.route == "root" || self.catalog.items[&p.route].folder()) && self.field_access() {
            row = row.child(Self::creation_tools(cx));
        }
        if let Some(msg) = &self.message {
            row = row.child(note(msg.clone()).text_size(px(11.)).min_w_0().truncate());
        }
        row.child(div().flex_1()).child(self.layouts(p, cx))
    }
    pub(super) fn group_heading(
        &self,
        name: &'static str,
        n: usize,
        cx: &Context<'_, Self>,
    ) -> Div {
        let collapsed = self.collapsed.contains(name);
        div()
            .w_full()
            .h(px(28.))
            .flex_shrink_0()
            .bg(rgb(style::BG_PANEL))
            .child(
                div()
                    .id(format!("group-{name}"))
                    .role(gpui_kit::Role::Button)
                    .aria_label(name.to_owned())
                    .aria_expanded(!collapsed)
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|d| d.border_1().border_color(rgb(style::FOCUS)))
                    .flex()
                    .size_full()
                    .gap(px(6.))
                    .items_center()
                    .px(px(20.))
                    .child(
                        icon(
                            if collapsed {
                                "ChevronRight"
                            } else {
                                "ChevronDown"
                            },
                            style::FG_TERTIARY,
                        )
                        .size(px(12.)),
                    )
                    .child(release(name))
                    .child(hint(n.to_string()))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if !v.collapsed.remove(name) {
                            v.collapsed.insert(name);
                        }
                        v.refresh_page(cx);
                        cx.notify();
                    }))
                    .test_support(),
            )
    }
    fn empty(&self, p: &Page, cx: &Context<'_, Self>) -> Div {
        let item = &self.catalog.items[&p.route];
        let mut body = div()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .items_start();
        if item.id.starts_with("shared/") && !self.field_access() {
            return body.child(note(if self.library.demo.is_some() {
                "This shared view is empty."
            } else {
                "Shared with you"
            }));
        }
        if item.albums() {
            body = body
                .child(note(if item.id == "unsorted" {
                    "Albums outside your lists appear here."
                } else {
                    "No albums yet."
                }))
                .child(
                    button("Add here")
                        .px(px(10.))
                        .bg(rgb(style::BG_SELECTED))
                        .child("Add albums")
                        .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Add, w, cx))),
                );
        } else {
            body = body.child(note("Your folders and lists appear here."));
        }
        body
    }
    fn preface(&self, p: &Page, available: f32, header: f32, cx: &Context<'_, Self>) -> (Div, f32) {
        let mut top = div().w_full().flex().flex_col().flex_shrink_0();
        let mut height = header + 54.;
        top = top
            .child(if p.route == "root" {
                heading("Collection").pt(px(20.)).px(px(20.)).h(px(header))
            } else {
                self.panorama(p, available, header)
            })
            .child(self.strip(p, cx));
        if let Some(h) = &self.header {
            height += 142.;
            top = top.child(self.editor(p, h, available, cx));
        }
        if let Some(first) = p.description.lines().next() {
            height += 34.;
            top = top.child(
                div()
                    .flex()
                    .px(px(20.))
                    .gap(px(12.))
                    .items_center()
                    .pb(px(6.))
                    .h(px(34.))
                    .child(note(plain(first)).truncate().flex_1().min_w_0())
                    .child(
                        button("More description")
                            .child("More")
                            .on_click(cx.listener(|v, _, w, cx| {
                                if let Some(p) = &v.page {
                                    v.inspector.description.clone_from(&p.description);
                                }
                                v.open(Dialog::Description, w, cx);
                            })),
                    ),
            );
        }
        (top.h(px(height)), height)
    }
    fn location(&self, item: &crate::navigation::Item, cx: &Context<'_, Self>) -> Div {
        let mut body = div()
            .flex()
            .flex_col()
            .p(px(20.))
            .gap(px(12.))
            .child(heading(item.name.clone()));
        if item.id == "shared" && self.library.demo.is_none() {
            return body;
        }
        for id in &item.children {
            if let Some(child) = self.catalog.items.get(id) {
                let target = id.clone();
                body = body.child(
                    div()
                        .id(format!("child-{id}"))
                        .role(gpui_kit::Role::Button)
                        .aria_label(child.accessible_name())
                        .cursor_pointer()
                        .flex()
                        .gap(px(9.))
                        .items_center()
                        .child(icon(&child.icon, child.color))
                        .child(child.name.clone())
                        .on_click(cx.listener(move |v, _, w, cx| v.go(&target, w, cx))),
                );
            }
        }
        body
    }
    fn unavailable(&self, p: &Page) -> Option<Div> {
        if p.route.starts_with("shared/")
            && self.library.demo.is_none()
            && self.library.shared(&p.route).is_none()
        {
            let message = if self
                .library
                .share
                .as_ref()
                .is_some_and(|s| s.copy.access == tonaris_sync::Access::Lost)
            {
                "This share is no longer available."
            } else {
                "Checking shared access…"
            };
            return Some(note(message).p(px(22.)));
        }
        None
    }
    fn page_scroll(&self, label: String, cx: &Context<'_, Self>) -> gpui_kit::Stateful<Div> {
        div()
            .id("view")
            .role(gpui_kit::Role::ListBox)
            .aria_label(label)
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_scroll(cx.listener(|v, _, _, cx| {
                v.remember_scroll(cx);
                cx.notify();
            }))
    }
    pub(super) fn center(
        &mut self,
        width: f32,
        height: f32,
        layout: &Layout,
        p: &Page,
        cx: &Context<'_, Self>,
    ) -> Div {
        let left = if layout.drawer { 0. } else { layout.sidebar };
        let available = width - left - if layout.overlay { 0. } else { layout.panel };
        if self.settings.area.is_some() {
            return self.settings_pane(available, cx);
        }
        if p.route == "map" {
            return self.map_view(available, height, left, cx);
        }
        let item = &self.catalog.items[&p.route];
        let pane = content_pane();
        let mut scroll = self.page_scroll(item.accessible_name(), cx);
        if item.id == "trash" {
            return pane.flex().flex_col().child(self.trash_header(cx)).child(
                scroll
                    .min_h_0()
                    .flex_1()
                    .child(self.trash_body(available, height, cx)),
            );
        }
        if !item.albums() && item.kind.is_none() && item.id != "root" {
            let body = self.location(item, cx);
            return pane.child(scroll.child(self.destination(body, item, cx)));
        }
        if let Some(message) = self.unavailable(p) {
            return pane.child(message);
        }
        if p.gatefold && !p.order.is_empty() {
            return pane.child(self.fold(p, available, left, height, cx));
        }
        let header = panorama_height(&p.route, width);
        let (top, mut y) = self.preface(p, available, header, cx);
        scroll = scroll.child(top);
        if p.order.is_empty() && p.albums.is_empty() {
            return pane.child(scroll.child(self.empty(p, cx)));
        }
        let grid = p.layout == "grid";
        let cols = if grid {
            count((available - 24.) / 172.).max(1)
        } else {
            1
        };
        self.columns = cols;
        self.metrics.clear();
        let size = ((available - 24.) / units(cols)).floor() - 16.;
        let row_h = match (grid, item.albums()) {
            (true, true) => size + 96.,
            (true, false) => 112.,
            (false, true) if available >= 500. => 36.,
            _ => 52.,
        };
        let offset = -f32::from(self.scroll.offset().y);
        let mut sticky = None;
        for (name, range) in &p.sections {
            if !name.is_empty() {
                if offset > y {
                    sticky = Some((*name, p.counts[name]));
                    scroll = scroll.child(div().h(px(28.)));
                } else {
                    scroll = scroll.child(self.group_heading(name, p.counts[name], cx));
                }
                y += 28.;
                if self.collapsed.contains(name) {
                    continue;
                }
            }
            let rows = range.len().div_ceil(cols);
            let start = count((offset - y) / row_h).saturating_sub(1).min(rows);
            let end = (count((offset + height - y) / row_h) + 2).min(rows);
            self.metrics.push(Band {
                top: y,
                height: row_h,
                range: range.clone(),
            });
            scroll = scroll.child(div().h(px(units(start) * row_h)));
            for line in start..end {
                let mut row = div().w_full().flex().h(px(row_h)).gap(px(16.)).px(px(20.));
                let first = range.start + line * cols;
                for index in first..(first + cols).min(range.end) {
                    row = row.child(self.cell(p, index, size, grid, cx));
                }
                scroll = scroll.child(row);
            }
            scroll = scroll.child(div().h(px(units(rows - end) * row_h)));
            y = units(rows).mul_add(row_h, y);
        }
        pane.child(scroll).when_some(sticky, |d, (name, len)| {
            d.child(
                self.group_heading(name, len, cx)
                    .absolute()
                    .top_0()
                    .left_0()
                    .occlude(),
            )
        })
    }
}
impl Workspace {
    fn edit_cell(
        &mut self,
        id: &str,
        key: &'static str,
        w: &mut gpui_kit::Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.activate(id, w, cx);
        if self.nav.current.selection.as_deref() == Some(id) {
            self.start_editor(Some(key), w, cx);
        }
    }

    fn editable_cell(&self, id: &str, key: &'static str, body: Div, cx: &Context<'_, Self>) -> Div {
        let body = self.activity.field(id, key, body);
        if !self.device.editing || !self.field_access() {
            return body;
        }
        if let Some(editor) = &self.inspector.editor
            && editor.id == id
            && editor.inline == Some(key)
        {
            return editor.inline_field(key);
        }
        let target = id.to_owned();
        let accessible = target.clone();
        let view = cx.weak_entity();
        div().min_w_0().child(
            div()
                .id(format!("cell-{key}-{id}"))
                .role(gpui_kit::Role::Button)
                .aria_label(format!("Edit {}", super::editor::inline_name(key)))
                .on_a11y_action(gpui_kit::AccessibleAction::Click, move |_, w, cx| {
                    let _ = view.update(cx, |v, cx| v.edit_cell(&accessible, key, w, cx));
                })
                .min_w_0()
                .rounded_sm()
                .hover(|d| d.bg(rgb(style::BG_SELECTED)))
                .child(body)
                .on_click(cx.listener(move |v, event: &gpui_kit::ClickEvent, w, cx| {
                    if event.click_count() > 1 {
                        cx.stop_propagation();
                        v.edit_cell(&target, key, w, cx);
                    }
                }))
                .test_support(),
        )
    }
    fn card_metadata(
        &self,
        p: &Page,
        a: &Album,
        years: Div,
        size: f32,
        cx: &Context<'_, Self>,
    ) -> Div {
        let date = year(a);
        let badge = release_badge(a);
        let links = p.links.get(&a.id).is_some_and(|links| !links.is_empty());
        let separator = (!date.is_empty() || badge.is_some()) && links;
        let badge_chars = badge.as_deref().map_or(0, |s| s.chars().count());
        let chars = date.chars().count() + badge_chars + usize::from(separator);
        let lead = units(chars).mul_add(
            self.service_widths.digit,
            if badge.is_some() { 5. } else { 0. },
        ) + if separator { 10. } else { 0. };
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .when(!date.is_empty(), |d| d.child(years))
            .when_some(badge, |d, label| d.child(hint(label)))
            // Keep room for the +N button on narrow cards with a recording range.
            .when(separator && size - lead >= 28., |d| d.child(hint("·")))
            .when(links, |d| d.child(self.services(p, &a.id, size - lead, cx)))
    }
    fn album_cell(
        &self,
        p: &Page,
        a: &Album,
        size: f32,
        grid: bool,
        selected: bool,
        cx: &Context<'_, Self>,
    ) -> Div {
        let title = div()
            .when(grid, |d| {
                d.line_height(px(18.))
                    .line_clamp(2)
                    .text_ellipsis()
                    .overflow_hidden()
            })
            .when(!grid, gpui_kit::Styled::truncate)
            .min_w_0()
            .font_weight(FontWeight(if selected { 550. } else { 500. }))
            .child(a.title.clone());
        let artist = note(a.artist_credit.clone())
            .line_height(px(18.))
            .truncate()
            .text_size(px(12.))
            .min_w_0();
        let title = self.editable_cell(&a.id, "title", title, cx);
        let artist = self.editable_cell(&a.id, "artistCredit", artist, cx);
        let years = self.editable_cell(
            &a.id,
            if a.recording_year_start.is_some() {
                "recordingYearStart"
            } else {
                "originalYear"
            },
            hint(year(a)),
            cx,
        );
        let kind = release(order::group(a));
        let detail = note(kind)
            .text_size(px(11.))
            .text_color(rgb(style::FG_TERTIARY));
        if grid {
            let cover = div()
                .relative()
                .mb(px(6.))
                .child(self.covers.sleeve(a, size))
                .child(super::motion::Mark::Selection(selected));
            return div()
                .w(px(size))
                .flex()
                .flex_col()
                .child(cover)
                .child(title)
                .child(artist)
                .child(self.card_metadata(p, a, years, size, cx));
        }
        let mut row = div()
            .min_w_0()
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(self.covers.sleeve(a, 26.));
        if size < 460. {
            row = row.child(div().flex_1().min_w_0().child(title).child(artist));
        } else {
            row = row.child(title.flex_1()).child(artist.flex_1());
        }
        if size > 550. {
            row = row.child(detail.w(px(74.)));
        }
        row = row.child(years.w(px(92.)).text_right());
        if size > 670. {
            row = row.child(self.services(p, &a.id, 110., cx).w(px(110.)));
        }
        row
    }
    fn child_cell(&self, id: &str, grid: bool) -> Div {
        let mut body = div().flex_1().min_w_0();
        let Some(child) = self.catalog.items.get(id) else {
            return body;
        };
        if grid {
            body = body
                .p(px(12.))
                .rounded_md()
                .bg(rgb(style::BG_RAISED))
                .h(px(98.))
                .hover(|d| d.bg(rgb(style::BG_HOVER)));
        }
        let n = child.count.unwrap_or_else(|| {
            if child.folder() {
                child.children.len()
            } else {
                0
            }
        });
        let title = || {
            div()
                .font_weight(FontWeight(550.))
                .truncate()
                .child(child.name.clone())
        };
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(icon(&child.icon, child.color).size(px(if grid { 20. } else { 16. })));
        if grid {
            row = row.child(div().flex_1());
        } else {
            row = row.child(title().min_w_0().flex_1());
        }
        if let Some(badge) = child.sharing {
            row = row.child(super::sidebar::sharing_glyph(
                badge,
                &format!("content-{}", child.id),
            ));
        }
        body = body.child(row.child(hint(n.to_string())));
        if grid {
            body = body.child(title().mt(px(8.)));
        }
        if let Some(first) = child.description.lines().next() {
            body = body.child(note(plain(first)).text_size(px(12.)).truncate());
        }
        body
    }
    fn entry_label(&self, p: &Page, id: &str) -> String {
        p.albums.get(id).map_or_else(
            || {
                self.catalog
                    .items
                    .get(id)
                    .map_or_default(crate::navigation::Item::accessible_name)
            },
            |a| {
                format!(
                    "{}, {}, {}, {}",
                    a.title,
                    a.artist_credit,
                    year(a),
                    release(order::group(a))
                )
            },
        )
    }
    fn cell(
        &self,
        p: &Page,
        index: usize,
        size: f32,
        grid: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let id = &p.order[index];
        let selected = self.cursor_id.as_ref() == Some(id);
        let mut cell = div()
            .id(format!("sleeve-{id}"))
            .role(gpui_kit::Role::ListBoxOption)
            .aria_selected(selected)
            .aria_label(self.entry_label(p, id))
            .when(selected && self.dialog.is_none(), |d| {
                d.aria_active_descendant()
            })
            .relative()
            .cursor_pointer()
            .w(px(size))
            .flex()
            .rounded_md();
        if !grid {
            cell = cell
                .h_full()
                .items_center()
                .gap(px(6.))
                .px(px(6.))
                .when(selected, |d| d.bg(rgb(style::BG_SELECTED)))
                .hover(|d| d.bg(rgb(style::BG_HOVER)));
        }
        if let Some(a) = p.albums.get(id) {
            if grid {
                cell = cell.child(self.album_cell(p, a, size, grid, selected, cx));
            }
            if self.device.editing && self.field_access() {
                let checked = self.inspector.checked.contains(id);
                let key = id.clone();
                cell = cell.child(
                    div()
                        .id(format!("check-{id}"))
                        .role(gpui_kit::Role::Button)
                        .aria_label(format!("Select {}", a.title))
                        .aria_selected(checked)
                        .cursor_pointer()
                        .when(grid, |d| d.absolute().top(px(8.)).left(px(8.)).occlude())
                        .child(super::controls::checkmark(checked))
                        .on_click(cx.listener(move |v, _, _, cx| {
                            cx.stop_propagation();
                            if !v.inspector.checked.remove(&key) {
                                v.inspector.checked.insert(key.clone());
                            }
                            cx.notify();
                        }))
                        .test_support(),
                );
            }
            if !grid {
                cell = cell.child(self.album_cell(p, a, size, grid, selected, cx));
            }
        } else {
            cell = cell.child(self.child_cell(id, grid));
            if self.row_editable(id) {
                let target = id.clone();
                cell = cell.on_mouse_down(
                    gpui_kit::MouseButton::Right,
                    cx.listener(move |v, event: &gpui_kit::MouseDownEvent, w, cx| {
                        cx.stop_propagation();
                        let anchor =
                            gpui_kit::Bounds::new(event.position, gpui_kit::Size::default());
                        v.show_actions(
                            &target,
                            anchor,
                            super::tree_menu::Invocation::Pointer,
                            w,
                            cx,
                        );
                    }),
                );
            }
        }
        cell = cell
            .when(
                !p.albums.contains_key(id) && self.activity.highlight(id),
                |d| d.bg(rgb(style::BG_SELECTED)),
            )
            .children(self.activity.marker(id, grid));
        if self.device.editing && p.sort.as_str() == "manual" {
            cell = self.movable(cell, p, index, grid, size, cx);
        } else if self.device.editing && self.field_access() {
            let label = p
                .albums
                .get(id)
                .map(|a| a.title.clone())
                .or_else(|| self.catalog.items.get(id).map(|i| i.name.clone()))
                .unwrap_or_default();
            cell = cell.on_drag(
                super::moves::Drag::tree(id.clone(), label),
                |drag, _, _, cx| cx.new(|_| super::moves::Label(drag.label.clone())),
            );
        }
        let target = id.clone();
        cell.on_click(cx.listener(move |v, _, w, cx| v.activate(&target, w, cx)))
            .test_support()
    }
}

fn panorama_height(route: &str, width: f32) -> f32 {
    if route == "root" {
        46.
    } else if width < 1100. {
        96.
    } else if width >= 1600. {
        160.
    } else {
        130.
    }
}

fn content_pane() -> Div {
    div()
        .relative()
        .min_w_0()
        .flex_1()
        .h_full()
        .overflow_hidden()
}

#[cfg(test)]
mod tests {
    use super::release_badge;
    use serde_json::json;
    use tonaris_sync::core::wire::Album;

    fn sample(kind: Option<&str>, live: Option<bool>) -> anyhow::Result<Album> {
        Ok(serde_json::from_value(json!({
            "id": "a1",
            "title": "Sample",
            "artistCredit": "Artist",
            "releaseType": kind,
            "isLive": live,
            "originalYear": 2020,
            "recordingYearStart": null,
            "recordingYearEnd": null,
            "artworkUrl": null,
            "artworkColor": null,
            "description": null,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        }))?)
    }

    #[test]
    fn release_badge_matches_web_labels() -> anyhow::Result<()> {
        assert_eq!(release_badge(&sample(Some("album"), None)?), None);
        assert_eq!(
            release_badge(&sample(Some("album"), Some(true))?),
            Some("LIVE".into())
        );
        assert_eq!(release_badge(&sample(Some("ep"), None)?), Some("EP".into()));
        assert_eq!(
            release_badge(&sample(Some("single"), None)?),
            Some("SINGLE".into())
        );
        assert_eq!(
            release_badge(&sample(Some("compilation"), Some(true))?),
            Some("COMPILATION · LIVE".into())
        );
        Ok(())
    }
}
