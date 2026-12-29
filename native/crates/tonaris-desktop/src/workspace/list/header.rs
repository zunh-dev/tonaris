use super::super::{display::Header, inspector::ScrollingRow};
use super::{Page, Workspace, button, column, line, note, page};
use crate::style;
use gpui_cn::{Input, InputEvent, InputState, Slider, SliderEvent, SliderState, Switch, Tooltip};
use gpui_kit::{
    App, Div, Entity, FocusHandle, TestSupportExt as _, Window, base::Disableable as _, div, point,
    prelude::*, px, rgb,
};
use serde_json::{Value, json};
use tonaris_sync::core::normalize::search_key;

const PAGE: usize = 60;

pub(super) struct CoverStrip {
    pub(super) search: Entity<InputState>,
    pub(super) crop: Entity<SliderState>,
    row: ScrollingRow,
    offset: usize,
    observed: Value,
    current: Value,
    dragging: Option<Value>,
    matches: Vec<String>,
}

fn position(saved: &Value) -> u8 {
    saved["headerPosition"]
        .as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .unwrap_or(50)
}
fn start(p: &Page) -> usize {
    let i = p.saved["headerAlbumId"]
        .as_str()
        .and_then(|id| p.candidates.iter().position(|k| k == id))
        .unwrap_or_default();
    i / PAGE * PAGE
}

impl CoverStrip {
    pub(super) fn new(p: &Page, w: &mut Window, cx: &mut Context<'_, Workspace>) -> Self {
        let search = cx.new(|cx| InputState::new(w, cx).placeholder("Album or artist"));
        cx.subscribe(&search, |view, field, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(s) = view.inspector.list.as_mut().map(|l| &mut l.covers)
                && s.search == field
                && let Some(p) = &view.page
            {
                s.filter(p, cx);
                s.go(0);
                cx.notify();
            }
        })
        .detach();
        let crop = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(100.)
                .step(1.)
                .default_value(f32::from(position(&p.saved)))
        });
        cx.subscribe_in(&crop, w, |view, input, event: &SliderEvent, w, cx| {
            let Some(list) = &mut view.inspector.list else {
                return;
            };
            let s = &mut list.covers;
            if s.crop != *input || s.current["headerQuiet"] == true {
                return;
            }
            let n = match event {
                SliderEvent::Change(v) | SliderEvent::Release(v) => v.start(),
            };
            if matches!(event, SliderEvent::Change(_)) {
                s.dragging.get_or_insert_with(|| s.current.clone());
            }
            s.current["headerPosition"] =
                json!(super::super::content::count(n.round().clamp(0., 100.)));
            if matches!(event, SliderEvent::Release(_))
                && let Some(base) = s.dragging.take()
            {
                let changes = json!({"headerPosition":s.current["headerPosition"]});
                view.commit_header(&base, changes, w, cx);
            }
            cx.notify();
        })
        .detach();
        let current = Header::choice(&p.saved);
        let strip = Self {
            search,
            crop,
            row: ScrollingRow::default(),
            offset: start(p),
            observed: current.clone(),
            current,
            dragging: None,
            matches: vec![],
        };
        strip.reveal(p);
        strip
    }
    pub(super) fn prepare(&mut self, p: &Page, w: &Window, cx: &App) {
        self.row.prepare(p.candidates.len().min(PAGE) + 2, w, cx);
    }
    pub(super) fn filter(&mut self, p: &Page, cx: &App) {
        let term = search_key(self.search.read(cx).value().trim());
        self.matches.clear();
        if !term.is_empty() {
            self.matches.extend(
                p.candidates
                    .iter()
                    .filter(|id| {
                        let a = &p.albums[*id];
                        search_key(&format!("{} {}", a.title, a.artist_credit)).contains(&term)
                    })
                    .cloned(),
            );
        }
    }
    fn go(&mut self, offset: usize) {
        self.offset = offset;
        self.row.scroll.set_offset(point(px(0.), px(0.)));
    }
    fn reveal(&self, p: &Page) {
        if let Some(id) = self.current["headerAlbumId"].as_str()
            && let Some(index) = p
                .candidates
                .iter()
                .skip(self.offset)
                .take(PAGE)
                .position(|k| k == id)
        {
            self.row
                .scroll
                .scroll_to_item(index + usize::from(self.offset > 0));
        }
    }
    pub(super) fn refresh(&mut self, p: &Page, w: &mut Window, cx: &mut App) {
        if self.observed["headerAlbumId"] != p.saved["headerAlbumId"]
            || self.observed["headerQuiet"] != p.saved["headerQuiet"]
            || self.observed["headerPosition"] != p.saved["headerPosition"]
        {
            let previous = std::mem::replace(&mut self.observed, Header::choice(&p.saved));
            for key in ["headerAlbumId", "headerQuiet", "headerPosition"] {
                if previous[key] != self.observed[key]
                    && !(key == "headerPosition" && self.dragging.is_some())
                {
                    self.current[key] = self.observed[key].clone();
                }
            }
            self.align_crop(w, cx);
            if previous["headerAlbumId"] != self.current["headerAlbumId"]
                && self.search.read(cx).value().trim().is_empty()
            {
                self.offset = start(p);
                self.reveal(p);
            }
        }
    }
    fn align_crop(&self, w: &mut Window, cx: &mut App) {
        let n = f32::from(position(&self.current));
        if (self.crop.read(cx).value().start() - n).abs() > 0.1 {
            self.crop.update(cx, |v, cx| v.set_value(n, w, cx));
        }
    }
}

