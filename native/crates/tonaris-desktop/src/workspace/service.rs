use super::{Dialog, Workspace, content::note, page::Page, toolbar::button};
use crate::{startup::launch, style};
use gpui_kit::{Div, TestSupportExt as _, Window, div, prelude::*, px, rgb};
use tonaris_sync::core::{
    links::{app_link, parse_link},
    wire::Service,
};

pub(super) const fn names(service: &Service) -> (&'static str, &'static str) {
    match service {
        Service::Spotify => ("Spotify", "Sp"),
        Service::AppleMusic => ("Apple Music", "AM"),
        Service::Qobuz => ("Qobuz", "Q"),
        Service::Tidal => ("Tidal", "Ti"),
        Service::YoutubeMusic => ("YouTube Music", "YT"),
        Service::Unknown(_) => ("Other service", "?"),
    }
}

pub(super) const fn label(service: &Service) -> &'static str {
    names(service).0
}
fn destinations(url: &str, app: bool) -> Option<(String, Option<String>)> {
    let web = parse_link(url).ok()?.url;
    if app && let Some(scheme) = app_link(&web) {
        return Some((scheme, Some(web)));
    }
    Some((web, None))
}

impl Workspace {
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
            && let Some(id) = p.order.get(self.active_index(p))
        {
            return body.child(Self::service_list(p, id, cx));
        }
        body.child(note("Select an album first."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
