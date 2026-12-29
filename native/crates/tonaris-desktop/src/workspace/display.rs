use super::{
    Dialog, Workspace,
    content::note,
    controls::{Choices, segmented},
    dialogs::menu_item,
    page::{self, Page},
    toolbar::button,
};
use crate::{
    startup::Action,
    style::{self, icon},
};
use gpui_kit::{Div, TestSupportExt as _, div, prelude::*, px, rgb};
use serde_json::{Value, json};
use tonaris_sync::core::wire::{Mutation, SortMode};

pub(super) struct Header {
    pub route: String,
    pub start: Value,
    pub draft: Value,
    pub first: usize,
}
impl Header {
    pub fn choice(saved: &Value) -> Value {
        json!({"headerAlbumId":saved["headerAlbumId"],"headerQuiet":saved["headerQuiet"],"headerPosition":saved["headerPosition"]})
    }
    pub fn new(p: &Page) -> Self {
        let start = Self::choice(&p.saved);
        Self {
            route: p.route.clone(),
            draft: start.clone(),
            start,
            first: 0,
        }
    }
    pub fn save(&self) -> Option<Mutation> {
        page::patch(
            Some(page::raw(&self.route)),
            &self.start,
            self.draft.clone(),
        )
    }
}

impl Workspace {
    pub(super) fn submit(&self, edit: Option<Mutation>) {
        if let Some(command) = edit {
            self.send(Action::Edit(vec![command]));
        }
    }
    pub(super) fn layouts(&self, p: &Page, cx: &Context<'_, Self>) -> Div {
        let list = self.catalog.items[&p.route].albums();
        let mut bar = segmented();
        for (name, key, glyph) in [
            ("Grid", "grid", "LayoutGrid"),
            ("Rows", "rows", "Rows3"),
            ("Gatefold", "gatefold", "GalleryHorizontal"),
        ] {
            if !list && key == "gatefold" {
                continue;
            }
            let selected = if p.gatefold {
                key == "gatefold"
            } else {
                p.layout == key
            };
            bar = bar.child(
                button(name)
                    .w(px(30.))
                    .h(px(26.))
                    .rounded(px(4.))
                    .aria_selected(selected)
                    .when(selected, |d| d.bg(rgb(style::BG_SELECTED)))
                    .tooltip(move |_, cx| gpui_cn::Tooltip::build(name, cx))
                    .child(icon(
                        glyph,
                        if selected {
                            style::FG_PRIMARY
                        } else {
                            style::FG_SECONDARY
                        },
                    ))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if let Some(page) = &v.page {
                            v.submit(page.update(layout_choice(key, list)));
                        }
                        v.focus.focus(w, cx);
                    }))
                    .test_support(),
            );
        }
        bar
    }
    pub(super) fn display(&self, body: Div, cx: &Context<'_, Self>) -> Div {
        let Some(p) = &self.page else { return body };
        let list = self.catalog.items[&p.route].albums();
        let mut fields = super::controls::column()
            .gap(px(12.))
            .p(px(4.))
            .flex_shrink_0()
            .child(
                Choices::Sort(list).group("", p.sort.as_str(), cx, |v, key, w, cx| {
                    if let Some(page) = &v.page {
                        v.submit(page.update(sort_choice(page, key)));
                    }
                    v.close(w, cx);
                }),
            );
        if p.sort != SortMode::Manual {
            fields =
                fields.child(
                    Choices::Direction.group("", p.dir.as_str(), cx, |v, key, w, cx| {
                        if let Some(page) = &v.page {
                            v.submit(page.update(json!({"sortMode":page.sort,"sortDir":key})));
                        }
                        v.close(w, cx);
                    }),
                );
        } else if !p.order.is_empty() {
            fields = fields.child(
                menu_item("Move to position", "Move to position…", "MoveVertical")
                    .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Position, w, cx)))
                    .test_support(),
            );
        }
        if list {
            fields = fields.child(Choices::Grouping.group(
                "",
                if p.grouped { "true" } else { "false" },
                cx,
                |v, key, w, cx| {
                    if let Some(page) = &v.page {
                        v.submit(page.update(json!({"grouped":key=="true"})));
                    }
                    v.close(w, cx);
                },
            ));
        }
        fields = fields.child(Choices::Layout(list).group(
            "display",
            if p.gatefold { "gatefold" } else { &p.layout },
            cx,
            move |v, key, w, cx| {
                if let Some(page) = &v.page {
                    v.submit(page.update(layout_choice(key, list)));
                }
                v.close(w, cx);
            },
        ));
        Self::defaults(
            body.gap_0()
                .child(fields.mb(px(6.)))
                .child(super::dialogs::rule()),
            p,
            list,
            cx,
        )
    }
    fn defaults(mut body: Div, p: &Page, list: bool, cx: &Context<'_, Self>) -> Div {
        let clear = if list {
            json!({"sortMode":null,"sortDir":null,"grouped":null,"layout":null,"gatefold":null})
        } else {
            json!({"sortMode":null,"sortDir":null,"layout":null})
        };
        let defaults = if list {
            json!({"listSortMode":p.sort,"listSortDir":p.dir,"grouped":p.grouped,"layout":p.layout,"gatefold":p.gatefold})
        } else {
            json!({"folderSortMode":p.sort,"folderSortDir":p.dir,"folderLayout":p.layout})
        };
        body = body
            .child(
                menu_item("Use account defaults", "Use account defaults", "RotateCcw")
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if let Some(page) = &v.page {
                            v.submit(page.update(clear.clone()));
                        }
                        v.close(w, cx);
                    }))
                    .test_support(),
            )
            .child(
                menu_item("Save as my default", "Save as my default", "Save")
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if let Some(p) = &v.page {
                            v.submit(page::patch(None, &p.defaults, defaults.clone()));
                        }
                        v.close(w, cx);
                    }))
                    .test_support(),
            );
        body
    }
    fn header_controls(quiet: bool, cx: &Context<'_, Self>) -> Div {
        let mut controls = div().flex().gap(px(6.)).items_center();
        for label in ["Auto", "Color only", "Cancel", "Save header"] {
            let option = button(label)
                .px(px(8.))
                .when(quiet && label == "Color only", |b| {
                    b.bg(rgb(style::BG_SELECTED))
                })
                .child(label);
            controls = controls.child(
                option
                    .on_click(cx.listener(move |v, _, _, cx| {
                        let Some(draft) = &mut v.header else { return };
                        match label {
                            "Auto" => {
                                draft.draft = Header::choice(&Value::Null);
                            }
                            "Color only" => {
                                draft.draft["headerQuiet"] =
                                    if quiet { Value::Null } else { true.into() }
                            }
                            "Save header" => {
                                let edit = draft.save();
                                v.submit(edit);
                                v.header = None;
                            }
                            _ => v.header = None,
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        controls
    }
    pub(super) fn editor(&self, p: &Page, h: &Header, width: f32, cx: &Context<'_, Self>) -> Div {
        let mut editor = div()
            .w_full()
            .h(px(142.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(9.))
            .px(px(20.))
            .py(px(8.))
            .bg(rgb(style::BG_RAISED));
        let quiet = h.draft["headerQuiet"] == true;
        let row = || div().flex().items_center().gap(px(6.));
        let controls = Self::header_controls(quiet, cx);
        let mut covers = row();
        let first = h.first.min(p.candidates.len().saturating_sub(1));
        let n = super::content::count((width - 112.) / 50.).max(1);
        let step = |label: &'static str, at: usize| {
            button(label)
                .w(px(24.))
                .child(icon(
                    if label == "Earlier covers" {
                        "ChevronLeft"
                    } else {
                        "ChevronRight"
                    },
                    style::FG_PRIMARY,
                ))
                .on_click(cx.listener(move |v, _, _, cx| {
                    if let Some(h) = &mut v.header {
                        h.first = at;
                    }
                    cx.notify();
                }))
        };
        covers = covers.child(step("Earlier covers", first.saturating_sub(n)));
        for id in p.candidates.iter().skip(first).take(n) {
            let a = &p.albums[id];
            let active = p.header(&h.draft).is_some_and(|a| a.id == *id);
            let key = id.clone();
            covers = covers.child(
                div()
                    .id(format!("header-{id}"))
                    .role(gpui_kit::Role::Button)
                    .aria_label(format!("Header from {}", a.title))
                    .cursor_pointer()
                    .rounded_md()
                    .p(px(1.))
                    .border_1()
                    .border_color(rgb(if active {
                        style::FOCUS
                    } else {
                        style::BG_RAISED
                    }))
                    .child(self.covers.sleeve(a, 40.))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(h) = &mut v.header {
                            h.draft["headerAlbumId"] = key.clone().into();
                            h.draft["headerQuiet"] = Value::Null;
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        if first + n < p.candidates.len() {
            covers = covers.child(step("Later covers", first + n));
        }
        let pos = h.draft["headerPosition"].as_i64().unwrap_or(50);
        let mut crop = row().child(note(format!("Vertical position   {pos}%")));
        for (label, new) in [("Top", 0), ("−", pos - 1), ("+", pos + 1), ("Bottom", 100)] {
            crop = crop.child(
                button(label)
                    .px(px(8.))
                    .child(label)
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(h) = &mut v.header {
                            h.draft["headerPosition"] = new.clamp(0, 100).into();
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        editor = editor.child(controls).child(covers);
        if !quiet {
            editor = editor.child(crop);
        }
        editor
    }
}

pub(super) fn layout_choice(key: &str, list: bool) -> Value {
    if key == "gatefold" {
        json!({"gatefold":true})
    } else if list {
        json!({"layout":key,"gatefold":false})
    } else {
        json!({"layout":key})
    }
}
pub(super) fn sort_choice(p: &Page, key: &str) -> Value {
    json!({"sortMode":key,"sortDir":p.dir})
}