impl Workspace {
    pub(in crate::workspace) fn header_preview<'a>(&'a self, p: &'a Page) -> &'a Value {
        if let Some(fields) = &self.inspector.list
            && fields.route == p.route
            && self.nav.current.selection.is_none()
        {
            &fields.covers.current
        } else {
            self.header.as_ref().map_or(&p.saved, |d| &d.draft)
        }
    }
    fn commit_header(
        &self,
        base: &Value,
        changes: Value,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(list) = &self.inspector.list else {
            return;
        };
        if list.route != self.nav.current.id || !self.field_access() {
            return;
        }
        list.covers.align_crop(w, cx);
        self.submit(page::patch(Some(page::raw(&list.route)), base, changes));
        cx.notify();
    }
    fn set_header(&mut self, changes: &Value, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(s) = self.inspector.list.as_mut().map(|l| &mut l.covers) else {
            return;
        };
        let base = s.current.clone();
        if let Some(fields) = changes.as_object() {
            for (key, value) in fields {
                s.current[key] = value.clone();
            }
        }
        self.commit_header(&base, changes.clone(), w, cx);
    }
    fn cover_page(
        label: &'static str,
        at: usize,
        target: &FocusHandle,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        button(label)
            .track_focus(target)
            .px(px(6.))
            .child(label)
            .on_click(cx.listener(move |v, _, _, cx| {
                if let Some(list) = &mut v.inspector.list {
                    list.covers.go(at);
                }
                cx.notify();
            }))
            .test_support()
    }
    pub(super) fn list_header(&self, p: &Page, s: &CoverStrip, cx: &Context<'_, Self>) -> Div {
        let quiet = s.current["headerQuiet"] == true;
        let auto =
            !quiet && s.current["headerAlbumId"].is_null() && s.current["headerPosition"].is_null();
        let first = line()
            .child("Header")
            .child(
                button("Auto")
                    .px(px(8.))
                    .aria_selected(auto)
                    .child("Auto")
                    .on_click(cx.listener(|v, _, w, cx| {
                        v.set_header(&Header::choice(&Value::Null), w, cx);
                    }))
                    .test_support(),
            )
            .child(div().flex_1())
            .child(note("Color only").text_size(px(12.)))
            .child(
                Switch::new("header-quiet")
                    .accessibility_label("Color only")
                    .checked(quiet)
                    .on_change(cx.listener(|v, on: &bool, w, cx| {
                        v.set_header(&json!({"headerQuiet":on.then_some(true)}), w, cx);
                    })),
            );
        let mut body = column()
            .border_t_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .pt(px(8.))
            .gap(px(5.))
            .child(first);
        let filtering = !search_key(s.search.read(cx).value().trim()).is_empty();
        if p.candidates.len() > PAGE || filtering {
            body = body.child(
                Input::new(&s.search)
                    .id("header-search")
                    .accessibility_label("Find a header cover"),
            );
        }
        body.child(self.thumbnails(p, s, filtering, cx))
            .child(Self::crop(s, quiet))
    }
    fn thumbnails(
        &self,
        p: &Page,
        s: &CoverStrip,
        filtering: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let quiet = s.current["headerQuiet"] == true;
        let candidates = if filtering { &s.matches } else { &p.candidates };
        let start = s
            .offset
            .min(candidates.len().saturating_sub(1) / PAGE * PAGE);
        let mut row = line()
            .gap_0()
            .h(px(60.))
            .w_full()
            .id("cover-strip")
            .overflow_x_scroll()
            .track_scroll(&s.row.scroll);
        if start > 0 {
            row = row.child(Self::cover_page(
                "Earlier covers",
                start - PAGE,
                &s.row.targets[0],
                cx,
            ));
        }
        let active = p.header(&s.current).map(|a| &a.id);
        let before = usize::from(start > 0);
        for (i, id) in candidates.iter().skip(start).take(PAGE).enumerate() {
            let Some(a) = p.albums.get(id) else { continue };
            let selected = !quiet && active == Some(id);
            let name = a.title.clone();
            let key = id.clone();
            row = row.child(
                div()
                    .id(format!("header-{id}"))
                    .role(gpui_kit::Role::Button)
                    .aria_label(format!("Header from {name}"))
                    .aria_selected(selected)
                    .track_focus(&s.row.targets[before + i])
                    .tab_stop(true)
                    .cursor_pointer()
                    .size(px(60.))
                    .flex_shrink_0()
                    .p(px(2.))
                    .rounded(px(9.))
                    .border_2()
                    .border_color(rgb(style::BG_PANEL))
                    .focus_visible(|d| d.border_color(rgb(style::FOCUS)))
                    .tooltip(move |_, cx| Tooltip::build(name.clone(), cx))
                    .child(
                        div()
                            .size(px(52.))
                            .rounded(px(6.))
                            .border_2()
                            .border_color(rgb(if selected {
                                style::FOCUS
                            } else {
                                style::BG_PANEL
                            }))
                            .child(self.covers.sleeve(a, 48.)),
                    )
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.set_header(&json!({"headerAlbumId":key,"headerQuiet":null}), w, cx);
                    }))
                    .test_support(),
            );
        }
        if candidates.is_empty() {
            row = row.child(note("No matching covers"));
        }
        if start + PAGE < candidates.len() {
            row = row.child(Self::cover_page(
                "More covers",
                start + PAGE,
                &s.row.targets[before + PAGE],
                cx,
            ));
        }
        row
    }
    fn crop(s: &CoverStrip, quiet: bool) -> Div {
        line()
            .gap(px(12.))
            .h(px(24.))
            .text_size(px(12.))
            .child(note("Crop"))
            .child(
                div().min_w_0().flex_1().child(
                    Slider::new(&s.crop)
                        .id("header-crop")
                        .accessibility_label("Vertical position")
                        .disabled(quiet),
                ),
            )
            .child(
                note(format!("{}%", position(&s.current)))
                    .w(px(40.))
                    .text_right()
                    .font_family(style::MONO),
            )
    }
}
