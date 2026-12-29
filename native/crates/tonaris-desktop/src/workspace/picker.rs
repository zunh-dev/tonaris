use super::{Dialog, Workspace, content::note, toolbar::button};
use crate::{backend, style};
use gpui_kit::{Div, Task, TestSupportExt as _, Window, div, prelude::*, px, rgb};
use serde::Deserialize;
use tonaris_sync::core::wire::Album;

#[derive(Deserialize)]
struct Found {
    covers: Vec<Candidate>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    title: String,
    artist_credit: String,
    artwork_url: String,
    artwork_signature: String,
    year: Option<u64>,
}

impl Found {
    fn records(self, current: &Album) -> Vec<Album> {
        self.covers
            .into_iter()
            .take(8)
            .map(|c| Album {
                artwork_url: Some(c.artwork_url),
                artwork_signature: Some(c.artwork_signature),
                title: c.title,
                artist_credit: c.artist_credit,
                original_year: c.year,
                ..current.clone()
            })
            .collect()
    }
}

#[derive(Default)]
pub(super) struct Picker {
    covers: Vec<Album>,
    selected: usize,
    error: Option<&'static str>,
    loading: Option<Task<()>>,
}
impl Workspace {
    pub(super) fn find_art(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(editor) = &self.inspector.editor else {
            return;
        };
        let Some(current) = self
            .page
            .as_ref()
            .and_then(|p| p.albums.get(&editor.id))
            .cloned()
        else {
            return;
        };
        let title = editor.value("title", cx);
        let artist = editor.value("artistCredit", cx);
        let mut picker = Picker::default();
        if title.is_empty() || artist.is_empty() {
            picker.error = Some("Enter a title and artist before searching.");
        } else if let Some(remote) = self
            .library
            .artwork
            .clone()
            .filter(|_| !self.library.offline)
        {
            let query = url::form_urlencoded::Serializer::new(String::new())
                .append_pair("title", &title)
                .append_pair("artist", &artist)
                .finish();
            let lookup = remote.runtime.spawn(async move {
                let result =
                    backend::read::<Found>(&remote.api, &format!("/v1/artwork/covers?{query}"))
                        .await?;
                anyhow::Ok(result.records(&current))
            });
            picker.loading = Some(cx.spawn(async move |view, cx| {
                let result = lookup.await;
                let _ = view.update(cx, |v, cx| {
                    if let Some(p) = &mut v.inspector.picker {
                        if let Ok(Ok(covers)) = result {
                            p.covers = covers;
                            if p.covers.is_empty() {
                                p.error = Some("No covers found. Try a different title or artist.");
                            }
                        } else {
                            p.error = Some("Couldn’t reach the archive. Try again.");
                        }
                        cx.notify();
                    }
                });
            }));
        } else if self.library.demo.is_some() {
            picker.covers = self
                .page
                .iter()
                .flat_map(|p| p.candidates.iter().filter_map(|id| p.albums.get(id)))
                .take(8)
                .cloned()
                .collect();
            if picker.covers.is_empty() {
                picker.error = Some("There are no demo covers in this list.");
            }
        } else {
            picker.error = Some("Reconnect to find artwork.");
        }
        self.inspector.picker = Some(picker);
        if self.dialog != Some(Dialog::Artwork) {
            self.open(Dialog::Artwork, w, cx);
        }
        cx.notify();
    }
    pub(super) fn art_picker(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let Some(p) = &self.inspector.picker else {
            return body;
        };
        if let Some(err) = p.error {
            return body.child(note(err)).child(
                button("Try again")
                    .child("Try again")
                    .on_click(cx.listener(|v, _, w, cx| v.find_art(w, cx))),
            );
        }
        let Some(chosen) = p.covers.get(p.selected) else {
            return body.child(note("Searching the Cover Art Archive…"));
        };
        body = body.child(note(if self.library.demo.is_some() {
            "Demo covers"
        } else {
            "Cover Art Archive"
        }));
        let mut grid = div().flex().flex_wrap().gap(px(8.));
        for (i, a) in p.covers.iter().enumerate() {
            grid = grid.child(
                div()
                    .id(format!("candidate-{i}"))
                    .role(gpui_kit::Role::Button)
                    .aria_label(a.title.clone())
                    .aria_selected(i == p.selected)
                    .cursor_pointer()
                    .border_2()
                    .rounded_md()
                    .border_color(rgb(if i == p.selected {
                        style::FOCUS
                    } else {
                        style::BG_RAISED
                    }))
                    .p(px(2.))
                    .child(self.covers.sleeve(a, 100.))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(p) = &mut v.inspector.picker {
                            p.selected = i;
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        let url = chosen.artwork_url.clone().unwrap_or_default();
        body.child(grid)
            .child(
                div()
                    .mt(px(6.))
                    .flex()
                    .gap(px(14.))
                    .items_center()
                    .child(self.covers.sleeve(chosen, 142.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(chosen.title.clone())
                            .child(note(chosen.artist_credit.clone()))
                            .when_some(chosen.original_year, |d, y| d.child(note(y.to_string()))),
                    ),
            )
            .child(
                button("Use cover")
                    .bg(rgb(style::BG_SELECTED))
                    .child("Use cover")
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if let Some(e) = &v.inspector.editor {
                            e.set("artworkUrl", url.clone(), w, cx);
                        }
                        v.close(w, cx);
                        v.save_editor(w, cx);
                    }))
                    .test_support(),
            )
    }
}

#[cfg(test)]
pub(super) async fn signed(
    api: &tonaris_sync::Client,
    art: &tonaris_sync::Artwork,
    album: &Album,
) -> anyhow::Result<String> {
    use anyhow::Context as _;
    let found = backend::read::<Found>(
        api,
        "/v1/artwork/covers?title=Kill+%27Em+All&artist=Metallica",
    )
    .await?;
    let covers = found.records(album);
    assert_eq!(covers.len(), 2);
    let chosen = &covers[1];
    let url = chosen.artwork_url.as_ref().context("missing URL")?;
    let signature = chosen
        .artwork_signature
        .as_ref()
        .context("missing signature")?;
    let bytes = art.get(signature, url).await?;
    assert!(!bytes.is_empty());
    Ok(url.clone())
}
