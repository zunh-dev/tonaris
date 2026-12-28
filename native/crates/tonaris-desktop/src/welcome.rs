use crate::{
    auth,
    startup::{Action, Screen, WindowState},
    style,
};
use gpui_cn::Button;
use gpui_kit::Entity;
use gpui_kit::{Div, FontWeight, Task, Window, div, prelude::*, px, rgb, svg};
use tokio::sync::mpsc;
use tonaris_sync::{CollectionSnapshot, Status};

pub struct Desktop {
    screen: Screen,
    browse: Option<Entity<crate::browse::Browse>>,
    actions: mpsc::UnboundedSender<Action>,
    _updates: Task<()>,
}
impl Desktop {
    pub fn new(state: WindowState, w: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let mut screens = state.screens;
        let screen = screens.borrow_and_update().clone();
        let actions = state.actions;
        let browse = browser(&screen, &actions, w, cx);
        let updates = cx.spawn_in(w, async move |view, cx| {
            while screens.changed().await.is_ok() {
                let next = screens.borrow_and_update().clone();
                if view
                    .update_in(cx, |v, w, cx| {
                        if let (Screen::Library { copy, .. }, Some(browser)) = (&next, &v.browse) {
                            browser.update(cx, |b, cx| b.update_copy(copy.clone(), cx));
                        } else {
                            v.browse = browser(&next, &v.actions, w, cx);
                        }
                        v.screen = next;
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            actions,
            browse,
            screen,
            _updates: updates,
        }
    }

    fn action(&self, label: &'static str, action: Action) -> Button {
        let sender = self.actions.clone();
        Button::new(label)
            .label(label)
            .ghost()
            .h(px(32.))
            .text_size(px(13.))
            .tab_stop(true)
            .text_color(rgb(style::FG_SECONDARY))
            .on_click(move |_, _, _| {
                let _ = sender.send(action.clone());
            })
    }
    fn primary(&self, label: &'static str, action: Action) -> Button {
        self.action(label, action)
            .primary()
            .w_full()
            .bg(rgb(style::ACCENT_FILL))
            .text_color(rgb(style::ON_ACCENT))
    }
    fn legal(&self) -> Div {
        div()
            .flex()
            .items_center()
            .justify_center()
            .child(self.action("Terms", Action::Terms))
            .child(div().text_color(rgb(style::FG_TERTIARY)).child("·"))
            .child(self.action("Privacy", Action::Privacy))
    }
    fn gate(&self) -> Div {
        let card = div()
            .flex()
            .flex_col()
            .items_center()
            .w(px(400.))
            .max_h_full()
            .gap(px(16.))
            .child(mark());
        let content = match &self.screen {
            Screen::Starting => card.child(note("Opening Tonaris…")),
            Screen::Welcome(notice) => card
                .child(note("Keep your albums together, wherever you listen."))
                .when_some(*notice, |d, fault| d.child(note(fault.message())))
                .child(self.primary("Sign in with browser", Action::SignIn)),
            Screen::Waiting => card
                .child(note("Finish signing in in your browser."))
                .child(self.primary("Open browser again", Action::Again))
                .child(self.action("Cancel", Action::Cancel)),
            Screen::Retry(error) => card
                .child(note(error.message()))
                .child(self.primary("Try again", Action::Retry)),
            Screen::Update(required) => card
                .child(title("Update Tonaris"))
                .child(note(format!(
                    "You have {}. Install version {} or later to continue.",
                    env!("CARGO_PKG_VERSION"),
                    required
                )))
                .child(self.primary("Download update", Action::Download))
                .child(self.action("Check again", Action::Retry)),
            Screen::Terms => card
                .child(title("Terms of use"))
                .child(note(format!("Updated {}", auth::version())))
                .child(
                    div()
                        .id("terms-text")
                        .w_full()
                        .max_h(px(320.))
                        .min_h(px(90.))
                        .overflow_y_scroll()
                        .bg(rgb(style::BG_PANEL))
                        .border_1()
                        .border_color(rgb(style::BORDER_SUBTLE))
                        .rounded_md()
                        .p(px(16.))
                        .text_color(rgb(style::FG_SECONDARY))
                        .line_height(px(20.))
                        .child(auth::TERMS.split_once('\n').map_or("", |(_, text)| text)),
                )
                .child(self.primary("Agree and continue", Action::Agree))
                .child(self.action("Sign out", Action::SignOut)),
            Screen::Discard => card
                .child(title("Discard unsaved changes?"))
                .child(note(
                    "Signing out removes unsent edits and drafts from this device.",
                ))
                .child(self.primary("Keep working", Action::Cancel))
                .child(self.action("Discard and sign out", Action::Discard)),
            Screen::Library {
                copy,
                name,
                demo,
                offline,
            } => return self.collection(copy, name, demo.is_some(), *offline),
        };
        content.child(self.legal())
    }

    fn preview(&self, copy: &CollectionSnapshot) -> Option<Div> {
        use crate::backend::DemoBackend;
        use gpui_kit::{Image, ImageFormat, img};
        use serde_json::json;
        use tonaris_sync::core::{
            order,
            wire::{Album, SortDir, SortMode},
        };
        let list = copy
            .all("container")
            .ok()?
            .iter()
            .find(|r| r["name"] == "Late night")?
            .clone();
        let id = list["id"].as_str()?;
        let view = copy.record::<serde_json::Value>("view", id).ok()??;
        let descending = view["sortDir"] == "desc";
        let albums = copy
            .group("membership", id)
            .ok()?
            .iter()
            .filter_map(|m| copy.record::<Album>("album", m["albumId"].as_str()?).ok()?)
            .collect::<Vec<_>>();
        let mut rows: Vec<_> = albums.iter().collect();
        let dir = if descending {
            SortDir::Desc
        } else {
            SortDir::Asc
        };
        order::albums(&mut rows, &SortMode::Year, &dir, &order::Keys::default());
        let covers = rows.into_iter().filter_map(|a| {
            let bytes = DemoBackend::cover(a.artwork_url.as_deref()?)?;
            Some(
                img(std::sync::Arc::new(Image::from_bytes(
                    ImageFormat::Webp,
                    bytes.to_vec(),
                )))
                .size(px(91.))
                .rounded_md(),
            )
        });
        let toggle=serde_json::from_value(json!({"name":"view.set","mutationId":"preview","args":{"viewKey":id,"sortMode":"year","sortDir":if descending{"asc"}else{"desc"}},"base":{"sortMode":view["sortMode"],"sortDir":view["sortDir"]}})).ok()?;
        Some(
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(title("Late night"))
                        .child(self.action(
                            if descending {
                                "Newest first"
                            } else {
                                "Oldest first"
                            },
                            Action::Edit(vec![toggle]),
                        )),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .gap(px(12.))
                        .children(covers),
                ),
        )
    }

    fn collection(&self, copy: &CollectionSnapshot, name: &str, demo: bool, offline: bool) -> Div {
        let column = div()
            .flex()
            .flex_col()
            .items_center()
            .w(px(400.))
            .gap(px(16.))
            .child(mark());
        let mut content = if copy.seq.is_none() {
            let status = match copy.status {
                Status::Reconnecting => "Waiting for a connection…",
                _ => "Opening your collection…",
            };
            column
                .child(note(status))
                .child(self.action("Retry", Action::Retry))
        } else {
            let count = copy.album_count().unwrap_or_default();
            let mut ready = column.child(title(format!("{name} · {count} albums")));
            if demo {
                ready = ready.child(note("Demo · Changes last until you close this window."));
                if let Some(preview) = self.preview(copy) {
                    ready = ready.child(preview);
                }
            } else if offline {
                ready = ready
                    .child(note(last_sync(copy)))
                    .child(self.action("Reconnect", Action::Retry));
            }
            ready.children(self.browse.clone())
        };
        if !demo {
            content = content
                .child(self.action("Sign out", Action::SignOut))
                .child(self.legal());
        }
        content
    }
}
fn browser(
    screen: &Screen,
    actions: &mpsc::UnboundedSender<Action>,
    w: &mut Window,
    cx: &mut Context<'_, Desktop>,
) -> Option<Entity<crate::browse::Browse>> {
    if let Screen::Library { copy, demo, .. } = screen {
        Some(cx.new(|cx| {
            crate::browse::Browse::new(copy.clone(), demo.clone(), actions.clone(), w, cx)
        }))
    } else {
        None
    }
}

fn last_sync(copy: &CollectionSnapshot) -> String {
    let Some(t) = copy
        .last_sync
        .and_then(|t| time::OffsetDateTime::from_unix_timestamp(t).ok())
    else {
        return "Offline · Showing your saved collection.".into();
    };
    format!(
        "Offline · Last synced {} {} at {:02}:{:02} UTC",
        t.day(),
        t.month(),
        t.hour(),
        t.minute()
    )
}
fn mark() -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(9.))
        .text_color(rgb(style::FG_PRIMARY))
        .child(
            svg()
                .data(include_bytes!("../assets/chorus.svg"))
                .w(px(36.))
                .h(px(27.))
                .text_color(rgb(style::FG_PRIMARY)),
        )
        .child(
            div()
                .font_weight(FontWeight(665.))
                .text_size(px(32.))
                .child("Tonaris"),
        )
}
fn title(text: impl Into<String>) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(18.))
        .child(text.into())
}
fn note(text: impl Into<String>) -> Div {
    div()
        .text_center()
        .line_height(px(20.))
        .text_color(rgb(style::FG_SECONDARY))
        .child(text.into())
}
impl Render for Desktop {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .bg(rgb(style::BG_APP))
            .font_family("Inter Variable")
            .text_size(px(13.))
            .text_color(rgb(style::FG_PRIMARY))
            .child(self.gate())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{TestAppContext, size, test::TestWindowExt as _};
    use tokio::sync::watch;

    #[gpui_kit::test]
    fn startup_controls(cx: &mut TestAppContext) {
        assert!(cx.update(crate::init).is_ok());
        for (screen, label) in [
            (Screen::Welcome(None), "Sign in with browser"),
            (Screen::Waiting, "Cancel"),
            (Screen::Update("9.0.0".into()), "Download update"),
            (Screen::Terms, "Agree and continue"),
            (Screen::Discard, "Keep working"),
            (Screen::Retry(auth::Fault::Keyring), "Try again"),
        ] {
            let (actions, mut events) = mpsc::unbounded_channel();
            let (_send, screens) = watch::channel(screen);
            let window = cx.open_window(size(px(960.), px(680.)), |w, cx| {
                let view = cx.new(|cx| Desktop::new(WindowState { actions, screens }, w, cx));
                gpui_kit::base::Root::new(view, w, cx)
            });
            assert!(
                cx.update_window(window.into(), |_, w, cx| {
                    w.render_frame(cx);
                    assert_eq!(w.find_all(label).len(), 1);
                    w.click(label, cx);
                })
                .is_ok()
            );
            assert!(events.try_recv().is_ok());
        }
    }
}
