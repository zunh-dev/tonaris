use super::{
    Dialog, Workspace,
    content::note,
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
    pub fn new(p: &Page) -> Self {
        let start = json!({"headerAlbumId":p.saved["headerAlbumId"],"headerQuiet":p.saved["headerQuiet"],"headerPosition":p.saved["headerPosition"]});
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
    fn option(
        label: &'static str,
        selected: bool,
        change: Value,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        button(label)
            .px(px(8.))
            .when(selected, |b| {
                b.bg(rgb(style::BG_SELECTED))
                    .text_color(rgb(style::FG_PRIMARY))
            })
            .child(label)
            .on_click(cx.listener(move |v, _, w, cx| {
                if let Some(p) = &v.page {
                    v.submit(p.update(change.clone()));
                }
                v.close(w, cx);
            }))
            .test_support()
    }
    pub(super) fn layouts(&self, p: &Page, labeled: bool, cx: &Context<'_, Self>) -> Div {
        let list = self.catalog.items[&p.route].albums();
        let mut bar = div()
            .flex()
            .gap(px(2.))
            .items_center()
            .p(px(2.))
            .rounded_md()
            .bg(rgb(style::BG_APP));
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
            let mut entry = button(name).when(selected, |b| {
                b.bg(rgb(style::BG_SELECTED))
                    .text_color(rgb(style::FG_PRIMARY))
            });
            entry = if labeled {
                entry.flex_1().child(name)
            } else {
                entry
                    .w(px(30.))
                    .tooltip(move |_, cx| gpui_cn::Tooltip::build(name, cx))
                    .child(icon(
                        glyph,
                        if selected {
                            style::FG_PRIMARY
                        } else {
                            style::FG_TERTIARY
                        },
                    ))
            };
            bar = bar.child(
                entry
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if let Some(page) = &v.page {
                            let choices = layout_choice(key, list);
                            v.submit(page.update(choices));
                        }
                        v.close(w, cx);
                        v.focus.focus(w, cx);
                    }))
                    .test_support(),
            );
        }
        bar
    }
    pub(super) fn display(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let Some(p) = &self.page else { return body };
        let Some(item) = self.catalog.items.get(&p.route) else {
            return body;
        };
        let list = item.albums();
        if list || item.kind.is_some() || p.route == "root" {
            let line = || div().flex().gap(px(2.)).items_center();
            body = body
                .child(note("Layout"))
                .child(self.layouts(p, true, cx))
                .child(note("Sort by").mt(px(6.)));
            let mut sorts = line();
            for (name, key) in [
                if list {
                    ("Year", "year")
                } else {
                    ("Created", "created")
                },
                ("Name", "name"),
                ("Manual", "manual"),
            ] {
                sorts = sorts.child(Self::option(
                    name,
                    p.sort.as_str() == key,
                    sort_choice(p, key),
                    cx,
                ));
            }
            body = body.child(sorts);
            if p.sort != SortMode::Manual {
                let (asc, desc) = if p.sort == SortMode::Name {
                    ("A to Z", "Z to A")
                } else {
                    ("Oldest first", "Newest first")
                };
                body = body.child(
                    line()
                        .child(Self::option(
                            asc,
                            p.dir.as_str() == "asc",
                            json!({"sortMode":p.sort,"sortDir":"asc"}),
                            cx,
                        ))
                        .child(Self::option(
                            desc,
                            p.dir.as_str() == "desc",
                            json!({"sortMode":p.sort,"sortDir":"desc"}),
                            cx,
                        )),
                );
            } else if !p.order.is_empty() {
                body = body.child(
                    button("Move to position")
                        .child("Move to position…")
                        .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Position, w, cx)))
                        .test_support(),
                );
            }
            if list {
                body = body.child(note("Group by").mt(px(6.))).child(
                    line()
                        .child(Self::option(
                            "None",
                            !p.grouped,
                            json!({"grouped":false}),
                            cx,
                        ))
                        .child(Self::option(
                            "Release type",
                            p.grouped,
                            json!({"grouped":true}),
                            cx,
                        )),
                );
            }
            body = body.child(div().h(px(1.)).bg(rgb(style::BORDER_SUBTLE)));
            body = Self::defaults(body, p, list, cx);
        } else {
            body = body.child(button("Toggle sidebar").child("Toggle sidebar").on_click(
                cx.listener(|v, _, w, cx| {
                    v.close(w, cx);
                    v.toggle_sidebar(w, cx);
                }),
            ));
        }
        body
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
            .child(Self::option("Use account defaults", false, clear, cx))
            .child(
                button("Save as my default")
                    .child("Save as my default")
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
                                draft.draft = json!({
                                    "headerAlbumId": null,
                                    "headerQuiet": null,
                                    "headerPosition": null,
                                });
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
