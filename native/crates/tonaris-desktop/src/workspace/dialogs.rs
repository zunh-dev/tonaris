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
    fn sort(&mut self, descending: bool, w: &mut Window, cx: &mut Context<'_, Self>) {
        let key = &self.nav.current.id;
        let view = self.view();
        let albums = self.catalog.items[key].albums();
        if let Ok(id) = Ids::default().generate()
            && let Ok(edit) = serde_json::from_value(json!({
                "name":"view.set","mutationId":id.to_string(),"args":{"viewKey":key,"sortMode":if albums{"year"}else{"name"},"sortDir":if descending{"desc"}else{"asc"}},"base":{"sortMode":view["sortMode"],"sortDir":view["sortDir"]}
            }))
        {
            self.send(Action::Edit(vec![edit]));
        }
        self.close(w, cx);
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
                        v.send(action.clone());
                        v.close(w, cx);
                    }))
                    .test_support(),
            );
        }
        body
    }

    fn display(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let item = &self.catalog.items[&self.nav.current.id];
        if (item.kind.is_some() || matches!(item.id.as_str(), "root" | "unsorted"))
            && !item.id.starts_with("shared/")
        {
            let (asc, desc) = if item.albums() {
                ("Oldest first", "Newest first")
            } else {
                ("Name A to Z", "Name Z to A")
            };
            for (label, direction) in [(asc, false), (desc, true)] {
                body = body.child(
                    button(label)
                        .justify_start()
                        .px(px(8.))
                        .child(label)
                        .on_click(cx.listener(move |v, _, w, cx| v.sort(direction, w, cx))),
                );
            }
        }
        body.child(
            button("Toggle sidebar")
                .justify_start()
                .px(px(8.))
                .child(if self.device.sidebar_hidden {
                    "Show sidebar"
                } else {
                    "Toggle sidebar"
                })
                .on_click(cx.listener(|v, _, w, cx| {
                    v.close(w, cx);
                    v.toggle_sidebar(w, cx);
                })),
        )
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
                    v.toggle_panel(cx);
                })),
        )
    }
    pub(super) fn popup(&self, kind: Dialog, cx: &Context<'_, Self>) -> Div {
        let (title, width) = match kind {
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
