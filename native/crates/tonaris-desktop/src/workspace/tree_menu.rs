//! Row actions always target the invocation, even when another page is open.
use super::{
    Anchor, Dialog, Workspace,
    dialogs::rule,
    motion::{self, Origin},
    organize::{Mode, Quick},
    page,
};
use crate::{
    navigation::Item,
    startup::Action,
    style::{self, icon},
};
use gpui_kit::{
    Bounds, Context, Div, KeyDownEvent, MouseButton, MouseMoveEvent, Pixels, Role, Stateful,
    TestSupportExt as _, Window, div, prelude::*, px, rgb,
};
use serde_json::json;
use tonaris_sync::core::wire::ContainerColor;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Command {
    List,
    Folder,
    Rename,
    Move,
    Share,
    Color,
    Icon,
    Delete,
}

impl Command {
    const fn label(self) -> (&'static str, &'static str) {
        let mac = cfg!(target_os = "macos");
        match self {
            Self::List => ("New list", "N"),
            Self::Folder => ("New folder", if mac { "⇧N" } else { "Shift+N" }),
            Self::Rename => ("Rename", "F2"),
            Self::Move => ("Move to…", "M"),
            Self::Share => ("Share…", if mac { "⇧S" } else { "Shift+S" }),
            Self::Color => ("Color", ""),
            Self::Icon => ("Icon…", ""),
            Self::Delete => ("Delete…", if mac { "⌫" } else { "Backspace" }),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Invocation {
    Dropdown,
    Pointer,
    Keyboard,
}

#[derive(Default)]
pub(super) struct Menu {
    pub target: String,
    pub anchor: Bounds<Pixels>,
    dropdown: bool,
    command: Option<Command>,
    color: Option<usize>,
    color_gap: Option<Pixels>,
    hide_colors: Option<gpui_kit::Task<()>>,
}

impl Menu {
    const fn colors_visible(&self) -> bool {
        self.color.is_some() || self.hide_colors.is_some()
    }
}
const WIDTH: f32 = 196.;
const SWATCHES: f32 = 144.;

impl Workspace {
    pub(super) fn row_editable(&self, id: &str) -> bool {
        self.share_editable(crate::active_share::root(id))
            && self
                .catalog
                .items
                .get(id)
                .is_some_and(|item| item.kind.is_some())
    }
    pub(super) fn can_share_row(&self, id: &str) -> bool {
        self.row_editable(id)
            && crate::active_share::root(id).is_none()
            && self.library.demo.is_none()
            && !self.library.offline
    }
    fn commands(&self) -> Vec<Command> {
        use Command::{Color, Delete, Folder, Icon, List, Move, Rename, Share};
        let id = &self.row_menu.target;
        let share = crate::active_share::root(id);
        let root = share == Some(page::raw(id));
        let mut actions = vec![];
        if !root || self.catalog.items.get(id).is_some_and(Item::folder) {
            actions.extend([List, Folder]);
        }
        actions.push(Rename);
        if !root {
            actions.push(Move);
        }
        if share.is_none() && self.library.demo.is_none() {
            actions.push(Share);
        }
        actions.extend([Color, Icon]);
        if !root {
            actions.push(Delete);
        }
        actions
    }
    pub(super) fn row_trigger(
        body: Stateful<Div>,
        item: &Item,
        anchor: &Anchor,
        visible: bool,
        cx: &Context<'_, Self>,
    ) -> Stateful<Div> {
        let id = item.id.clone();
        let other = id.clone();
        let a = anchor.clone();
        let b = anchor.clone();
        let trigger = div()
            .id(format!("actions-{id}"))
            .role(Role::Button)
            .aria_label(format!("Actions for {}", item.name))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .absolute()
            .right(px(0.))
            .top(px(0.))
            .size(px(24.))
            .when(!visible, |d| {
                d.invisible()
                    .group_hover("location", gpui_kit::Styled::visible)
            })
            .hover(|d| d.bg(rgb(style::BG_SELECTED)))
            .child(icon("Ellipsis", style::FG_SECONDARY))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |v, _, w, cx| {
                cx.stop_propagation();
                v.show_actions(&id, a.get(), Invocation::Dropdown, w, cx);
            }))
            .test_support();
        let tail = div()
            .relative()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_end()
            .min_w(px(24.))
            .h(px(24.))
            .when_some(item.count.filter(|_| !visible), |d, n| {
                d.child(
                    super::sidebar::hint(n.to_string())
                        .ml(px(4.))
                        .mr(px(6.))
                        .group_hover("location", gpui_kit::Styled::invisible),
                )
            })
            .child(trigger);
        body.group("location").pr(px(2.)).child(tail).on_mouse_down(
            MouseButton::Right,
            cx.listener(move |v, _, w, cx| {
                cx.stop_propagation();
                v.show_actions(&other, b.get(), Invocation::Pointer, w, cx);
            }),
        )
    }

    // Tree menus follow the row. Grid and list items use the pointer as a zero-size anchor.
    pub(super) fn show_actions(
        &mut self,
        id: &str,
        anchor: Bounds<Pixels>,
        invocation: Invocation,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.row_editable(id) || self.dialog.is_some() {
            return;
        }
        let keyboard = invocation == Invocation::Keyboard;
        self.row_menu = Menu {
            dropdown: invocation == Invocation::Dropdown,
            target: id.to_owned(),
            anchor,
            ..Menu::default()
        };
        if anchor.size.width > px(0.)
            && let Some(position) = self.rows.iter().position(|row| row.id == id)
        {
            self.cursor = position;
            self.keyboard = keyboard;
            self.sidebar.focus(w, cx);
        }
        if keyboard {
            self.row_menu.command = self.commands().first().copied();
        }
        self.open(Dialog::Tree, w, cx);
    }

    pub(super) fn rename_row(&mut self, id: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.dialog != Some(Dialog::Tree) {
            self.row_menu.anchor = self.tree_anchor.get();
        }
        self.manage(id, Mode::Edit, None, w, cx);
        if let Some(f) = &mut self.organize.form {
            f.quick = Quick::Rename;
            f.name.update(cx, |field, cx| field.select_all(w, cx));
        }
    }
    fn run_row(&mut self, command: Command, w: &mut Window, cx: &mut Context<'_, Self>) {
        let key = self.row_menu.target.clone();
        if !self.row_editable(&key) || !self.commands().contains(&command) {
            self.close(w, cx);
            return;
        }
        match command {
            Command::List | Command::Folder => {
                let item = &self.catalog.items[&key];
                let parent = if item.folder() {
                    key
                } else {
                    item.parent.clone().unwrap_or_else(|| "root".into())
                };
                self.new_container(command == Command::Folder, &parent, w, cx);
            }
            Command::Rename => self.rename_row(&key, w, cx),
            Command::Move => self.manage(&key, Mode::Move, None, w, cx),
            Command::Delete => self.manage(&key, Mode::Remove, None, w, cx),
            Command::Share => {
                if self.can_share_row(&key) {
                    self.share_target(&key, w, cx);
                }
            }
            Command::Icon => {
                self.manage(&key, Mode::Edit, None, w, cx);
                if let Some(form) = &mut self.organize.form {
                    form.quick = Quick::Icon;
                    self.switch_picker(true, w, cx);
                }
            }
            Command::Color => {
                self.row_menu.command = Some(Command::Color);
                self.row_menu.color = Some(self.checked_color());
                cx.notify();
            }
        }
        // Close the row menu if the delegated action returned early (for example,
        // when an invalid inspector draft blocks opening a new dialog).
        if command != Command::Color && self.dialog == Some(Dialog::Tree) {
            self.dialog = None;
            if self
                .inspector
                .editor
                .as_ref()
                .is_none_or(|e| e.error.is_none())
            {
                self.previous
                    .take()
                    .unwrap_or_else(|| self.focus.clone())
                    .focus(w, cx);
            }
            cx.notify();
        }
    }
    fn checked_color(&self) -> usize {
        let key = &self.row_menu.target;
        let id = page::raw(key);
        let own = self
            .catalog
            .scope(key)
            .owned
            .iter()
            .find(|row| row.id == id)
            .and_then(|row| row.color.as_ref());
        ContainerColor::ALL
            .iter()
            .position(|c| Some(c) == own)
            .map_or(0, |i| i + 1)
    }
    fn set_row_color(&mut self, index: usize, w: &mut Window, cx: &mut Context<'_, Self>) {
        let key = self.row_menu.target.clone();
        if self.row_editable(&key)
            && let Some(row) = self
                .catalog
                .scope(&key)
                .owned
                .iter()
                .find(|row| row.id == page::raw(&key))
        {
            let next = index
                .checked_sub(1)
                .and_then(|i| ContainerColor::ALL.get(i));
            if row.color.as_ref() != next
                && let Some(edit) = page::edit(
                    "container.setColor",
                    json!({"id":row.id,"color":next}),
                    json!({"color":row.color}),
                )
            {
                self.action_for(crate::active_share::root(&key), Action::Edit(vec![edit]));
            }
        }
        self.close(w, cx);
    }
    pub(super) fn row_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.dialog != Some(Dialog::Tree) {
            return;
        }
        self.row_menu.hide_colors = None;
        self.row_menu.color_gap = None;
        let key = e.keystroke.key.as_str();
        let mods = e.keystroke.modifiers;
        if mods.control || mods.platform || mods.alt {
            return;
        }
        if let Some(index) = self.row_menu.color {
            match key {
                "left" | "escape" => self.row_menu.color = None,
                "enter" | "space" => self.set_row_color(index, w, cx),
                _ => {
                    self.row_menu.color =
                        step(index, ContainerColor::ALL.len() + 1, key, mods.shift).or(Some(index));
                }
            }
        } else {
            let mut actions = self.commands();
            actions.retain(|c| *c != Command::Share || self.can_share_row(&self.row_menu.target));
            let current = self.row_menu.command;
            let at = actions.iter().position(|c| Some(*c) == current);
            let start = if key == "up" || key == "tab" && mods.shift {
                0
            } else {
                actions.len() - 1
            };
            let action = match key {
                "escape" => {
                    self.close(w, cx);
                    None
                }
                "right" if current == Some(Command::Color) => current,
                "enter" | "space" => current,
                "n" => Some(if mods.shift {
                    Command::Folder
                } else {
                    Command::List
                }),
                "f2" => Some(Command::Rename),
                "m" => Some(Command::Move),
                "s" if mods.shift => Some(Command::Share),
                "backspace" | "delete" => Some(Command::Delete),
                _ => {
                    if let Some(i) = step(at.unwrap_or(start), actions.len(), key, mods.shift) {
                        self.row_menu.command = Some(actions[i]);
                    }
                    None
                }
            };
            if let Some(command) = action.filter(|c| actions.contains(c)) {
                self.run_row(command, w, cx);
            }
        }
        cx.stop_propagation();
        cx.notify();
    }
    pub(super) fn row_popup(&self, w: &mut Window, cx: &mut Context<'_, Self>) -> Div {
        let size = w.viewport_size();
        let state = &self.row_menu;
        let anchor = state.anchor;
        let right = f32::from(size.width) - 8.;
        let bottom = f32::from(size.height) - 8.;
        let edge = if anchor.size.width == px(0.) {
            f32::from(anchor.left())
        } else {
            f32::from(anchor.right()) - WIDTH
        };
        let x = edge.clamp(8., (right - WIDTH).max(8.));
        let opens_left = x + WIDTH + SWATCHES > right;
        let color_edge = if opens_left { x } else { x + WIDTH };
        // Right-click and keyboard invocation are immediate, as is the flyout.
        let progress = if state.dropdown {
            motion::enter("tree-menu", motion::STATE, w, cx)
        } else {
            1.
        };
        let mut menu = surface(WIDTH, progress);
        let mut height = 10.;
        let mut color_top = 0.;
        let actions = self.commands();
        for (i, action) in actions.into_iter().enumerate() {
            if i != 0 && matches!(action, Command::Rename | Command::Delete) {
                menu = menu.child(rule());
                height += 9.;
            }
            if action == Command::Color {
                color_top = height - 10.;
            }
            height += 28.;
            menu = menu.child(self.row_option(action, px(color_edge), cx));
        }
        let below = f32::from(anchor.bottom()) + 3.;
        let y = if below + height > bottom {
            f32::from(anchor.top()) - height - 3.
        } else {
            below
        };
        let y = y.clamp(8., (bottom - height).max(8.));
        let label = self
            .catalog
            .items
            .get(&state.target)
            .map_or("Actions", |item| item.name.as_str());
        let main = menu
            .id("tree-actions")
            .role(Role::Menu)
            .aria_label(format!("Actions for {label}"))
            .track_focus(&self.dialog_focus)
            .key_context("Dialog")
            .left(px(x))
            .top(px(y))
            .test_support();
        let mut layer = div()
            .absolute()
            .inset_0()
            .occlude()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, _, w, cx| v.close(w, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|v, _, w, cx| v.close(w, cx)),
                    ),
            )
            .child(main);
        if state.colors_visible() {
            let sx = if opens_left {
                color_edge - SWATCHES + 1.
            } else {
                color_edge - 1.
            };
            let sy = (y + color_top).min(bottom - 262.).max(8.);
            layer = layer.child(
                self.swatches(cx)
                    .left(px(sx.max(8.)))
                    .top(px(sy))
                    .test_support(),
            );
        }
        layer
    }
    fn hover_action(&mut self, action: Command, gap: Pixels, cx: &mut Context<'_, Self>) {
        let previous_gap = self.row_menu.color_gap.replace(gap);
        if self.row_menu.command.replace(action) == Some(action) {
            return;
        }
        cx.notify();
        if action == Command::Color {
            self.row_menu.hide_colors = None;
            self.row_menu.color = Some(self.checked_color());
        } else if self.row_menu.color.take().is_some()
            && previous_gap.is_some_and(|last| gap < last)
        {
            // Only the flyout lingers on a diagonal crossing. Highlight the row now,
            // and never restart this timer as the pointer crosses more rows.
            let timer = cx
                .background_executor()
                .timer(std::time::Duration::from_millis(180));
            self.row_menu.hide_colors = Some(cx.spawn(async move |view, cx| {
                timer.await;
                let _ = view.update(cx, |v, cx| {
                    v.row_menu.hide_colors = None;
                    cx.notify();
                });
            }));
        }
    }
    fn row_option(
        &self,
        action: Command,
        color_edge: Pixels,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let (label, key) = action.label();
        let active = self.row_menu.command == Some(action);
        let enabled = action != Command::Share || self.can_share_row(&self.row_menu.target);
        let color = if action == Command::Delete {
            style::DANGER_TEXT
        } else {
            style::FG_PRIMARY
        };
        let mut row = option(label, active)
            .text_color(rgb(color))
            .justify_between()
            .child(label)
            .when(action == Command::Color, |d| {
                d.aria_expanded(self.row_menu.colors_visible())
                    .child(icon("ChevronRight", style::FG_SECONDARY).size(px(14.)))
            })
            .when(!key.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(style::FG_TERTIARY))
                        .child(key),
                )
            });
        if enabled {
            row = row
                .on_mouse_move(cx.listener(move |v, e: &MouseMoveEvent, _, cx| {
                    v.hover_action(action, (e.position.x - color_edge).abs(), cx);
                }))
                .on_click(cx.listener(move |v, _, w, cx| v.run_row(action, w, cx)));
        } else {
            row = row
                .opacity(0.55)
                .cursor_default()
                .a11y_synthetic_children(|n| n.parent_node().set_disabled())
                .tooltip(|_, cx| gpui_cn::Tooltip::build("Connect to share", cx));
        }
        row.test_support()
    }
    fn swatches(&self, cx: &Context<'_, Self>) -> Stateful<Div> {
        let mut palette = surface(SWATCHES, 1.);
        let checked = self.checked_color();
        for (i, hue) in std::iter::once(None)
            .chain(ContainerColor::ALL.iter().map(Some))
            .enumerate()
        {
            let mut label = hue.map_or("none", ContainerColor::as_str).to_owned();
            label[..1].make_ascii_uppercase();
            let dot = div()
                .size(px(13.))
                .rounded_full()
                .when_some(hue, |d, c| d.bg(rgb(style::folder(Some(c)))))
                .when(hue.is_none(), |d| {
                    d.border_1().border_color(rgb(style::BORDER_STRONG))
                });
            palette = palette.child(
                option(&label, self.row_menu.color == Some(i))
                    .role(Role::MenuItemRadio)
                    .aria_selected(checked == i)
                    .gap(px(9.))
                    .child(dot)
                    .child(div().flex_1().child(label))
                    .when(checked == i, |d| d.child(icon("Check", style::FG_PRIMARY)))
                    .on_mouse_move(cx.listener(move |v, _, _, cx| {
                        if v.row_menu.color != Some(i) {
                            v.row_menu.color = Some(i);
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |v, _, w, cx| v.set_row_color(i, w, cx)))
                    .test_support(),
            );
        }
        palette
            .id("row-colors")
            .on_mouse_move(cx.listener(|v, _, _, cx| {
                v.row_menu.color_gap = None;
                if v.row_menu.hide_colors.take().is_some() {
                    v.row_menu.command = Some(Command::Color);
                    if v.row_menu.color.is_none() {
                        v.row_menu.color = Some(v.checked_color());
                    }
                    cx.notify();
                }
            }))
            .role(Role::Menu)
            .aria_label("Color")
    }
}
fn step(at: usize, len: usize, key: &str, shift: bool) -> Option<usize> {
    match key {
        "home" => Some(0),
        "end" => Some(len - 1),
        "up" => Some((at + len - 1) % len),
        "tab" if shift => Some((at + len - 1) % len),
        "down" | "tab" => Some((at + 1) % len),
        _ => None,
    }
}
fn surface(width: f32, progress: f32) -> Div {
    motion::surface(progress, Origin::Right, 9.)
        .absolute()
        .occlude()
        .flex()
        .flex_col()
        .p(px(5.))
        .w(px(width))
}
fn option(label: &str, active: bool) -> Stateful<Div> {
    div()
        .id(format!("row-{label}"))
        .role(Role::MenuItem)
        .aria_label(label.to_owned())
        .flex()
        .items_center()
        .h(px(28.))
        .w_full()
        .rounded(px(5.))
        .px(px(9.))
        .text_size(px(13.))
        .text_color(rgb(style::FG_PRIMARY))
        .cursor_pointer()
        .when(active, |d| {
            d.bg(rgb(style::BG_SELECTED)).aria_active_descendant()
        })
}
