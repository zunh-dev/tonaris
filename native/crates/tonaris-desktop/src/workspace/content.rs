use super::{Dialog, Layout, Workspace, sidebar::hint, toolbar::button};
use crate::{
    backend::DemoBackend,
    startup::Action,
    style::{self, icon},
};
use gpui_kit::{
    Div, FontWeight, Image, ImageFormat, ObjectFit, div, img, linear_color_stop, linear_gradient,
    prelude::*, px, rgb,
};
use serde::Deserialize;
use std::sync::Arc;
use tonaris_sync::core::{
    order,
    wire::{Album, SortDir, SortMode},
};

pub(super) fn heading(text: impl Into<String>) -> Div {
    div()
        .text_size(px(16.))
        .line_height(px(22.))
        .font_weight(FontWeight(620.))
        .child(text.into())
}
pub(super) fn note(text: impl Into<String>) -> Div {
    div()
        .text_color(rgb(style::FG_SECONDARY))
        .child(text.into())
}

fn art(album: &Album) -> Option<Arc<Image>> {
    let bytes = DemoBackend::cover(album.artwork_url.as_deref()?)?;
    Some(Arc::new(Image::from_bytes(
        ImageFormat::Webp,
        bytes.to_vec(),
    )))
}
fn sleeve(album: &Album, width: f32) -> Div {
    div()
        .size(px(width))
        .rounded(px(6.))
        .overflow_hidden()
        .bg(rgb(style::BG_RAISED))
        .flex()
        .items_center()
        .justify_center()
        .map(|tile| {
            if let Some(source) = art(album) {
                tile.child(img(source).size_full().rounded(px(6.)))
            } else {
                tile.child(icon("list", style::FG_TERTIARY).size(px(34.)))
            }
        })
}

