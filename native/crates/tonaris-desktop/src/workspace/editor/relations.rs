//! Expose a link field or list picker only while the person uses it.
use super::{Editor, Stream, Workspace, label, page};
use crate::{
    startup::Action,
    style::{self, icon},
    workspace::{
        capture::command,
        controls::{column, line, muted},
        inspector::section,
        organize::inverse,
        toolbar::button,
    },
};
use gpui_kit::{Context, Div, Stateful, TestSupportExt as _, Window, div, prelude::*, px, rgb};
use serde_json::json;
use tonaris_sync::core::wire::{Mutation, Service};

pub(in crate::workspace) fn small(id: String, name: String) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui_kit::Role::Button)
        .aria_label(name)
        .flex()
        .min_w_0()
        .items_center()
        .h(px(28.))
        .rounded_md()
        .px(px(5.))
        .text_size(px(12.))
        .text_color(rgb(style::FG_SECONDARY))
        .hover(|d| {
            d.bg(rgb(style::BG_HOVER))
                .text_color(rgb(style::FG_PRIMARY))
        })
        .cursor_pointer()
        .focusable()
        .tab_stop(true)
        .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
}
impl Editor {
    pub(super) fn membership(&self, id: &str, add: bool) -> Result<Mutation, String> {
        let verb = if add {
            "membership.add"
        } else {
            "membership.remove"
        };
        command(verb, json!({"listId":id,"albumId":self.id}))
    }
    fn link_row(&self, s: &Stream, cx: &Context<'_, Workspace>) -> Div {
        let service = s.service.clone();
        let name = label(&service);
        let key = s.key();
        if self.editing_link.as_deref() == Some(key) {
            return column()
                .gap(px(4.))
                .child(muted(format!("{name} link")))
                .child(
                    style::input(&self.fields[key])
                        .id(format!("edit-{key}"))
                        .accessibility_label(format!("{name} link")),
                )
                .children(self.issue(key));
        }
        let mut row = line().gap(px(4.)).child(muted(name).flex_shrink_0());
        if let Some(raw) = s.old.clone() {
            let url = raw.clone();
            let shown = raw.trim_start_matches("https://").to_owned();
            row = row.child(
                small(format!("open-{key}"), format!("Open {name}"))
                    .flex_1()
                    .gap(px(3.))
                    .justify_end()
                    .child(div().min_w_0().truncate().underline().child(shown))
                    .child(icon("ExternalLink", style::FG_SECONDARY).size(px(12.)))
                    .tooltip(move |_, cx| gpui_cn::Tooltip::build(raw.clone(), cx))
                    .on_click(cx.listener(move |v, _, w, cx| v.service(&url, w, cx)))
                    .test_support(),
            );
            if s.pending() {
                return row.child(muted("Waiting for sync"));
            }
        } else {
            row = row.child(div().flex_1());
        }
        let action = if s.old.is_some() {
            "Replace".to_owned()
        } else {
            format!("Add {name} link")
        };
        let edit = service.clone();
        row = row.child(
            small(
                format!("replace-{key}"),
                format!(
                    "{} {name} link",
                    if s.old.is_some() { "Replace" } else { "Add" }
                ),
            )
            .flex_shrink_0()
            .child(action)
            .on_click(cx.listener(move |v, _, w, cx| v.open_album_link(&edit, w, cx)))
            .test_support(),
        );
        if s.old.is_some() {
            row = row.child(
                small(format!("remove-{key}"), format!("Remove {name} link"))
                    .flex_shrink_0()
                    .child("Remove")
                    .on_click(cx.listener(move |v, _, w, cx| v.remove_album_link(&service, w, cx)))
                    .test_support(),
            );
        }
        row
    }
    pub(super) fn album_links(&self, cx: &Context<'_, Workspace>) -> Div {
        let mut body = column().gap(px(7.)).child(section("Links"));
        for s in &self.streams {
            if s.old.is_some() || !s.hidden || self.editing_link.as_deref() == Some(s.key()) {
                body = body.child(self.link_row(s, cx));
            }
        }
        body.child(
            muted("Paste a link to add it to this album.").text_color(rgb(style::FG_TERTIARY)),
        )
    }
}
impl Workspace {
    fn open_album_link(&mut self, service: &Service, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.finish_editor(w, cx)
            && let Some(e) = &mut self.inspector.editor
        {
            e.editing_link = Some(service.as_str().to_string());
            e.fields[service.as_str()].update(cx, |field, cx| {
                field.set_placeholder("Album or track link", w, cx);
                field.focus(w, cx);
                field.select_all(w, cx);
            });
            cx.notify();
        }
    }
    fn album_undo(&mut self, message: String, undo: Option<Mutation>, cx: &Context<'_, Self>) {
        self.organize.undo = None;
        self.organize.undo_entries = undo.map(|item| (message, vec![item]));
        self.expire_removal(cx);
    }
    fn remove_album_link(&mut self, service: &Service, w: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.finish_editor(w, cx) {
            return;
        }
        let Some(e) = &mut self.inspector.editor else {
            return;
        };
        let Some(s) = e.streams.iter_mut().find(|s| s.service == *service) else {
            return;
        };
        let Some(url) = s.old.clone() else {
            return;
        };
        let args = json!({"albumId":e.id,"service":service});
        let Some(remove) = page::edit("link.remove", args, json!({"url":url})) else {
            return;
        };
        let undo = page::edit(
            "link.set",
            json!({"albumId":e.id,"service":service,"url":url}),
            json!({"url":null}),
        );
        s.old = None;
        e.set(service.as_str(), String::new(), w, cx);
        self.album_undo(format!("Removed the {} link", label(service)), undo, cx);
        self.content_action(Action::Edit(vec![remove]));
        cx.notify();
    }
    pub(super) fn change_list(
        &mut self,
        id: &str,
        add: bool,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.finish_editor(w, cx) {
            return;
        }
        let Some(name) = self.scope().items.get(id).map(|i| i.name.clone()) else {
            return;
        };
        let Some(e) = &mut self.inspector.editor else {
            return;
        };
        if e.lists.contains(id) == add {
            return;
        }
        let Ok(edit) = e.membership(id, add) else {
            return;
        };
        if add {
            e.lists.insert(id.into());
        } else {
            e.lists.remove(id);
        }
        e.picker = None;
        let action = if add { "Added to" } else { "Removed from" };
        self.album_undo(format!("{action} {name}"), inverse(&edit), cx);
        self.content_action(Action::Edit(vec![edit]));
        if add {
            self.close(w, cx);
        } else {
            self.focus.focus(w, cx);
        }
        cx.notify();
    }
    pub(super) fn membership_panel(&self, e: &Editor, cx: &Context<'_, Self>) -> Div {
        let mut chips = line().gap(px(6.)).flex_wrap();
        if e.lists.is_empty() {
            chips = chips.child(muted("Unsorted"));
        }
        for id in &e.lists {
            let Some(item) = self.scope().items.get(id) else {
                continue;
            };
            let route = self.route_in_scope(id);
            let key = id.clone();
            let path = self.destination_path(id);
            let tint = rgb(item.color);
            chips = chips.child(
                line()
                    .gap_0()
                    .max_w_full()
                    .rounded_full()
                    .overflow_hidden()
                    .border_1()
                    .border_color(tint.opacity(0.40))
                    .bg(tint.opacity(0.16))
                    .child(
                        small(format!("chip-{id}"), item.name.clone())
                            .h(px(23.))
                            .px(px(9.))
                            .text_color(rgb(style::FG_PRIMARY))
                            .child(div().truncate().min_w_0().child(item.name.clone()))
                            .tooltip(move |_, cx| gpui_cn::Tooltip::build(path.clone(), cx))
                            .on_click(cx.listener(move |v, _, w, cx| v.go(&route, w, cx)))
                            .test_support(),
                    )
                    .child(
                        small(format!("unlist-{id}"), format!("Remove from {}", item.name))
                            .size(px(23.))
                            .flex_shrink_0()
                            .border_l_1()
                            .border_color(tint.opacity(0.35))
                            .child(icon("X", style::FG_TERTIARY).size(px(12.)))
                            .on_click(
                                cx.listener(move |v, _, w, cx| v.change_list(&key, false, w, cx)),
                            )
                            .test_support(),
                    ),
            );
        }
        column()
            .gap(px(12.))
            .child(section("Lists"))
            .child(chips)
            .child(
                line().child(
                    button("Add to list")
                        .gap(px(5.))
                        .px(px(6.))
                        .child(icon("Plus", style::FG_SECONDARY))
                        .child("Add to list")
                        .tooltip(|_, cx| gpui_cn::Tooltip::build("Add to list (L)", cx))
                        .on_click(cx.listener(|v, _, w, cx| v.open_destinations(w, cx)))
                        .test_support(),
                ),
            )
    }
}
