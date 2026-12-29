//! The inspector edits one existing album. Manual entry retains its own draft form.
use super::{Editor, Workspace, YEARS};
use crate::{
    style::{self, icon},
    workspace::{
        controls::{Choices, column, line, muted},
        inspector::section,
        page::Page,
        toolbar::button,
    },
};
use gpui_kit::{Context, Div, FontWeight, TestSupportExt as _, div, prelude::*, px, rgb};
use serde_json::Value;
use tonaris_sync::core::wire::Album;

impl Editor {
    pub(super) fn issue(&self, key: &str) -> Option<Div> {
        self.error
            .filter(|(k, _)| *k == key)
            .map(|(_, message)| muted(message).text_color(rgb(style::DANGER)))
    }
    fn labeled(&self, key: &str, name: &'static str) -> Div {
        column()
            .gap(px(5.))
            .child(muted(name))
            .child(
                style::input(&self.fields[key])
                    .id(format!("edit-{key}"))
                    .accessibility_label(name)
                    .when(key == "title", |d| {
                        d.text_size(px(15.)).font_weight(FontWeight(510.))
                    }),
            )
            .children(self.issue(key))
    }
    fn identity(&self, view: &Workspace, a: &Album, cx: &Context<'_, Workspace>) -> Div {
        let cover = line()
            .items_end()
            .gap(px(12.))
            .child(
                div()
                    .size(px(64.))
                    .flex_shrink_0()
                    .child(view.covers.sleeve(a, 64.)),
            )
            .child(
                column()
                    .flex_1()
                    .gap(px(5.))
                    .child(muted("Artwork URL"))
                    .child(
                        line()
                            .gap(px(6.))
                            .child(
                                div().min_w_0().flex_1().child(
                                    style::input(&self.fields["artworkUrl"])
                                        .id("edit-artworkUrl")
                                        .accessibility_label("Artwork URL"),
                                ),
                            )
                            .child(
                                button("Find artwork")
                                    .px(px(7.))
                                    .h(px(32.))
                                    .child("Find")
                                    .tooltip(|_, cx| gpui_cn::Tooltip::build("Find artwork", cx))
                                    .on_click(cx.listener(|v, _, w, cx| {
                                        if v.finish_editor(w, cx) {
                                            v.find_art(w, cx);
                                        }
                                    }))
                                    .test_support(),
                            ),
                    ),
            );
        column()
            .gap(px(12.))
            .child(cover)
            .children(self.issue("artworkUrl"))
            .child(
                view.activity
                    .field(&self.id, "title", self.labeled("title", "Title")),
            )
            .child(view.activity.field(
                &self.id,
                "artistCredit",
                self.labeled("artistCredit", "Artist"),
            ))
            .children(view.activity.marker(&self.id, false))
            .when(self.lists.len() > 1, |d| {
                d.child(hint("Changes appear in every list containing this album."))
            })
    }
    fn chronology(&self, cx: &Context<'_, Workspace>) -> Div {
        let live = self.live == true;
        let recorded = !self.value(YEARS[1], cx).is_empty();
        let sort = if recorded {
            "Sorts by its recording year."
        } else if live {
            "Sorts by its release year, as the recording year is unknown."
        } else {
            "Sorts by its original release year."
        };
        let kind = self.kind.as_str().unwrap_or("unclassified");
        let choices = Choices::Release.group("album", kind, cx, |v, key, w, cx| {
            if v.finish_editor(w, cx)
                && let Some(e) = &mut v.inspector.editor
            {
                e.kind = if key == "unclassified" {
                    Value::Null
                } else {
                    key.into()
                };
                v.save_editor(w, cx);
            }
        });
        let toggle = gpui_cn::Switch::new("Live")
            .accessibility_label("Live")
            .checked(live)
            .on_change(cx.listener(|v, on: &bool, w, cx| {
                if v.finish_editor(w, cx)
                    && let Some(e) = &mut v.inspector.editor
                {
                    e.live = (*on).into();
                    v.save_editor(w, cx);
                }
            }));
        column()
            .gap(px(12.))
            .child(section("Chronology"))
            .child(choices)
            .child(line().justify_between().child(muted("Live")).child(toggle))
            .child(
                line()
                    .gap(px(12.))
                    .items_start()
                    .child(self.labeled(YEARS[0], "Original release year").flex_1())
                    .child(self.labeled(YEARS[1], "Recording year or range").flex_1()),
            )
            .child(hint(sort))
    }
    fn album_description(&self, cx: &Context<'_, Workspace>) -> Div {
        column()
            .gap(px(9.))
            .child(section("Description"))
            .child(
                style::textarea(&self.description)
                    .id("description")
                    .accessibility_label("Description")
                    .h(px(80.)),
            )
            .children(self.issue("description"))
            .child(hint(
                "Anyone who can view this album can read this in every list.",
            ))
            .child(
                line()
                    .justify_between()
                    .child(hint("Simple Markdown"))
                    .child(hint(&self.description_count(cx))),
            )
    }
}

