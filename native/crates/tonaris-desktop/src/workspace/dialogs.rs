use super::{
    Dialog, Workspace,
    content::{heading, note},
    motion::{self, Origin},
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
pub(super) fn menu_item(
    id: &'static str,
    label: &'static str,
    glyph: &str,
) -> gpui_kit::Stateful<Div> {
    menu_option(id, label, glyph, true)
}
pub(super) fn menu_option(
    id: &'static str,
    label: &'static str,
    glyph: &str,
    enabled: bool,
) -> gpui_kit::Stateful<Div> {
    super::toolbar::plain(id)
        .when(enabled, |d| d.hover(|h| h.bg(rgb(style::BG_HOVER))))
        .when(!enabled, |b| {
            b.tab_stop(false)
                .opacity(0.55)
                .cursor_default()
                .a11y_synthetic_children(|n| n.parent_node().set_disabled())
        })
        .aria_label(label)
        .w_full()
        .h(px(28.))
        .px(px(8.))
        .justify_start()
        .gap(px(8.))
        .text_size(px(13.))
        .font_weight(gpui_kit::FontWeight::NORMAL)
        .text_color(rgb(style::FG_PRIMARY))
        .child(icon(
            glyph,
            if glyph == "Trash2" {
                style::DANGER
            } else {
                style::FG_SECONDARY
            },
        ))
        .child(div().min_w_0().truncate().child(label))
}
pub(super) fn rule() -> Div {
    div()
        .h(px(1.))
        .w_full()
        .flex_shrink_0()
        .my(px(4.))
        .bg(rgb(style::BORDER_SUBTLE))
}

impl Dialog {
    pub(super) const fn menu(self) -> bool {
        matches!(
            self,
            Self::Account | Self::Sections | Self::More | Self::ListActions | Self::Path
        )
    }
}
impl Workspace {
    fn account(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        body = body.child(
            menu_item("Open settings", "Settings", "Settings")
                .on_click(cx.listener(|v, _, w, cx| {
                    v.close(w, cx);
                    v.select_area(super::settings::Area::Preferences, w, cx);
                }))
                .test_support(),
        );
        if self.library.creator {
            body = body.child(
                menu_item("Admin", "Admin", "ShieldCheck")
                    .on_click(cx.listener(|v, _, w, cx| {
                        v.close(w, cx);
                        v.select_area(super::settings::Area::Admissions, w, cx);
                    }))
                    .test_support(),
            );
        }
        body = body.child(rule()).child(
            menu_item("Keyboard shortcuts", "Keyboard shortcuts", "Keyboard")
                .track_focus(&self.shortcut_focus)
                .on_click(cx.listener(|v, _, w, cx| v.open(Dialog::Shortcuts, w, cx)))
                .test_support(),
        );
        let board = self
            .library
            .artwork
            .as_ref()
            .and_then(|r| r.endpoints.feedback.as_ref());
        for (id, label, glyph, action) in [
            ("Help", "Help", "CircleHelp", Some(Action::Help)),
            (
                "Feedback and ideas",
                "Feedback and ideas",
                "MessageSquare",
                board.map(|url| Action::Feedback(url.clone())),
            ),
            ("Terms", "Terms of use", "FileText", Some(Action::Terms)),
            (
                "Privacy",
                "Privacy notice",
                "FileText",
                Some(Action::Privacy),
            ),
            (
                "Sign out",
                "Sign out",
                "LogOut",
                self.library.demo.is_none().then_some(Action::SignOut),
            ),
        ] {
            let Some(action) = action else { continue };
            if matches!(action, Action::Terms | Action::SignOut) {
                body = body.child(rule());
            }
            body = body.child(
                menu_item(id, label, glyph)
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
        if self.library.demo.is_some() {
            body = body.child(rule()).child(
                note("Demo changes last until you close this window.")
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .px(px(8.))
                    .py(px(4.)),
            );
        }
        body
    }

    fn more(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        for (name, glyph, target) in [
            ("Search", "Search", Dialog::Search),
            ("Path", "FolderOpen", Dialog::Path),
            ("Add albums", "Plus", Dialog::Add),
            ("Account", "Contact", Dialog::Account),
        ] {
            if target == Dialog::Add && !self.can_add() {
                continue;
            }
            body = body.child(
                menu_item(name, name, glyph)
                    .when(target == Dialog::Account, |d| {
                        d.track_focus(&self.account_focus)
                    })
                    .on_click(cx.listener(move |v, _, w, cx| v.open(target, w, cx)))
                    .test_support(),
            );
        }
        body = body.child(rule());
        for (name, glyph, forward, enabled) in [
            ("Back", "ChevronLeft", false, !self.nav.back.is_empty()),
            (
                "Forward",
                "ChevronRight",
                true,
                !self.nav.forward.is_empty(),
            ),
        ] {
            body = body.child(
                menu_option(name, name, glyph, enabled)
                    .when(enabled, |b| {
                        b.on_click(cx.listener(move |v, _, w, cx| {
                            v.navigate(w, cx, |nav| nav.step(forward));
                        }))
                    })
                    .test_support(),
            );
        }
        if self.can_display() {
            body = body.child(
                menu_item("Panel", "Toggle panel", "PanelRight")
                    .on_click(cx.listener(|v, e: &gpui_kit::ClickEvent, w, cx| {
                        let keyboard = e.is_keyboard();
                        v.close(w, cx);
                        v.toggle_panel(keyboard, w, cx);
                    }))
                    .test_support(),
            );
        }
        body
    }
    fn dialog_layout(&self, kind: Dialog) -> (&'static str, f32) {
        match kind {
            Dialog::Tree => ("Actions", 196.),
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
            Dialog::Destinations => ("Add to list", 480.),
            Dialog::Groups => ("Release type", 280.),
            Dialog::Description => ("Description", 500.),
            Dialog::Shortcuts => ("Keyboard shortcuts", 458.),
            Dialog::Activity => ("Activity", 330.),
            Dialog::Search => ("Search", 600.),
            Dialog::Path => ("Path", 380.),
            Dialog::Sections => ("Sections", 208.),
            Dialog::Account => ("Account", 232.),
            Dialog::Add => ("Add albums", 560.),
            Dialog::Display => ("Display", 304.),
            Dialog::ListActions => ("List actions", 238.),
            Dialog::More => ("More actions", 232.),
        }
    }

    fn overlay_layer(
        &self,
        kind: Dialog,
        viewport: gpui_kit::Size<gpui_kit::Pixels>,
        width: f32,
        progress: f32,
    ) -> Div {
        let max_x = (f32::from(viewport.width) - width - 8.).max(8.);
        let layer = div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .flex_col()
            .p(px(8.));
        let (x, y) = match kind {
            Dialog::Activity if self.opener != super::Opener::Status => {
                return layer.items_start().justify_end().pb(px(40.));
            }
            Dialog::Activity => (f32::from(self.status_anchor.get().right()) - width, 50.),
            Dialog::Path => (f32::from(self.path_bounds.get().origin.x), 50.),
            Dialog::Account if self.opener != super::Opener::More => {
                let b = self.account_anchor.get();
                (b.left().into(), f32::from(b.bottom()) + 4.)
            }
            Dialog::Sections => {
                let b = self.sections_anchor.get();
                (b.left().into(), f32::from(b.bottom()) + 4.)
            }
            Dialog::Account | Dialog::More => (max_x, 50.),
            Dialog::ListActions => (max_x - 4., 96.),
            Dialog::Display => {
                if self.opener == super::Opener::Sort {
                    let b = self.sort_anchor.get();
                    (b.left().into(), f32::from(b.bottom()) + 4.)
                } else {
                    let b = self.display_anchor.get();
                    (f32::from(b.right()) - width, 50.)
                }
            }
            _ => {
                let layer = layer
                    .items_center()
                    .p(px(16.))
                    .bg(rgb(style::BG_APP).opacity(0.6 * progress));
                return match kind {
                    Dialog::Review => layer.items_end().pt(px(56.)),
                    Dialog::Search => layer.pt(px((f32::from(viewport.height) * 0.12).min(100.))),
                    _ => layer.justify_center(),
                };
            }
        };
        let limit = (f32::from(viewport.height) - 180.).max(8.);
        layer
            .items_start()
            .pl(px(x.clamp(8., max_x)))
            .pt(px(y.clamp(8., limit)))
    }
    fn popup_origin(&self, kind: Dialog) -> Origin {
        match kind {
            Dialog::Account if self.opener != super::Opener::More => Origin::Left,
            Dialog::Display if self.opener == super::Opener::Sort => Origin::Left,
            Dialog::Activity if self.opener == super::Opener::Status => Origin::Right,
            Dialog::Activity | Dialog::Sections | Dialog::Path => Origin::Left,
            Dialog::Account | Dialog::More | Dialog::Display | Dialog::ListActions => Origin::Right,
            _ => Origin::Center,
        }
    }
    pub(super) fn popup(
        &self,
        kind: Dialog,
        layout: &super::Layout,
        w: &mut gpui_kit::Window,
        cx: &mut Context<'_, Self>,
    ) -> Div {
        let viewport = w.viewport_size();
        if kind == Dialog::Tree {
            return self.row_popup(w, cx);
        }
        if kind == Dialog::Manage
            && let Some(popup) = self.quick_popup(w, cx)
        {
            return popup;
        }
        let (title, mut width) = self.dialog_layout(kind);
        if kind == Dialog::Shortcuts && f32::from(viewport.width) >= 868. {
            width = 836.;
        }
        if kind == Dialog::Account && self.opener != super::Opener::More && layout.sidebar > 0. {
            width = layout.sidebar - 16.;
        }
        let menu = kind.menu();
        let body = self.popup_body(kind, width, cx);
        // Path scrolls to the selected ancestor by direct child index. For forms,
        // keep the content at its intrinsic height so short windows can scroll.
        let body = match kind {
            Dialog::Path => body.gap_0(),
            // The results own the scroll area. Keep the query and shortcuts in view.
            Dialog::Search | Dialog::Destinations => body,
            _ => div()
                .flex()
                .flex_col()
                .child(body.flex_shrink_0().when(menu, gpui_kit::Styled::gap_0)),
        };
        let header = !menu && !matches!(kind, Dialog::Search | Dialog::Display);
        let origin = self.popup_origin(kind);
        let duration = if menu || matches!(kind, Dialog::Display | Dialog::Activity) {
            motion::STATE
        } else {
            motion::DIALOG
        };
        let progress = motion::enter(kind as usize, duration, w, cx);
        let card = motion::surface(progress, origin, if header { 12. } else { 9. })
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
            .p(px(if menu {
                5.
            } else if header {
                17.
            } else {
                11.
            }))
            .when(header, |card| {
                card.gap(px(14.)).child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_shrink_0()
                        .pb(px(10.))
                        .border_b_1()
                        .border_color(rgb(style::BORDER_SUBTLE))
                        .child(heading(title).text_size(px(15.)))
                        .child(
                            button("Close dialog")
                                .w(px(26.))
                                .h(px(26.))
                                .child(icon("X", style::FG_SECONDARY))
                                .tooltip(|_, cx| gpui_cn::Tooltip::build("Close (Esc)", cx))
                                .on_click(cx.listener(|v, _, w, cx| v.close(w, cx)))
                                .test_support(),
                        ),
                )
            })
            .child(
                body.id("dialog-body")
                    .track_scroll(&self.dialog_scroll)
                    .min_h_0()
                    .overflow_y_scroll(),
            )
            .when(kind == Dialog::Add, |card| {
                card.children(self.add_actions(cx))
            });
        self.overlay_layer(kind, viewport, width, progress)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _, w, cx| v.close(w, cx))),
            )
            // AccessKit needs a distinct node for each dialog title.
            .child(
                card.focus_trap(format!("modal-{title}"), &self.dialog_focus)
                    .test_support(),
            )
    }
    fn popup_body(&self, kind: Dialog, width: f32, cx: &Context<'_, Self>) -> Div {
        let mut body = div().flex().flex_col().gap(px(8.)).w_full();
        match kind {
            Dialog::Tree => body,
            Dialog::Sharing => self.sharing_body(body, cx),
            Dialog::Review => self.conflict_body(body, cx),
            Dialog::Field => self.field_body(body, cx),
            Dialog::Manage => self.manage_body(body, cx),
            Dialog::Index | Dialog::Position => self.index_form(body, cx),
            Dialog::Browser => Self::browser(body, cx),
            Dialog::Services => self.chooser(body, cx),
            Dialog::Artwork => self.art_picker(body, cx),
            Dialog::Destinations => self.destination_picker(body, cx),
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
                super::controls::action("Switch to manual order", "Switch to manual order")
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
            Dialog::Shortcuts => Self::shortcuts(body, width > 500.),
            Dialog::Activity => self.activity_summary(body, cx),
            Dialog::Search => self.palette_body(cx),
            Dialog::Sections => self.section_list(body, cx),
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
                            .role(gpui_kit::Role::Button)
                            .aria_label(item.name.clone())
                            .aria_selected(self.path_cursor == i)
                            .rounded(px(5.))
                            .flex_shrink_0()
                            .h(px(28.))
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
                            .child(div().min_w_0().truncate().child(item.name.clone()))
                            .on_click(cx.listener(move |v, _, w, cx| v.go(&id, w, cx)))
                            .test_support(),
                    );
                }
                body
            }
            Dialog::Add => self.add_dialog(body, cx),
        }
    }
}
