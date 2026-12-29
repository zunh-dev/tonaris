use super::{
    Dialog, Workspace,
    content::{heading, note},
    toolbar::button,
};
use crate::{
    startup::Action,
    style::{self, icon},
};
use gpui_cn::{Input, InputState};
use gpui_kit::App;
use gpui_kit::TestSupportExt as _;
use gpui_kit::{Div, Entity, MouseButton, Window, div, prelude::*, px, rgb};
use serde_json::json;
use tonaris_sync::core::{
    ids::Ids,
    import::validate_album,
    wire::{CommandAlbumImportArgsDetails, Mutation},
};

pub(super) struct Form {
    fields: [Entity<InputState>; 3],
    error: bool,
    pub(super) destination: Option<String>,
}
impl Form {
    pub(super) fn new(w: &mut Window, cx: &mut App) -> Self {
        Self {
            fields: ["Title", "Artist", "Original year"]
                .map(|label| cx.new(|cx| InputState::new(w, cx).placeholder(label))),
            error: false,
            destination: None,
        }
    }
    pub(super) fn focus(&self, w: &mut Window, cx: &mut App) {
        self.fields[0].update(cx, |field, cx| field.focus(w, cx));
    }
    #[cfg(test)]
    pub(super) fn fill(&self, w: &mut Window, cx: &mut App) {
        for (field, text) in self.fields.iter().zip(["Example", "Artist", "2000"]) {
            field.update(cx, |f, cx| f.set_value(text, w, cx));
        }
    }
    fn create(&self, list: Option<&str>, cx: &App) -> Option<Mutation> {
        let [title, artist_credit, year] = self
            .fields
            .each_ref()
            .map(|field| field.read(cx).value().trim().to_owned());
        let details = CommandAlbumImportArgsDetails {
            title,
            artist_credit,
            original_year: year.parse().ok(),
            recording_year_start: None,
            recording_year_end: None,
            release_type: None,
            is_live: None,
        };
        validate_album(&details, None).ok()?;
        let mut ids = Ids::default();
        let mut args = serde_json::to_value(details).ok()?;
        args["id"] = ids.generate().ok()?.to_string().into();
        if let Some(id) = list {
            args["listId"] = id.into();
        }
        serde_json::from_value(json!({"name":"album.create","args":args,"mutationId":ids.generate().ok()?.to_string()})).ok()
    }
}
impl Workspace {
    pub(super) fn add(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_add() || self.form.destination.as_ref() != Some(&self.nav.current.id) {
            self.close(w, cx);
            return;
        }
        let list = (self.nav.current.id != "unsorted").then_some(self.nav.current.id.as_str());
        if let Some(edit) = self.form.create(list, cx) {
            self.send(Action::Edit(vec![edit]));
            self.close(w, cx);
        } else {
            self.form.error = true;
            cx.notify();
        }
    }
    fn account(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        body = body.child(heading(self.library.name.clone()));
        if self.library.demo.is_some() {
            body = body.child(note("Demo · Changes last until you close this window."));
        }
        for (label, action) in [
            ("Terms", Action::Terms),
            ("Privacy", Action::Privacy),
            ("Help", Action::Help),
            ("Sign out", Action::SignOut),
        ] {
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
    pub(super) fn popup(&self, kind: Dialog, cx: &Context<'_, Self>) -> Div {
        let (title, width) = match kind {
            Dialog::Index => ("Go to album", 410.),
            Dialog::Position => ("Move to position", 300.),
            Dialog::Manual => ("Rearrange items", 300.),
            Dialog::Services => ("Open in", 320.),
            Dialog::Browser => ("Couldn’t open app", 340.),
            Dialog::Artwork => ("Find artwork", 510.),
            Dialog::Groups => ("Release type", 280.),
            Dialog::Description => ("Description", 500.),
            Dialog::Search => ("Search", 460.),
            Dialog::Path => ("Path", 380.),
            Dialog::Account => ("Account", 300.),
            Dialog::Add => ("Add albums", 380.),
            Dialog::Display => ("Display", 280.),
            Dialog::More => ("More actions", 300.),
        };
        let body = self.popup_body(kind, cx);
        let card = div()
            .occlude()
            .track_focus(&self.dialog_focus)
            .key_context("Dialog")
            .w(px(width))
            .max_h_full()
            .flex()
            .flex_col()
            .bg(rgb(style::BG_RAISED))
            .border_1()
            .border_color(rgb(style::BORDER_SUBTLE))
            .rounded_lg()
            .shadow_lg()
            .p(px(16.))
            .gap(px(12.))
            .child(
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
            .child(
                div()
                    .id("dialog-body")
                    .track_scroll(&self.dialog_scroll)
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            );
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .flex_col()
            .pt(px(56.))
            .pb(px(20.))
            .px(px(12.))
            .items_center()
            .when(kind == Dialog::Display, gpui_kit::Styled::items_end)
            .when(kind == Dialog::Account, gpui_kit::Styled::items_start)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _, w, cx| v.close(w, cx))),
            )
            .child(card)
    }
    fn popup_body(&self, kind: Dialog, cx: &Context<'_, Self>) -> Div {
        let mut body = div().flex().flex_col().gap(px(8.)).w_full();
        match kind {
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
            Dialog::Search => body.child(self.browse.clone()),
            Dialog::Account => self.account(body, cx),
            Dialog::Display => self.display(body, cx),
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
            Dialog::Add => {
                for (field, label) in
                    self.form
                        .fields
                        .iter()
                        .zip(["Title", "Artist", "Original year"])
                {
                    body = body.child(Input::new(field).id(label).accessibility_label(label));
                }
                body.key_context("Input")
                    .when(self.form.error, |d| {
                        d.child(note("Check the title, artist and year."))
                    })
                    .child(
                        button("Add album")
                            .h(px(32.))
                            .child("Add album")
                            .bg(rgb(style::BG_SELECTED))
                            .on_click(cx.listener(|v, _, w, cx| v.add(w, cx))),
                    )
            }
        }
    }
}
