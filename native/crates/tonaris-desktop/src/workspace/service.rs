use super::{Dialog, Workspace, content::note, page::Page, toolbar::button};
use crate::{startup::launch, style};
use gpui_kit::{Div, TestSupportExt as _, Window, div, prelude::*, px, rgb};
use tonaris_sync::core::{
    links::{app_link, parse_link},
    wire::Service,
};

pub(super) const fn label(service: &Service) -> &'static str {
    match service {
        Service::Spotify => "Spotify",
        Service::AppleMusic => "Apple Music",
        Service::Qobuz => "Qobuz",
        Service::Tidal => "Tidal",
        Service::YoutubeMusic => "YouTube Music",
        Service::Unknown(_) => "Other service",
    }
}

// Measure the five fixed captions once per window. A grid can repaint hundreds
// of links while scrolling, but only the space left after the date changes.
pub(super) struct Widths {
    captions: std::collections::HashMap<&'static str, f32>,
    pub digit: f32,
}

impl Widths {
    pub fn new(w: &Window) -> Self {
        let measure = |name: String, family: &'static str, size| {
            let mut run = w.text_style().to_run(name.len());
            run.font.family = family.into();
            run.font.weight = gpui_kit::FontWeight::NORMAL;
            f32::from(
                w.text_system()
                    .shape_line(name.into(), px(size), &[run], None)
                    .width,
            )
        };
        let captions = Service::ALL
            .iter()
            .map(label)
            .chain(std::iter::once(label(&Service::Unknown(String::new()))))
            .map(|text| (text, measure(format!("{text} ↗"), style::UI, 12.).ceil()))
            .collect();
        Self {
            captions,
            digit: measure("0".into(), style::MONO, 11.),
        }
    }

    fn fit(&self, links: &[tonaris_sync::core::wire::Link], width: f32) -> usize {
        let mut used = 0.;
        let mut shown = 0;
        for (i, link) in links.iter().enumerate() {
            let caption = self
                .captions
                .get(label(&link.service))
                .copied()
                .unwrap_or(96.);
            used += caption;
            // Keep space for the gap and the +N button if there are more links.
            let more = if i + 1 == links.len() { 0. } else { 36. };
            if used + more <= width {
                shown = i + 1;
            }
            used += 8.;
        }
        shown
    }
}

fn destinations(url: &str, app: bool) -> Option<(String, Option<String>)> {
    let web = parse_link(url).ok()?.url;
    if app && let Some(scheme) = app_link(&web) {
        return Some((scheme, Some(web)));
    }
    Some((web, None))
}