impl Workspace {
    pub(super) fn view(&self) -> serde_json::Value {
        self.library
            .copy
            .record("view", &self.nav.current.id)
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub(super) fn preview(&self) -> Vec<Album> {
        if !self.catalog.items[&self.nav.current.id].albums() {
            return vec![];
        }
        let id = self.nav.current.id.as_str();
        let copy = &self.library.copy;
        let mut albums = if let Some(shared) = &self.library.demo
            && id.starts_with("shared/")
        {
            shared.albums.clone()
        } else if id == "unsorted" {
            copy.unsorted()
                .ok()
                .into_iter()
                .flat_map(|rows| {
                    rows.iter()
                        .take(24)
                        .filter_map(|row| Album::deserialize(row).ok())
                        .collect::<Vec<_>>()
                })
                .collect()
        } else if let Ok(rows) = copy.group("membership", id) {
            rows.iter()
                .take(24)
                .filter_map(|r| copy.record::<Album>("album", r["albumId"].as_str()?).ok()?)
                .collect()
        } else {
            vec![]
        };
        let view = self.view();
        let dir = if view["sortDir"] == "desc" {
            SortDir::Desc
        } else {
            SortDir::Asc
        };
        let mut rows: Vec<_> = albums.iter().collect();
        order::albums(&mut rows, &SortMode::Year, &dir, &order::Keys::default());
        albums = rows.into_iter().cloned().collect();
        albums
    }

    fn panorama(&self, width: f32, albums: &[Album]) -> Div {
        let item = &self.catalog.items[&self.nav.current.id];
        let count = item.count.unwrap_or(albums.len());
        let years = albums.iter().filter_map(|a| a.original_year);
        let mut banner = div()
            .relative()
            .flex()
            .flex_col()
            .justify_end()
            .overflow_hidden()
            .h(px(if width < 1100. {
                96.
            } else if width >= 1600. {
                160.
            } else {
                130.
            }))
            .px(px(20.))
            .pb(px(16.))
            .gap(px(5.))
            .w_full()
            .flex_shrink_0()
            .bg(rgb(style::BG_APP));
        if let Some(image) = albums.iter().find_map(art) {
            banner = banner
                .child(
                    img(image)
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
                .child(div().absolute().inset_0().bg(linear_gradient(
                    90.,
                    linear_color_stop(rgb(style::BG_APP).opacity(0.94), 0.),
                    linear_color_stop(rgb(style::BG_APP).opacity(0.66), 1.),
                )));
        }
        let mut details = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .text_size(px(12.))
            .child(format!(
                "{count} {}",
                if count == 1 { "album" } else { "albums" }
            ));
        if let (Some(first), Some(last)) = (years.clone().min(), years.max())
            && first < last
            && count == albums.len()
        {
            details = details.child(format!("{first}–{last}"));
        }
        banner
            .child(
                div()
                    .font_family(if cfg!(target_os = "macos") {
                        "Iowan Old Style"
                    } else {
                        "DejaVu Serif"
                    })
                    .text_size(px(if width < 1100. { 34. } else { 42. }))
                    .line_height(px(if width < 1100. { 38. } else { 48. }))
                    .truncate()
                    .child(item.name.clone()),
            )
            .child(details)
    }

    fn covers(&self, width: f32, albums: &[Album], cx: &Context<'_, Self>) -> Div {
        let cols = ((width - 40. + 16.) / 172.).floor().max(1.);
        let size = ((width - 40. + 16.) / cols).floor() - 16.;
        let mut grid = div().flex().flex_wrap().gap(px(16.)).w_full();
        for album in albums {
            let target = album.id.clone();
            let selected = self.nav.current.selection.as_ref() == Some(&target);
            grid = grid.child(
                div()
                    .id(format!("sleeve-{target}"))
                    .w(px(size))
                    .flex()
                    .flex_col()
                    .cursor_pointer()
                    .child(div().relative().mb(px(7.)).child(sleeve(album, size)).when(
                        selected,
                        |tile| {
                            tile.child(
                                div()
                                    .absolute()
                                    .inset(px(-3.))
                                    .rounded(px(8.))
                                    .border_2()
                                    .border_color(rgb(style::FOCUS)),
                            )
                        },
                    ))
                    .child(
                        div()
                            .font_weight(FontWeight(585.))
                            .truncate()
                            .child(album.title.clone()),
                    )
                    .child(
                        note(album.artist_credit.clone())
                            .truncate()
                            .text_size(px(12.)),
                    )
                    .when_some(album.original_year, |d, y| d.child(hint(y.to_string())))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.nav.current.selection = Some(target.clone());
                        v.nav.current.panel = true;
                        v.save();
                        v.drawer = false;
                        cx.notify();
                    })),
            );
        }
        grid
    }

    pub(super) fn center(
        &self,
        width: f32,
        layout: &Layout,
        albums: &[Album],
        cx: &Context<'_, Self>,
    ) -> Div {
        let available = width
            - if layout.drawer { 0. } else { layout.sidebar }
            - if layout.overlay { 0. } else { layout.panel };
        let item = &self.catalog.items[&self.nav.current.id];
        let mut pane = div().min_w_0().flex_1().h_full().overflow_hidden();
        let mut scroller = div()
            .id("view")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_scroll(cx.listener(|v, _, _, cx| v.remember_scroll(cx)));
        let mut body = div().flex().flex_col().gap(px(16.)).w_full().p(px(20.));
        if item.albums() {
            scroller = scroller.child(self.panorama(width, albums));
            let dir = if self.view()["sortDir"] == "desc" {
                "Newest first"
            } else {
                "Oldest first"
            };
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        button("Sort albums")
                            .gap(px(6.))
                            .px(px(6.))
                            .child(icon("ArrowDownWideNarrow", style::FG_SECONDARY))
                            .child("Year")
                            .child(icon("ChevronDown", style::FG_TERTIARY).size(px(11.)))
                            .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Display, w, cx))),
                    )
                    .child(note(dir).text_size(px(12.))),
            );
            if let Ok(Some(row)) = self
                .library
                .copy
                .record::<serde_json::Value>("container", &item.id)
                && let Some(first) = row["description"].as_str().and_then(|s| s.lines().next())
            {
                body = body.child(note(first.replace('*', "")));
            }
            if albums.is_empty() {
                body = body.child(note(if item.id.starts_with("shared/") {
                    "Shared with you"
                } else if item.id == "unsorted" {
                    "Albums outside your lists appear here."
                } else {
                    "No albums yet."
                }));
            }
            if item.count.is_some_and(|count| count > albums.len()) {
                body = body.child(note(format!(
                    "Preview of {} albums from this list",
                    albums.len()
                )));
            }
            body = body.child(self.covers(available, albums, cx));
        } else {
            body = body.child(heading(item.name.clone()));
            for id in item.children.iter().take(100) {
                let child = &self.catalog.items[id];
                let key = id.clone();
                body = body.child(
                    div()
                        .id(format!("child-{id}"))
                        .cursor_pointer()
                        .flex()
                        .gap(px(9.))
                        .items_center()
                        .rounded_md()
                        .h(px(32.))
                        .px(px(8.))
                        .hover(|d| d.bg(rgb(style::BG_HOVER)))
                        .child(icon(&child.icon, child.color))
                        .child(div().flex_1().truncate().child(child.name.clone()))
                        .when_some(child.count, |d, n| d.child(hint(n.to_string())))
                        .on_click(cx.listener(move |v, _, w, cx| v.go(&key, w, cx))),
                );
            }
            body = self.destination(body, item, cx);
        }
        pane = pane.child(scroller.child(body));
        pane
    }

    fn destination(
        &self,
        body: Div,
        item: &crate::navigation::Item,
        cx: &Context<'_, Self>,
    ) -> Div {
        match item.id.as_str() {
            "settings" => body.child(note(self.library.name.clone())).child(
                button("Account")
                    .w(px(100.))
                    .bg(rgb(style::BG_SELECTED))
                    .child("Account")
                    .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Account, w, cx))),
            ),
            "activity" => self.activity(body, cx),
            "map" => body.child(note(format!(
                "{} folders and lists",
                self.catalog
                    .items
                    .values()
                    .filter(|i| i.kind.is_some() && !i.id.starts_with("shared/"))
                    .count()
            ))),
            "invitations" | "approvals" => {
                body.child(note(format!("{} pending", item.count.unwrap_or_default())))
            }
            "trash" => body.child(note(format!(
                "{} items in Trash",
                item.count.unwrap_or_default()
            ))),
            "shared" if self.library.offline => body.child(note("Reconnect to see shared lists.")),
            "shared" if self.library.inbox.is_none() => body.child(note("Checking shared access…")),
            "shared" if item.children.is_empty() => body.child(note("No shared folders or lists.")),
            "root" if item.children.is_empty() => {
                body.child(note("Your folders and lists appear here."))
            }
            _ => body,
        }
    }
    fn activity(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        body = body.child(note(self.status().0));
        if self.library.offline {
            body = body
                .child(note(crate::welcome::last_sync(&self.library.copy)))
                .child(
                    button("Reconnect")
                        .child("Reconnect")
                        .on_click(cx.listener(|v, _, _, _| v.send(Action::Retry))),
                );
        }
        if self.library.demo.is_some() {
            body = body.child(note("Demo changes last until you close this window."));
        }
        body
    }

    pub(super) fn panel(&self, layout: &Layout, albums: &[Album], cx: &Context<'_, Self>) -> Div {
        let mut panel = div()
            .h_full()
            .w(px(layout.panel))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .bg(rgb(style::BG_PANEL))
            .when(layout.overlay, |p| {
                p.absolute().top_0().right_0().occlude().shadow_lg()
            });
        let current = &self.nav.current;
        let item = &self.catalog.items[&current.id];
        let selected = current
            .selection
            .as_ref()
            .and_then(|id| albums.iter().find(|a| a.id == *id));
        let mut header = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .px(px(16.))
            .h(px(44.))
            .border_b_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .font_weight(FontWeight::SEMIBOLD)
            .child(if selected.is_some() {
                "Album"
            } else if item.albums() {
                "List"
            } else {
                "Details"
            });
        if layout.overlay || selected.is_some() || !item.albums() {
            header = header.child(
                button("Close panel")
                    .w(px(28.))
                    .child(icon("X", style::FG_SECONDARY))
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.nav.current.panel = false;
                        v.nav.current.selection = None;
                        v.save();
                        cx.notify();
                    })),
            );
        }
        panel = panel.child(header);
        let mut section = div().flex().flex_col().p(px(16.)).gap(px(8.)).w_full();
        if let Some(a) = selected {
            section = section
                .child(sleeve(a, layout.panel - 33.))
                .child(heading(a.title.clone()))
                .child(note(a.artist_credit.clone()))
                .when_some(a.original_year, |d, y| d.child(hint(y.to_string())));
        } else {
            section = section.child(heading(item.name.clone()));
            if let Ok(Some(row)) = self
                .library
                .copy
                .record::<serde_json::Value>("container", &item.id)
                && let Some(text) = row["description"].as_str()
            {
                section = section.child(note(text.replace('*', "")));
            }
            if item.albums() {
                section = section.child(
                    div()
                        .mt(px(12.))
                        .border_t_1()
                        .border_color(rgb(style::BORDER_SUBTLE))
                        .pt(px(16.))
                        .flex()
                        .justify_between()
                        .child(note("Albums"))
                        .child(hint(item.count.unwrap_or(albums.len()).to_string())),
                );
            }
        }
        panel.child(
            div()
                .id("inspector")
                .overflow_y_scroll()
                .flex_1()
                .min_h_0()
                .child(section),
        )
    }
}
