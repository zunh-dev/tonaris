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
    workspace: Option<Entity<crate::workspace::Workspace>>,
    actions: mpsc::UnboundedSender<Action>,
    _updates: Task<()>,
}
impl Desktop {
    pub fn new(state: WindowState, w: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        // Base reads Reduce Motion on startup. macOS can change it while we are away.
        #[cfg(target_os = "macos")]
        cx.observe_window_activation(w, |_, w, cx| {
            if w.is_window_active() {
                gpui_kit::base::apply_system_reduce_motion(cx);
            }
        })
        .detach();
        let mut screens = state.screens;
        let screen = screens.borrow_and_update().clone();
        let actions = state.actions;
        let workspace = create_workspace(&screen, &actions, w, cx);
        let updates = cx.spawn_in(w, async move |view, cx| {
            while screens.changed().await.is_ok() {
                let next = screens.borrow_and_update().clone();
                if view
                    .update_in(cx, |v, w, cx| {
                        if let (Screen::Library(library), Some(workspace)) = (&next, &v.workspace)
                            && library.copy.seq.is_some()
                        {
                            workspace.update(cx, |b, cx| b.receive(library.clone(), cx));
                        } else if !matches!(next, Screen::Discard) {
                            v.workspace = create_workspace(&next, &v.actions, w, cx);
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
            workspace,
            screen,
            _updates: updates,
        }
    }

    pub fn ready(&self, cx: &gpui_kit::App) -> Option<&'static str> {
        match &self.screen {
            Screen::Welcome(None) => Some("Welcome ready"),
            Screen::Library(_) if self.workspace.as_ref().is_some_and(|v| v.read(cx).ready()) => {
                Some("Collection ready")
            }
            _ => None,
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
                        .child(style::label(
                            auth::TERMS.split_once('\n').map_or("", |(_, text)| text),
                        )),
                )
                .child(self.primary("Agree and continue", Action::Agree))
                .child(self.action("Sign out", Action::SignOut)),
            Screen::Deletion(status) => match status {
                crate::deletion::Status::Deleting => card
                    .child(title("Deleting your account…"))
                    .child(note("Sign-ins have ended. Removing your collection.")),
                crate::deletion::Status::Deleted => card
                    .child(title("Your account has been deleted."))
                    .child(self.primary("Done", Action::Cancel)),
                crate::deletion::Status::Failed => card
                    .child(title("Deletion failed."))
                    .child(self.primary("Retry deletion", Action::Retry)),
                crate::deletion::Status::Unknown => card
                    .child(note("Couldn’t check progress."))
                    .child(self.primary("Check again", Action::Retry)),
            },
            Screen::Discard => card
                .child(title("Discard unsaved changes?"))
                .child(note(
                    "Signing out removes unsent edits and drafts from this device.",
                ))
                .child(self.primary("Keep working", Action::Cancel))
                .child(self.action("Discard and sign out", Action::Discard)),
            Screen::Library(library) => card
                .child(note(if library.copy.status == Status::Reconnecting {
                    "Waiting for a connection…"
                } else {
                    "Opening your collection…"
                }))
                .child(self.action("Retry", Action::Retry))
                .child(self.action("Sign out", Action::SignOut)),
        };
        content.child(self.legal())
    }
}
fn create_workspace(
    screen: &Screen,
    actions: &mpsc::UnboundedSender<Action>,
    w: &mut Window,
    cx: &mut Context<'_, Desktop>,
) -> Option<Entity<crate::workspace::Workspace>> {
    if let Screen::Library(library) = screen
        && library.copy.seq.is_some()
    {
        Some(cx.new(|cx| crate::workspace::Workspace::new(library.clone(), actions.clone(), w, cx)))
    } else {
        None
    }
}

pub fn last_sync(copy: &CollectionSnapshot) -> String {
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
        .child(style::label(text))
}
fn note(text: impl Into<String>) -> Div {
    div()
        .text_center()
        .line_height(px(20.))
        .text_color(rgb(style::FG_SECONDARY))
        .child(style::label(text))
}
impl Render for Desktop {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        style::begin_labels();
        let frame = div()
            .size_full()
            .bg(rgb(style::BG_APP))
            .font_family(style::UI)
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(rgb(style::FG_PRIMARY));
        if let Some(workspace) = &self.workspace
            && !matches!(self.screen, Screen::Discard)
        {
            return frame.child(workspace.clone());
        }
        frame
            .key_context("Dialog")
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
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
