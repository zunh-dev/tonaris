//! Local album search stays available without the network. The demo also
//! exposes its shared list and lets the person edit a title for this session.
use crate::{backend::DemoBackend, startup::Action, style};
use gpui_cn::{Button, Input, InputEvent, InputState};
use gpui_kit::Entity;
use gpui_kit::{Div, Image, ImageFormat, Window, div, img, prelude::*, px, rgb};
use std::sync::Arc;
use tokio::sync::mpsc;
use tonaris_sync::{
    CollectionSnapshot,
    core::{
        ids::Ids,
        normalize::{SearchText, latin_key},
        wire::{Album, SharedSnapshot},
    },
};

pub struct Browse {
    actions: mpsc::UnboundedSender<Action>,
    search: Entity<InputState>,
    title: Entity<InputState>,
    editing: Option<Album>,
    copy: Arc<CollectionSnapshot>,
    demo: Option<Arc<SharedSnapshot>>,
    results: Vec<(Album, bool)>,
    query: String,
    generation: u64,
}

impl Browse {
    pub fn new(
        copy: Arc<CollectionSnapshot>,
        demo: Option<Arc<SharedSnapshot>>,
        actions: mpsc::UnboundedSender<Action>,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(w, cx).placeholder("Search albums or artists"));
        let title = cx.new(|cx| InputState::new(w, cx).placeholder("Title"));
        cx.subscribe(&search, |view, field, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                field.read(cx).value().trim().clone_into(&mut view.query);
                view.refresh(cx);
            }
        })
        .detach();
        let mut view = Self {
            actions,
            search,
            title,
            editing: None,
            copy,
            demo,
            results: Vec::new(),
            query: String::new(),
            generation: 0,
        };
        view.refresh(cx);
        view
    }

    pub fn focus(&self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let field = if self.editing.is_some() {
            &self.title
        } else {
            &self.search
        };
        field.update(cx, |s, cx| s.focus(w, cx));
    }

    pub fn update_copy(&mut self, copy: Arc<CollectionSnapshot>, cx: &Context<'_, Self>) {
        let changed = !Arc::ptr_eq(&copy, &self.copy);
        self.copy = copy;
        if changed {
            self.refresh(cx);
        }
    }
    fn refresh(&mut self, cx: &Context<'_, Self>) {
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let copy = self.copy.clone();
        let query = self.query.clone();
        let demo = self.demo.clone();
        let results =
            cx.background_spawn(
                async move { find(&copy, demo.as_deref(), &query).unwrap_or_default() },
            );
        cx.spawn(async move |view, cx| {
            let rows = results.await;
            let _ = view.update(cx, |v, cx| {
                if v.generation == generation {
                    v.results = rows;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn save(&mut self, cx: &mut Context<'_, Self>) {
        let Some(album) = &self.editing else {
            return;
        };
        let title = self.title.read(cx).value().trim().to_owned();
        if title.is_empty() {
            return;
        }
        if let Ok(id) = Ids::default().generate()
            && let Ok(edit) = serde_json::from_value(
                serde_json::json!({"mutationId":id.to_string(),"name":"album.update","args":{"id":album.id,"title":title},"base":{"title":album.title}}),
            )
        {
            let _ = self.actions.send(Action::Edit(vec![edit]));
            self.editing = None;
            cx.notify();
        }
    }

    fn row(&self, album: &Album, shared: bool, cx: &Context<'_, Self>) -> Div {
        let cover = album.artwork_url.as_deref().and_then(DemoBackend::cover);
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .min_h(px(48.))
            .w_full()
            .when_some(cover, |d, bytes| {
                d.child(
                    img(Arc::new(Image::from_bytes(
                        ImageFormat::Webp,
                        bytes.to_vec(),
                    )))
                    .size(px(38.))
                    .rounded_sm(),
                )
            })
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(div().truncate().child(album.title.clone()))
                    .child(
                        div()
                            .truncate()
                            .text_color(rgb(style::FG_TERTIARY))
                            .text_size(px(12.))
                            .child(album.artist_credit.clone()),
                    ),
            );
        if shared {
            row = row.child(div().text_color(rgb(style::FG_SECONDARY)).child("Shared"));
        } else if self.demo.is_some() {
            let album = album.clone();
            row = row.child(
                Button::new(format!("edit-{}", album.id))
                    .label("Edit")
                    .ghost()
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.editing = Some(album.clone());
                        v.title.update(cx, |field, cx| {
                            field.set_value(album.title.clone(), w, cx);
                            field.focus(w, cx);
                        });
                        cx.notify();
                    })),
            );
        }
        row
    }
}
fn find(
    copy: &CollectionSnapshot,
    demo: Option<&SharedSnapshot>,
    query: &str,
) -> anyhow::Result<Vec<(Album, bool)>> {
    let mut albums = Vec::new();
    if query.is_empty() {
        if demo.is_some() {
            for row in copy.all("album")?.iter() {
                albums.push((serde_json::from_value(row.clone())?, false));
            }
        }
    } else {
        for id in copy.search("album", query, 12)?.1 {
            if let Some(item) = copy.record::<Album>("album", &id)? {
                albums.push((item, false));
            }
        }
    }
    if let Some(demo) = demo {
        let key = latin_key(query);
        for album in &demo.albums {
            if key.is_empty()
                || SearchText::new(&album.title).tier(&key).is_some()
                || SearchText::new(&album.artist_credit).tier(&key).is_some()
            {
                albums.push((album.clone(), true));
            }
        }
    }
    Ok(albums)
}

impl Render for Browse {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let column = div()
            .key_context("Input")
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.));
        if self.editing.is_some() {
            return column
                .child("Album title")
                .child(
                    Input::new(&self.title)
                        .id("album-title")
                        .accessibility_label("Album title"),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            Button::new("cancel")
                                .label("Cancel")
                                .ghost()
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.editing = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("save")
                                .label("Save")
                                .primary()
                                .on_click(cx.listener(|v, _, _, cx| v.save(cx))),
                        ),
                );
        }
        column
            .child(
                Input::new(&self.search)
                    .id("find")
                    .accessibility_label("Search albums or artists")
                    .cleanable(true),
            )
            .when(!self.query.is_empty() || self.demo.is_some(), |d| {
                d.child(
                    div()
                        .id("results")
                        .h(px(154.))
                        .overflow_y_scroll()
                        .when(self.results.is_empty(), |r| r.child("No albums found."))
                        .children(
                            self.results
                                .iter()
                                .map(|(item, shared)| self.row(item, *shared, cx)),
                        ),
                )
            })
    }
}