impl Workspace {
    pub(super) fn services(&self, p: &Page, id: &str, room: f32, cx: &Context<'_, Self>) -> Div {
        let mut bar = div()
            .flex()
            .gap(px(8.))
            .items_center()
            .text_color(rgb(style::FG_SECONDARY))
            .text_size(px(12.))
            .line_height(px(18.))
            .h(px(20.));
        let Some(links) = p.links.get(id) else {
            return bar;
        };
        let shown = self.service_widths.fit(links, room);
        for link in &links[..shown] {
            let text = label(&link.service);
            let url = link.url.clone();
            bar = bar.child(
                div()
                    .id(format!("service-{id}-{text}"))
                    .role(gpui_kit::Role::Button)
                    .aria_label(text)
                    .cursor_pointer()
                    .flex_shrink_0()
                    .hover(|d| d.underline().text_color(rgb(style::FG_PRIMARY)))
                    .child(format!("{text} ↗"))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        cx.stop_propagation();
                        v.service(&url, w, cx);
                    }))
                    .test_support(),
            );
        }
        if shown < links.len() {
            let more = links.len() - shown;
            let target = id.to_owned();
            let title = p.albums.get(id).map_or("album", |a| a.title.as_str());
            bar = bar.child(
                div()
                    .id(format!("more-services-{id}"))
                    .role(gpui_kit::Role::Button)
                    .aria_label(format!("Open {title} in a streaming service, {more} more"))
                    .rounded_sm()
                    .px(px(5.))
                    .cursor_pointer()
                    .flex_shrink_0()
                    .bg(rgb(style::BG_RAISED))
                    .text_color(rgb(style::FG_PRIMARY))
                    .hover(|d| d.bg(rgb(style::BG_HOVER)))
                    .child(format!("+{more}"))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        cx.stop_propagation();
                        v.open(Dialog::Services, w, cx);
                        v.inspector.service_album = Some(target.clone());
                    }))
                    .test_support(),
            );
        }
        bar
    }
    pub(super) fn service(&mut self, url: &str, w: &Window, cx: &mut Context<'_, Self>) {
        let app = self
            .page
            .as_ref()
            .is_some_and(|p| p.defaults["linkTarget"] == "app");
        if let Some((destination, fallback)) = destinations(url, app) {
            Self::launch(destination, fallback, w, cx);
        } else {
            self.message = Some("Check this service link.".into());
            cx.notify();
        }
    }
    fn launch(destination: String, fallback: Option<String>, w: &Window, cx: &Context<'_, Self>) {
        let task = cx.background_spawn(async move { launch(&destination) });
        cx.spawn_in(w, async move |view, cx| {
            if !task.await {
                let _ = view.update_in(cx, |v, w, cx| {
                    if let Some(url) = fallback {
                        v.inspector.fallback = Some(url);
                        if v.dialog.is_none() {
                            v.open(Dialog::Browser, w, cx);
                        }
                    } else {
                        v.message = Some("Couldn’t open the browser.".into());
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
    pub(super) fn browser(body: Div, cx: &Context<'_, Self>) -> Div {
        body.child(note(
            "The app didn’t open. You can open the same release on the web.",
        ))
        .child(
            button("Open in browser")
                .child("Open in browser")
                .on_click(cx.listener(|v, _, w, cx| {
                    v.close(w, cx);
                    if let Some(url) = v.inspector.fallback.take() {
                        Self::launch(url, None, w, cx);
                    }
                }))
                .test_support(),
        )
    }
    pub(super) fn service_list(p: &Page, id: &str, cx: &Context<'_, Self>) -> Div {
        let mut list = div().flex().flex_col().w_full().gap(px(2.));
        let Some(links) = p.links.get(id) else {
            return list.child(note("No links yet."));
        };
        for link in links {
            let name = label(&link.service);
            let url = link.url.clone();
            list = list.child(
                button(name)
                    .px(px(6.))
                    .justify_between()
                    .text_color(rgb(style::FG_PRIMARY))
                    .child(name)
                    .child(style::icon("ExternalLink", style::FG_TERTIARY).size(px(13.)))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if v.dialog == Some(Dialog::Services) {
                            v.close(w, cx);
                        }
                        v.service(&url, w, cx);
                    }))
                    .test_support(),
            );
        }
        list
    }
    pub(super) fn chooser(&self, body: Div, cx: &Context<'_, Self>) -> Div {
        if let Some(p) = &self.page
            && let Some(id) = self
                .inspector
                .service_album
                .as_ref()
                .or_else(|| p.order.get(self.active_index(p)))
            && p.albums.contains_key(id)
        {
            return body.child(Self::service_list(p, id, cx));
        }
        body.child(note("Select an album first."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[gpui_kit::test]
    fn more_services_keeps_the_selected_album(cx: &mut gpui_kit::TestAppContext) {
        let run = check_more(cx);
        assert!(run.is_ok(), "{run:?}");
    }

    fn check_more(cx: &mut gpui_kit::TestAppContext) -> anyhow::Result<()> {
        use anyhow::Context as _;
        use gpui_kit::test::TestWindowExt as _;
        let (shell, window, _events) = super::super::tests::demo_window(cx, false)?;
        cx.update_window(window, |_, w, cx| -> anyhow::Result<()> {
            let page = shell.read(cx).page.as_ref().context("list")?;
            let first = page.order[0].clone();
            let other = page.order[1].clone();
            shell.update(cx, |v, cx| {
                // Force the compact case independently of the test font metrics.
                v.service_widths
                    .captions
                    .values_mut()
                    .for_each(|n| *n = 500.);
                v.activate(&first, w, cx);
            });
            w.render_frame(cx);
            w.click(format!("more-services-{other}"), cx);
            w.render_frame(cx);
            let view = shell.read(cx);
            assert!(view.dialog == Some(Dialog::Services));
            assert_eq!(view.inspector.service_album.as_ref(), Some(&other));
            assert_eq!(view.nav.current.selection.as_ref(), Some(&first));
            w.press("escape", cx);
            w.press("o", cx);
            let view = shell.read(cx);
            assert!(view.dialog == Some(Dialog::Services));
            assert!(view.inspector.service_album.is_none());
            assert_eq!(view.nav.current.selection.as_ref(), Some(&first));
            Ok(())
        })?
    }

    #[test]
    fn widths_fit_keeps_unknown_and_trailing_services() {
        let mut captions = std::collections::HashMap::new();
        captions.insert("Spotify", 60.);
        captions.insert("Other service", 88.);
        captions.insert("Tidal", 48.);
        let widths = Widths {
            captions,
            digit: 7.,
        };
        let links: Vec<tonaris_sync::core::wire::Link> = serde_json::from_value(serde_json::json!([
            {"id":"1","albumId":"a","service":"deezer","url":"https://example.org/1","createdAt":"2026-01-01T00:00:00Z"},
            {"id":"2","albumId":"a","service":"tidal","url":"https://tidal.com/browse/album/1","createdAt":"2026-01-01T00:00:00Z"}
        ]))
        .unwrap_or_default();
        assert_eq!(widths.fit(&links, 200.), 2);
        assert_eq!(widths.fit(&links, 130.), 1);
    }

    #[test]
    fn launcher_stays_on_the_same_release() {
        let url = "https://open.spotify.com/album/42xxsfm4FFyeL8ncoCEXQk";
        assert_eq!(destinations(url, false), Some((url.to_owned(), None)));
        assert_eq!(
            destinations(url, true),
            Some((
                "spotify:album:42xxsfm4FFyeL8ncoCEXQk".into(),
                Some(url.to_owned())
            ))
        );
        assert_eq!(destinations("file:///example", true), None);
        let video = "https://music.youtube.com/playlist?list=PL123456789012345678901234567890";
        assert!(
            destinations(video, true).is_some_and(|(target, fallback)| fallback.is_none()
                && target.starts_with("https://music.youtube.com/"))
        );
    }
}