fn hint(text: &str) -> Div {
    muted(text).text_color(rgb(style::FG_TERTIARY))
}
impl Workspace {
    pub(in crate::workspace) fn album_properties(
        id: &str,
        count: usize,
        services: impl Iterator<Item = &'static str>,
    ) -> Div {
        let property = |name: &'static str, text: String| {
            line()
                .items_start()
                .child(hint(name).w(px(90.)).flex_shrink_0())
                .child(
                    muted(text)
                        .flex_1()
                        .min_w_0()
                        .text_color(rgb(style::FG_PRIMARY)),
                )
        };
        let mut body = column().gap(px(8.)).child(section("Properties"));
        if let Some(date) = tonaris_sync::core::ids::timestamp(id).and_then(|ms| {
            time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).ok()
        }) {
            body = body.child(property(
                "Added",
                format!("{} {} {}", date.day(), date.month(), date.year()),
            ));
        }
        let links = services.collect::<Vec<_>>().join(", ");
        body.child(property(
            "In lists",
            if count == 0 {
                "None, in Unsorted".into()
            } else {
                count.to_string()
            },
        ))
        .child(property(
            "Links",
            if links.is_empty() {
                "None".into()
            } else {
                links
            },
        ))
    }
    pub(in crate::workspace) fn album_edit_form(
        &self,
        e: &Editor,
        p: &Page,
        cx: &Context<'_, Self>,
    ) -> Div {
        let Some(a) = p.albums.get(&e.id) else {
            return column();
        };
        let body = column()
            .p(px(16.))
            .gap(px(14.))
            .max_w(px(620.))
            .w_full()
            .child(e.identity(self, a, cx))
            .children(e.issue(""))
            .child(e.chronology(cx))
            .child(e.album_description(cx))
            .child(e.album_links(cx));
        self.album_fields(body, &a.id, cx)
            .child(self.membership_panel(e, cx))
            .child(Self::album_properties(
                &a.id,
                e.lists.len(),
                e.streams
                    .iter()
                    .filter(|s| s.old.is_some())
                    .map(|s| super::label(&s.service)),
            ))
            .pb(px(28.))
    }
    pub(in crate::workspace) fn album_actions(&self, a: &Album, cx: &Context<'_, Self>) -> Div {
        let mut actions = line().gap(px(4.));
        if self.is_list() && a.artwork_url.is_some() {
            let id = a.id.clone();
            actions = actions.child(
                button("Use as list header")
                    .w(px(26.))
                    .child(icon("Image", style::FG_SECONDARY))
                    .tooltip(|_, cx| gpui_cn::Tooltip::build("Use as list header", cx))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if v.finish_editor(w, cx)
                            && let Some(p) = &v.page
                        {
                            v.submit(p.update(
                                serde_json::json!({"headerAlbumId":id,"headerQuiet":null}),
                            ));
                        }
                    }))
                    .test_support(),
            );
        }
        actions
    }
    pub(in crate::workspace) fn album_delete(
        &self,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement + use<> {
        let name = if self.shared_root().is_some() {
            "Delete from share…"
        } else {
            "Delete album from collection…"
        };
        button("Delete album from collection")
            .aria_label(name)
            .w(px(26.))
            .child(icon("Trash2", style::FG_SECONDARY))
            .tooltip(move |_, cx| gpui_cn::Tooltip::build(name, cx))
            .on_click(cx.listener(|v, _, w, cx| v.ask_album(false, w, cx)))
            .test_support()
    }
}
