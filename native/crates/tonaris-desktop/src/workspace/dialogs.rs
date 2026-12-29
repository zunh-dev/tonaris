use super::{
    Dialog, Workspace,
    content::{heading, note},
    toolbar::button,
};
use crate::{
    startup::Action,
    style::{self, icon},
};
use gpui_kit::TestSupportExt as _;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::{Div, MouseButton, div, prelude::*, px, rgb};
use serde_json::json;
impl Workspace {
    fn account(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        body = body
            .child(heading(self.settings.name(&self.library.name)))
            .child(
                button("Open settings")
                    .child("Settings…")
                    .on_click(cx.listener(|v, _, w, cx| {
                        v.close(w, cx);
                        v.select_area(super::settings::Area::Preferences, w, cx);
                    }))
                    .test_support(),
            );
        if self.library.demo.is_some() {
            body = body.child(note("Demo · Changes last until you close this window."));
        }
        let board = self
            .library
            .artwork
            .as_ref()
            .and_then(|r| r.endpoints.feedback.as_ref());
        for (label, action) in board
            .map(|url| ("Feedback and ideas", Action::Feedback(url.clone())))
            .into_iter()
            .chain([
                ("Terms", Action::Terms),
                ("Privacy", Action::Privacy),
                ("Help", Action::Help),
                ("Sign out", Action::SignOut),
            ])
        {
            if matches!(action, Action::SignOut) && self.library.demo.is_some() {
                continue;
            }
            body = body.child(
                button(label)
                    .justify_start()
                    .px(px(8.))
                    .child(label)
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if matches!(action, Action::SignOut) && v.has_drafts(cx) {
                            v.send(Action::SignOutWithDraft);
                        } else {
                            v.send(action.clone());
                        }
                        v.close(w, cx);
                    }))
                    .test_support(),
            );
        }
        body
    }

    fn more(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        for (name, target) in [
            ("Search", Dialog::Search),
            ("Path", Dialog::Path),
            ("Add albums", Dialog::Add),
            ("Account", Dialog::Account),
        ] {
            if target == Dialog::Add && !self.can_add() {
                continue;
            }
            body = body.child(
                button(name)
                    .child(name)
                    .on_click(cx.listener(move |v, _, w, cx| v.open(target, w, cx))),
            );
        }
        for (name, forward) in [("Back", false), ("Forward", true)] {
            body = body.child(button(name).child(name).on_click(
                cx.listener(move |v, _, w, cx| v.navigate(w, cx, |nav| nav.step(forward))),
            ));
        }
        body.child(
            button("Panel")
                .child("Panel")
                .on_click(cx.listener(|v, _, w, cx| {
                    v.close(w, cx);
                    v.toggle_panel(w, cx);
                })),
        )
    }
    fn dialog_layout(&self, kind: Dialog) -> (&'static str, f32) {
        match kind {
            Dialog::Sharing => (self.sharing.title(), 550.),
            Dialog::Review => ("Review change", 480.),
            Dialog::Field => (self.field_title(), 480.),
            Dialog::Manage => (self.manage_title(), 500.),
            Dialog::Index => ("Go to album", 410.),
            Dialog::Position => ("Move to position", 300.),
            Dialog::Manual => ("Rearrange items", 300.),
            Dialog::Services => ("Open in", 320.),
            Dialog::Browser => ("Couldn’t open app", 340.),
            Dialog::Artwork => ("Find artwork", 510.),
            Dialog::Groups => ("Release type", 280.),
            Dialog::Description => ("Description", 500.),
            Dialog::Shortcuts => ("Keyboard shortcuts", 400.),
            Dialog::Search => ("Search", 600.),
            Dialog::Path => ("Path", 380.),
            Dialog::Account => ("Account", 300.),
            Dialog::Add => ("Add albums", 560.),
            Dialog::Display => ("Display", 280.),
            Dialog::ListActions => ("List actions", 238.),
            Dialog::More => ("More actions", 300.),
        }
    }

    pub(super) fn popup(&self, kind: Dialog, cx: &Context<'_, Self>) -> Div {
        let (title, width) = self.dialog_layout(kind);
        let body = self.popup_body(kind, cx);
        let card = div()
            .id("popup")
            .role(gpui_kit::Role::Dialog)
            .aria_label(title)
            .a11y_synthetic_children(|b| b.parent_node().set_modal())
            .occlude()
            .track_focus(&self.dialog_focus)
            .key_context("Dialog")
            .w(px(width))
            .max_w_full()
            .max_h_full()
            .flex()
            .flex_col()
            .bg(rgb(style::BG_RAISED))
            .border_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .rounded_lg()
            .shadow_lg()
            .p(px(if kind == Dialog::ListActions { 6. } else { 16. }))
            .gap(px(12.))
            .when(kind != Dialog::ListActions, |card| {
                card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(heading(title))
                        .child(
                            button("Close dialog")
                                .w(px(28.))
                                .child(icon("X", style::FG_SECONDARY))
                                .on_click(cx.listener(|v, _, w, cx| v.close(w, cx))),
                        ),
                )
            })
            .child(
                div()
                    .id("dialog-body")
                    .track_scroll(&self.dialog_scroll)
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            )
            .when(kind == Dialog::Add, |card| {
                card.children(self.add_actions(cx))
            });
        div()
            .absolute()
            .inset_0()
            .when(
                matches!(
                    kind,
                    Dialog::Sharing
                        | Dialog::Manage
                        | Dialog::Add
                        | Dialog::Field
                        | Dialog::Search
                        | Dialog::Review
                ),
                |d| d.bg(gpui_kit::rgba((style::BG_APP << 8) | 0x99)),
            )
            .occlude()
            .flex()
            .flex_col()
            .pt(px(if kind == Dialog::ListActions {
                94.
            } else {
                56.
            }))
            .pb(px(20.))
            .px(px(12.))
            .items_center()
            .when(
                matches!(kind, Dialog::Review | Dialog::Display | Dialog::ListActions),
                gpui_kit::Styled::items_end,
            )
            .when(kind == Dialog::Account, gpui_kit::Styled::items_start)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _, w, cx| v.close(w, cx))),
            )
            // The trap supplies the AccessKit node ID. Reusing it for another
            // dialog can make Orca announce the previous dialog's title.
            .child(card.focus_trap(format!("modal-{title}"), &self.dialog_focus))
    }
    fn popup_body(&self, kind: Dialog, cx: &Context<'_, Self>) -> Div {
        let mut body = div().flex().flex_col().gap(px(8.)).w_full();
        match kind {
            Dialog::Sharing => self.sharing_body(body, cx),
            Dialog::Review => self.conflict_body(body, cx),
            Dialog::Field => self.field_body(body, cx),
            Dialog::Manage => self.manage_body(body, cx),
            Dialog::Index | Dialog::Position => self.index_form(body, cx),
            Dialog::Browser => Self::browser(body, cx),
            Dialog::Services => self.chooser(body, cx),
            Dialog::Artwork => self.art_picker(body, cx),
            Dialog::Groups => {
                if let Some(p) = &self.page {
                    for (name, _) in &p.sections {
                        if !name.is_empty() {
                            body = body.child(self.group_heading(name, p.counts[name], cx));
                        }
                    }
                }
                body
            }
            Dialog::Manual => body.child(note("Rearranging needs manual order.")).child(
                button("Switch to manual order")
                    .child("Switch to manual order")
                    .on_click(cx.listener(|v, _, w, cx| {
                        if let Some(p) = &v.page {
                            v.submit(p.update(json!({"sortMode":"manual","sortDir":p.dir})));
                        }
                        v.close(w, cx);
                    }))
                    .test_support(),
            ),
            Dialog::Description => body.child(super::markdown::render(
                "expanded",
                &self.inspector.description,
            )),
            Dialog::Shortcuts => Self::shortcuts(body),
            Dialog::Search => self.palette_body(cx),
            Dialog::Account => self.account(body, cx),
            Dialog::Display => self.display(body, cx),
            Dialog::ListActions => self.list_actions(body, cx),
            Dialog::More => self.more(body, cx),
            Dialog::Path => {
                for (i, item) in self
                    .catalog
                    .path(&self.nav.current.id)
                    .into_iter()
                    .enumerate()
                {
                    let id = item.id.clone();
                    body = body.child(
                        div()
                            .id(format!("path-{id}"))
                            .when(self.path_cursor == i, |d| {
                                d.rounded_md().bg(rgb(style::BG_SELECTED))
                            })
                            .flex()
                            .items_center()
                            .p(px(6.))
                            .gap(px(8.))
                            .hover(|d| d.bg(rgb(style::BG_HOVER)))
                            .cursor_pointer()
                            .child(icon(&item.icon, item.color))
                            .child(item.name.clone())
                            .on_click(cx.listener(move |v, _, w, cx| v.go(&id, w, cx))),
                    );
                }
                body
            }
            Dialog::Add => self.add_dialog(body, cx),
        }
    }
}
