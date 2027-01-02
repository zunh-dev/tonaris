mod layout;
use super::{Workspace, content::note, toolbar::button};
use crate::{navigation::Camera, style};
use gpui_cn::{InputEvent, InputState, Tooltip};
use gpui_kit::{
    Bounds, Context, Div, Entity, Focusable as _, KeyDownEvent, MouseButton, PathBuilder, Pixels,
    Point, TestSupportExt as _, Window, canvas, div, point, prelude::*, px, rgb, rgba,
};
use layout::{Disk, Frame, Plot};
use std::{collections::HashMap, sync::Arc, time::Instant};

pub(super) struct Map {
    input: Entity<InputState>,
    query: String,
    matches: Vec<usize>,
    keyboard: Option<usize>,
    cursor: usize,
    hover: Option<usize>,
    drag: Option<Point<Pixels>>,
    disk: Arc<Disk>,
    plot: Option<Arc<Plot>>,
    scope: Option<String>,
    dirty: bool,
    start: Option<Instant>,
}
impl Map {
    pub fn new(w: &mut Window, cx: &mut Context<'_, Workspace>) -> Self {
        let input = cx.new(|cx| InputState::new(w, cx).placeholder("Find on map"));
        cx.subscribe(&input, |v, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let q = input.read(cx).value().trim().to_owned();
                v.map.keyboard = None;
                v.map.query = q;
                v.map.matches = v.map.disk.search(&v.map.query);
                v.map.cursor = 0;
                v.find_branch(cx);
            }
        })
        .detach();
        Self {
            input,
            query: String::new(),
            matches: vec![],
            keyboard: None,
            cursor: 0,
            hover: None,
            drag: None,
            disk: Arc::default(),
            plot: None,
            scope: None,
            dirty: true,
            start: None,
        }
    }
    pub const fn invalidate(&mut self) {
        self.dirty = true;
    }
    pub const fn release(&mut self) {
        self.drag = None;
    }
    fn target(&self) -> Option<usize> {
        self.keyboard
            .or_else(|| self.matches.get(self.cursor).copied())
    }
    fn plot(&mut self, frame: Frame, zoom: f32) -> Arc<Plot> {
        let target = self.target();
        if let Some(plot) = &self.plot
            && plot.frame == frame
            && plot.zoom.to_bits() == zoom.to_bits()
            && plot.priority == target
        {
            return plot.clone();
        }
        let next = Arc::new(Plot::new(self.disk.clone(), frame, zoom, target));
        self.plot = Some(next.clone());
        next
    }
}
impl Workspace {
    pub(super) fn map_update(&mut self, entered: bool, cx: &Context<'_, Self>) {
        if self.nav.current.id != "map" {
            return;
        }
        let scope = &self.nav.current.folder;
        let new = self.map.scope != *scope;
        if !self.map.dirty && !new && !entered {
            return;
        }
        let selected = self
            .map
            .target()
            .filter(|_| !new)
            .map(|i| self.map.disk.branches[i].id.clone());
        let keyboard = self.map.keyboard.is_some();
        self.map.dirty = false;
        self.map.scope.clone_from(scope);
        self.map.disk = Arc::new(Disk::new(
            &self.catalog,
            scope.as_deref(),
            self.device.show_lists.unwrap_or(false),
        ));
        self.map.plot = None;
        self.map.keyboard = None;
        if self.map.disk.branches.is_empty() {
            self.nav.current.camera = Camera::HOME;
        }
        self.map.hover = None;
        self.map.drag = None;
        self.map.matches = self.map.disk.search(&self.map.query);
        let active = selected.and_then(|id| self.map.disk.branches.iter().position(|b| b.id == id));
        if keyboard {
            self.map.keyboard = active;
        }
        self.map.cursor = active
            .and_then(|i| self.map.matches.iter().position(|k| *k == i))
            .unwrap_or_default();
        if new || entered {
            self.map.start = (!cx.reduce_motion()).then(Instant::now);
        }
    }
    fn map_center(&mut self, id: Option<String>, w: &mut Window, cx: &mut Context<'_, Self>) {
        self.map.input.update(cx, |v, cx| v.set_value("", w, cx));
        let panel_hidden = self.device.panel_hidden;
        self.navigate(w, cx, |nav| nav.map(id, panel_hidden));
    }
    fn open_branch(&mut self, i: usize, w: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(branch) = self.map.disk.branches.get(i) {
            let id = branch.id.clone();
            if self
                .catalog
                .items
                .get(&id)
                .is_some_and(crate::navigation::Item::folder)
            {
                self.map_center(Some(id), w, cx);
            } else {
                self.go(&id, w, cx);
            }
        }
    }
    fn find_branch(&mut self, cx: &mut Context<'_, Self>) {
        self.map.hover = None;
        if let Some(i) = self.map.target() {
            let b = &self.map.disk.branches[i];
            let cam = &mut self.nav.current.camera;
            cam.zoom = cam.zoom.max(1.65);
            cam.x = b.x;
            cam.y = b.y;
        }
        cx.notify();
    }
    fn step_branch(&mut self, next: bool, cx: &mut Context<'_, Self>) {
        self.map.keyboard = None;
        let n = self.map.matches.len();
        if n > 0 {
            self.map.cursor = if next {
                (self.map.cursor + 1) % n
            } else {
                (self.map.cursor + n - 1) % n
            };
            self.find_branch(cx);
        }
    }
    pub(super) fn map_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.nav.current.id != "map" || self.dialog.is_some() || self.sidebar.is_focused(w) {
            return;
        }
        let key = e.keystroke.key.as_str();
        let input = self.map.input.read(cx).focus_handle(cx).is_focused(w);
        if (!input && key == "/")
            || ((e.keystroke.modifiers.platform || e.keystroke.modifiers.control) && key == "f")
        {
            self.map.input.update(cx, |q, cx| q.focus(w, cx));
        } else if input {
            match key {
                "escape" => {
                    self.map.input.update(cx, |q, cx| q.set_value("", w, cx));
                    self.focus.focus(w, cx);
                }
                "enter" => {
                    if let Some(i) = self.map.target() {
                        self.open_branch(i, w, cx);
                    }
                }
                "up" | "down" => self.step_branch(key == "down", cx),
                _ => return,
            }
        } else if !e.keystroke.modifiers.platform
            && !e.keystroke.modifiers.control
            && !e.keystroke.modifiers.alt
            && (self.focus.is_focused(w)
                || matches!(
                    key,
                    "up" | "down" | "left" | "right" | "0" | "+" | "=" | "-"
                ))
        {
            self.focus.focus(w, cx);
            let cam = &mut self.nav.current.camera;
            match key {
                "+" | "=" => cam.scale(1.4, 0., 0.),
                "-" => cam.scale(1. / 1.4, 0., 0.),
                "0" => *cam = Camera::HOME,
                "up" | "down" | "left" | "right" if !e.keystroke.modifiers.shift => {
                    self.map.keyboard = self.map.disk.adjacent(self.map.target(), key);
                    self.find_branch(cx);
                }
                "up" => cam.pan(0., 0.2),
                "down" => cam.pan(0., -0.2),
                "left" => cam.pan(0.2, 0.),
                "right" => cam.pan(-0.2, 0.),
                "enter" => {
                    if let Some(i) = self.map.target() {
                        self.open_branch(i, w, cx);
                    } else {
                        self.open_center(w, cx);
                    }
                }
                _ => return,
            }
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn open_center(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let dest = self.map.scope.clone().unwrap_or_else(|| "root".into());
        self.go(&dest, w, cx);
    }
    fn show_lists(&mut self, cx: &mut Context<'_, Self>) {
        if self.map.disk.automatic {
            return;
        }
        self.device.show_lists = Some(!self.map.disk.show);
        self.nav.current.camera = Camera::HOME;
        self.map.invalidate();
        self.map_update(false, cx);
        self.save();
        cx.notify();
    }
    fn map_tools(&self, cx: &Context<'_, Self>) -> Div {
        let disk = &self.map.disk;
        let mut tools = div()
            .flex()
            .gap(px(5.))
            .items_center()
            .h(px(48.))
            .px(px(14.))
            .w_full()
            .flex_shrink_0()
            .child(
                div().max_w(px(248.)).flex_1().min_w_0().child(
                    style::input(&self.map.input)
                        .id("map-input")
                        .accessibility_label("Find on map"),
                ),
            );
        if !self.map.matches.is_empty() {
            tools = tools.child(note(format!(
                "{}/{}",
                self.map.cursor + 1,
                self.map.matches.len()
            )));
            for (id, glyph, next) in [
                ("Previous results", "ChevronLeft", false),
                ("Next results", "ChevronRight", true),
            ] {
                tools = tools.child(
                    button(id)
                        .w(px(26.))
                        .child(style::icon(glyph, style::FG_SECONDARY))
                        .on_click(cx.listener(move |v, _, _, cx| v.step_branch(next, cx)))
                        .test_support(),
                );
            }
        }
        tools = tools.child(div().flex_1()).child(
            button("Show lists")
                .px(px(8.))
                .gap(px(6.))
                .when(disk.show, |d| d.bg(rgb(style::BG_SELECTED)))
                .child(if disk.show { "✓" } else { "□" })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child("Show lists")
                        .when(disk.automatic, |d| {
                            d.child(note("Automatic").text_size(px(10.)))
                        }),
                )
                .when(disk.automatic, |d| d.cursor_default().tab_stop(false))
                .on_click(cx.listener(|v, _, _, cx| v.show_lists(cx)))
                .test_support(),
        );
        for (id, label, factor) in [
            ("Zoom out", "−", 1. / 1.4),
            ("Zoom in", "+", 1.4),
            ("Fit map", "Fit", 0.),
        ] {
            tools = tools.child(
                button(id)
                    .w(px(30.))
                    .child(label)
                    .tooltip(move |_, cx| Tooltip::build(id, cx))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if factor > 0. {
                            v.nav.current.camera.scale(factor, 0., 0.);
                        } else {
                            v.nav.current.camera = Camera::HOME;
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
        tools
    }
    fn map_path(&self, cx: &Context<'_, Self>) -> Div {
        let mut trail = div()
            .id("map-path")
            .role(gpui_kit::Role::Button)
            .aria_label("Map path")
            .flex()
            .items_center()
            .gap(px(7.))
            .h(px(32.))
            .w_full()
            .px(px(16.))
            .overflow_hidden()
            .child(
                button("Whole collection map")
                    .px(px(4.))
                    .child("Collection map")
                    .on_click(cx.listener(|v, _, w, cx| v.map_center(None, w, cx)))
                    .test_support(),
            );
        if let Some(id) = &self.map.scope {
            for item in self.catalog.path(id).into_iter().skip(1) {
                let target = item.id.clone();
                trail = trail
                    .child(style::icon("ChevronRight", style::FG_TERTIARY).size(px(12.)))
                    .child(
                        div()
                            .id(format!("ancestor-{target}"))
                            .focusable()
                            .tab_stop(true)
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
                            .child(item.name.clone())
                            .on_click(cx.listener(move |v, _, w, cx| {
                                v.map_center(Some(target.clone()), w, cx);
                            })),
                    );
            }
        }
        div().child(trail)
    }
    fn map_status(&self) -> Div {
        let disk = &self.map.disk;
        let counts = totals(disk.folders, disk.lists);
        let text = if disk.branches.is_empty() && disk.lists == 0 && self.map.scope.is_some() {
            "This folder is empty.".into()
        } else if !self.map.query.is_empty() && self.map.matches.is_empty() {
            if disk.show {
                "No folders or lists found."
            } else {
                "No folders found. Turn on Show lists to search lists."
            }
            .into()
        } else if let Some(i) = self
            .map
            .hover
            .or_else(|| self.map.target())
            .and_then(|i| disk.branches.get(i))
        {
            let path = crate::browse::path(&self.catalog, &i.id);
            if i.folder {
                format!("{path} · {}", totals(i.folders, i.lists))
            } else {
                path
            }
        } else if disk.branches.is_empty() {
            if disk.lists > 0 {
                "Turn on Show lists to see your lists."
            } else if self.map.scope.is_some() {
                "This folder is empty."
            } else {
                "Use + beside Collection to make your first folder or list."
            }
            .into()
        } else if self.map.scope.is_some() {
            "Select the center to open this folder.".into()
        } else {
            "Drag to pan · Scroll to zoom".into()
        };
        div()
            .flex()
            .gap(px(10.))
            .items_center()
            .px(px(16.))
            .h(px(36.))
            .flex_shrink_0()
            .text_size(px(12.))
            .child(note(text).min_w_0().flex_1().truncate())
            .child(note(counts))
    }
}
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}
fn totals(folders: usize, lists: usize) -> String {
    format!("{} · {}", count(folders, "folder"), count(lists, "list"))
}
type XY = (f32, f32);
fn paint(
    bounds: Bounds<Pixels>,
    plot: &Plot,
    cam: Camera,
    hot: &[usize],
    phase: f32,
    window: &mut Window,
) {
    let frame = plot.frame;
    let (ox, oy) = frame.origin(cam);
    let at = |x, y| bounds.origin + point(px(ox + x), px(oy + y));
    let mut paths = HashMap::<(u32, bool), PathBuilder>::new();
    for mark in &plot.marks {
        let branch = &plot.disk.branches[mark.index];
        let (x, y) = (mark.x * phase, mark.y * phase);
        let (ax, ay, angle) = branch.parent.map_or((0., 0., branch.angle), |key| {
            let p = &plot.disk.branches[key];
            (
                p.x * frame.rx * plot.zoom * phase,
                p.y * frame.ry * plot.zoom * phase,
                p.angle,
            )
        });
        let length = (x - ax).hypot(y - ay) * 0.34;
        let (bx, by) = (
            f32::mul_add(angle.cos(), length, ax),
            f32::mul_add(angle.sin(), length, ay),
        );
        let (cx, cy) = (
            branch.angle.cos().mul_add(-length, x),
            branch.angle.sin().mul_add(-length, y),
        );
        if ax.min(bx).min(cx).min(x) + ox > frame.width
            || ax.max(bx).max(cx).max(x) + ox < 0.
            || ay.min(by).min(cy).min(y) + oy > frame.height
            || ay.max(by).max(cy).max(y) + oy < 0.
        {
            continue;
        }
        let active = hot.contains(&mark.index);
        if !active
            && !mark.background
            && ((ox + x).abs() > frame.width * 2. || (oy + y).abs() > frame.height * 2.)
        {
            continue;
        }
        let path = paths
            .entry((branch.color, active))
            .or_insert_with(|| PathBuilder::stroke(px(if active { 2. } else { 1. })));
        path.move_to(at(ax, ay));
        path.cubic_bezier_to(at(x, y), at(bx, by), at(cx, cy));
    }
    for ((color, active), path) in paths {
        if let Ok(path) = path.build() {
            let alpha = if active {
                0xee
            } else if hot.is_empty() {
                0x88
            } else {
                0x3e
            };
            window.paint_path(path, rgba((color << 8) | alpha));
        }
    }
    if phase < 1. {
        window.request_animation_frame();
    }
}
impl Workspace {
    fn map_node(
        &self,
        i: usize,
        xy: XY,
        width: f32,
        hot: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let branch = &self.map.disk.branches[i];
        let item = &self.catalog.items[&branch.id];
        let folder = item.folder();
        let label = if folder {
            format!("{} · {}", item.name, count(branch.lists, "list"))
        } else {
            item.name.clone()
        };
        let color = branch.color;
        let title = item.name.clone();
        let mut node = div()
            .id(format!("branch-{}", item.id))
            .role(gpui_kit::Role::Button)
            .aria_label(label.clone())
            .when(
                hot,
                gpui_kit::StatefulInteractiveElement::aria_active_descendant,
            )
            .absolute()
            .top(px(xy.1))
            .left(px(xy.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(15.))
            .gap(px(5.))
            .h(px(30.))
            .w(px(width))
            .px(px(if width > 30. { 8. } else { 4. }))
            .cursor_pointer()
            .text_size(px(12.))
            .bg(rgb(if hot {
                style::BG_SELECTED
            } else {
                style::BG_PANEL
            }))
            .when(folder, |d| {
                d.border_1()
                    .border_color(rgba((color << 8) | if hot { 0xe0 } else { 0x84 }))
            })
            .focusable()
            .tab_stop(true)
            .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
            .tooltip(move |_, cx| Tooltip::build(label.clone(), cx))
            .on_hover(cx.listener(move |v, state: &bool, _, cx| {
                if *state {
                    v.map.hover = Some(i);
                } else if v.map.hover == Some(i) {
                    v.map.hover = None;
                }
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |v, _, w, cx| v.open_branch(i, w, cx)))
            .test_support();
        let left = !folder && branch.x < 0.;
        let glyph = || style::icon(&item.icon, color).size(px(15.));
        if !left {
            node = node.child(glyph());
        }
        if width > 30. {
            node = node.child(div().min_w_0().truncate().child(title));
            if folder && branch.lists > 0 {
                node = node.child(note(branch.lists.to_string()).text_size(px(11.)));
            }
        }
        if left {
            node = node.child(glyph());
        }
        node
    }
    fn map_avatar(&self, x: f32, y: f32, cx: &Context<'_, Self>) -> impl IntoElement {
        let folder = self
            .map
            .scope
            .as_ref()
            .and_then(|id| self.catalog.items.get(id));
        let title = folder.map_or_else(
            || "Open Collection".into(),
            |f| format!("Open folder {}", f.name),
        );
        let mut center = div()
            .id("map-center")
            .role(gpui_kit::Role::Button)
            .aria_label(title.clone())
            .absolute()
            .left(px(x - 28.))
            .top(px(y - 28.))
            .size(px(56.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(style::BG_SELECTED))
            .border_1()
            .border_color(rgb(folder.map_or(style::BORDER_STRONG, |f| f.color)))
            .text_size(px(20.))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
            .tooltip(move |_, cx| Tooltip::build(title.clone(), cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|v, _, w, cx| v.open_center(w, cx)))
            .test_support();
        if let Some(item) = folder {
            center = center.child(style::icon(&item.icon, item.color).size(px(26.)));
        } else {
            center = center.child(
                self.library
                    .name
                    .chars()
                    .take(1)
                    .collect::<String>()
                    .to_uppercase(),
            );
        }
        center
    }
    pub(super) fn map_view(
        &mut self,
        width: f32,
        height: f32,
        left: f32,
        cx: &Context<'_, Self>,
    ) -> Div {
        let frame = Frame::new(width, height - 52. - 48. - 32. - 36.);
        let cam = self.nav.current.camera;
        let plot = self.map.plot(frame, cam.zoom);
        let (ox, oy) = frame.origin(cam);
        let trace = plot.disk.path(self.map.hover.or_else(|| self.map.target()));
        let draw = plot.clone();
        let hot = trace.clone();
        let t = self
            .map
            .start
            .filter(|_| !cx.reduce_motion())
            .map_or(1., |start| (start.elapsed().as_secs_f32() / 0.18).min(1.));
        let phase = 1. - (1. - t).powi(3);
        let pivot = move |p: Point<Pixels>| {
            (
                (f32::from(p.x) - left - width / 2.) / frame.rx,
                (f32::from(p.y) - 132. - frame.height / 2.) / frame.ry,
            )
        };
        let mut stage = div()
            .id("map-canvas")
            .relative()
            .overflow_hidden()
            .w_full()
            .h(px(frame.height))
            .flex_shrink_0()
            .on_scroll(cx.listener(move |v, e: &gpui_kit::ScrollEvent, _, cx| {
                let (x, y) = pivot(e.position);
                let delta = f32::from(e.delta.pixel_delta(px(24.)).y);
                v.nav.current.camera.scale((delta / 220.).exp(), x, y);
                cx.stop_propagation();
                cx.notify();
            }))
            .on_pinch(cx.listener(move |v, e: &gpui_kit::PinchEvent, _, cx| {
                let (x, y) = pivot(e.position);
                v.nav.current.camera.scale(1. + e.delta, x, y);
                cx.stop_propagation();
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, e: &gpui_kit::MouseDownEvent, w, cx| {
                    v.map.drag = Some(e.position);
                    v.focus.focus(w, cx);
                }),
            )
            .on_mouse_move(cx.listener(move |v, e: &gpui_kit::MouseMoveEvent, _, cx| {
                if let Some(from) = v.map.drag
                    && e.pressed_button == Some(MouseButton::Left)
                {
                    let delta = e.position - from;
                    v.map.drag = Some(e.position);
                    v.nav
                        .current
                        .camera
                        .pan(f32::from(delta.x) / frame.rx, f32::from(delta.y) / frame.ry);
                    cx.notify();
                }
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), w, _| paint(bounds, &draw, cam, &hot, phase, w),
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(self.map_avatar(ox, oy, cx))
            .test_support();
        for (i, x, y, width) in plot.labels(cam) {
            stage = stage.child(self.map_node(i, (x, y), width, trace.contains(&i), cx));
        }
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .h_full()
            .bg(rgb(style::BG_APP))
            .child(self.map_tools(cx))
            .child(self.map_path(cx))
            .child(stage)
            .child(self.map_status())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::demo_window;
    use super::*;
    use gpui_kit::{TestAppContext, test::TestWindowExt as _};
    #[gpui_kit::test]
    fn native_map(cx: &mut TestAppContext) {
        let run = exercise(cx);
        assert!(run.is_ok(), "{run:?}");
    }
    #[gpui_kit::test]
    fn refresh_map(cx: &mut TestAppContext) {
        let run = refresh(cx);
        assert!(run.is_ok(), "{run:?}");
    }
    fn refresh(cx: &mut TestAppContext) -> anyhow::Result<()> {
        let (shell, window, _events) = demo_window(cx, false)?;
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.click("location-map", cx);
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.click("Show lists", cx);
            w.render_frame(cx);
            w.press("/", cx);
            w.input("a", cx);
        })?;
        cx.run_until_parked();
        let initial = cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.press("down", cx);
            let m = &shell.read(cx).map;
            let name = m.target().map(|n| m.disk.branches[n].id.clone());
            assert!(name.is_some());
            shell.update(cx, |v, cx| {
                let mut data = v.library.clone();
                data.inbox = Some(std::sync::Arc::default());
                v.receive(data, cx);
            });
            name
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            let map = &shell.read(cx).map;
            assert_eq!(
                map.target().map(|n| map.disk.branches[n].id.clone()),
                initial
            );
        })?;
        Ok(())
    }
    fn exercise(cx: &mut TestAppContext) -> anyhow::Result<()> {
        let (shell, window, _events) = demo_window(cx, false)?;
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.click("location-map", cx);
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            let view = shell.read(cx);
            assert!(!view.map.disk.show);
            assert_eq!(view.map.disk.branches.len(), 2);
            assert_eq!(view.map.disk.lists, 8);
            let id = view.map.disk.branches[0].id.clone();
            assert_eq!(view.catalog.items[&id].name, "Moods");
            w.click("Show lists", cx);
            w.render_frame(cx);
            assert_eq!(shell.read(cx).map.disk.branches.len(), 10);
            w.click("Show lists", cx);
            w.render_frame(cx);
            w.press("right", cx);
            assert_eq!(shell.read(cx).map.keyboard, Some(0));
            w.press("shift-left", cx);
            assert!(shell.read(cx).nav.current.camera.x < shell.read(cx).map.disk.branches[0].x);
            w.press("enter", cx);
            w.render_frame(cx);
            let view = shell.read(cx);
            assert_eq!(view.nav.current.folder.as_ref(), Some(&id));
            assert!(view.map.disk.show && view.map.disk.automatic);
            assert_eq!(view.map.disk.branches.len(), 3);
            assert_eq!(view.device.show_lists, Some(false));
            assert!(
                view.map
                    .disk
                    .branches
                    .iter()
                    .all(|b| b.color == view.catalog.items[&id].color)
            );
            w.press("/", cx);
            w.input("late", cx);
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            let id = shell
                .read(cx)
                .nav
                .current
                .folder
                .clone()
                .unwrap_or_default();
            w.render_frame(cx);
            assert_eq!(shell.read(cx).map.matches.len(), 1);
            let zoom = shell.read(cx).nav.current.camera.zoom;
            assert!(zoom > 1.);
            w.press("enter", cx);
            let v = shell.read(cx);
            assert_eq!(v.catalog.items[&v.nav.current.id].name, "Late night");
            w.render_frame(cx);
            w.click("Back", cx);
            let view = shell.read(cx);
            assert_eq!(view.nav.current.camera.zoom.to_bits(), zoom.to_bits());
            shell.update(cx, |v, cx| {
                v.nav.current.camera.scale(10., 0.8, 0.);
                if let Some(item) = v.catalog.items.get_mut(&id) {
                    item.children.clear();
                }
                v.map.invalidate();
                v.map_update(false, cx);
                assert!(v.map.disk.branches.is_empty());
                assert_eq!(v.nav.current.camera.x.to_bits(), 0_f32.to_bits());
                assert_eq!(v.nav.current.camera.zoom.to_bits(), 1_f32.to_bits());
                assert_eq!(v.nav.current.folder.as_ref(), Some(&id));
                v.catalog.items.remove(&id);
                v.nav.reconcile(&v.catalog);
                v.map_update(false, cx);
                assert!(v.nav.current.folder.is_none());
                assert_eq!(v.map.disk.branches.len(), 1);
                assert_eq!(v.device.show_lists, Some(false));
            });
        })?;
        Ok(())
    }
}
