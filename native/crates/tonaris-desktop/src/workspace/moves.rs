use super::{Dialog, Workspace, content::units, motion, page::Page};
use crate::style;
use gpui_kit::{Div, KeyDownEvent, Stateful, Window, div, point, prelude::*, px, rgb};
use tonaris_sync::core::wire::SortMode;

// Only animate a confirmed manual drop in its original section. New rows,
// scrolling, remote changes and keyboard reorders have no pending move.
pub(super) struct Reorder {
    from: usize,
    to: usize,
    id: String,
    group: std::ops::Range<usize>,
    started: std::time::Instant,
    progress: f32,
}

impl Reorder {
    fn previous(&self, index: usize) -> usize {
        if index == self.to {
            self.from
        } else if (self.from..self.to).contains(&index) {
            index + 1
        } else if (self.to..=self.from).contains(&index) {
            index - 1
        } else {
            index
        }
    }

    pub(super) fn offset(
        &self,
        index: usize,
        columns: usize,
        width: f32,
        height: f32,
    ) -> (f32, f32) {
        let before = self.previous(index);
        if before == index || !self.group.contains(&index) {
            return (0., 0.);
        }
        let old = before - self.group.start;
        let new = index - self.group.start;
        let remaining = 1. - self.progress;
        let dx = units(old % columns) - units(new % columns);
        let dy = units(old / columns) - units(new / columns);
        // Keep long jumps and wraps local to the destination.
        (
            remaining * dx.clamp(-1., 1.) * width,
            remaining * dy.clamp(-1., 1.) * height,
        )
    }
}

pub(super) struct Drag {
    route: String,
    pub id: String,
    group: &'static str,
    from: usize,
    pub label: String,
}
pub(super) struct Label(pub String);
impl Drag {
    pub(super) const fn tree(id: String, label: String) -> Self {
        Self {
            route: String::new(),
            id,
            label,
            group: "",
            from: 0,
        }
    }
}
impl Render for Label {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .p(px(8.))
            .rounded_md()
            .shadow_md()
            .bg(rgb(style::BG_SELECTED))
            .text_color(rgb(style::FG_PRIMARY))
            .child(self.0.clone())
    }
}
impl Workspace {
    pub(super) fn active_index(&self, p: &Page) -> usize {
        self.cursor_id
            .as_ref()
            .and_then(|id| p.order.iter().position(|k| k == id))
            .unwrap_or_default()
    }
    pub(super) fn activate(&mut self, id: &str, w: &mut Window, cx: &mut Context<'_, Self>) {
        if self.catalog.items.contains_key(id) {
            self.go(id, w, cx);
            return;
        }
        if !self.finish_editor(w, cx) {
            return;
        }
        self.inspector
            .last
            .insert(self.nav.current.id.clone(), id.into());
        self.inspector.scroll = gpui_kit::ScrollHandle::new();
        self.inspector.review = false;
        self.focus.focus(w, cx);
        self.cursor_id = Some(id.into());
        self.nav.current.selection = self.cursor_id.clone();
        self.nav.current.panel = true;
        self.drawer = false;
        self.save();
        cx.notify();
    }
    pub(super) fn choose(&mut self, at: usize, cx: &mut Context<'_, Self>) {
        let Some(p) = &self.page else { return };
        let Some(id) = p.order.get(at) else { return };
        self.cursor_id = Some(id.clone());
        if p.albums.contains_key(id)
            && self.nav.current.selection.is_some()
            && self
                .inspector
                .editor
                .as_ref()
                .is_none_or(|e| e.panel() && !e.changed(cx))
        {
            self.inspector.last.insert(p.route.clone(), id.clone());
            self.inspector.scroll = gpui_kit::ScrollHandle::new();
            self.nav.current.selection = Some(id.clone());
        }
        if !p.gatefold
            && let Some(band) = self.metrics.iter().find(|r| r.range.contains(&at))
        {
            let y = units((at - band.range.start) / self.columns).mul_add(band.height, band.top);
            let offset = -f32::from(self.scroll.offset().y);
            let height = f32::from(self.scroll.bounds().size.height);
            let target = if y < offset + 28. {
                (y - 28.).max(0.)
            } else {
                offset.max(y + band.height - height)
            };
            self.scroll.set_offset(point(px(0.), px(-target)));
        }
        self.message = None;
        self.remember_scroll(cx);
        cx.notify();
    }
    pub(super) fn reorder(
        &mut self,
        from: usize,
        to: usize,
        after: bool,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(p) = &self.page else { return };
        let Some(group) = p.group(from) else { return };
        let target = to + usize::from(after) - usize::from(from < to);
        if from == target {
            return;
        }
        if let Some(command) = p.move_item(from, to, after) {
            self.cursor_id = Some(p.order[from].clone());
            let name = p
                .albums
                .get(&p.order[from])
                .map(|a| &a.title)
                .or_else(|| self.catalog.items.get(&p.order[from]).map(|i| &i.name))
                .map_or("item", String::as_str);
            self.message = Some(format!(
                "Moved {name} to position {} of {}",
                target - group.start + 1,
                group.len()
            ));
            self.submit(Some(command));
            cx.notify();
        }
    }
    pub(super) fn sample_reorder(&mut self, p: &Page, w: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(movement) = &mut self.reorder_motion else {
            return;
        };
        let now = cx.background_executor().now();
        if cx.reduce_motion()
            || w.last_input_was_keyboard()
            || p.sort != SortMode::Manual
            || p.gatefold
            || p.group(movement.to).as_ref() != Some(&movement.group)
            || now.saturating_duration_since(movement.started) > std::time::Duration::from_secs(1)
        {
            self.reorder_motion = None;
        } else if p.order.get(movement.to) == Some(&movement.id) {
            movement.progress = motion::enter("manual-drop", motion::REORDER, w, cx);
            if movement.progress >= 1. {
                self.reorder_motion = None;
            }
        } else if movement.progress < 1. {
            // A second change superseded the drop while the cells were moving.
            self.reorder_motion = None;
        }
    }
    pub(super) fn movable(
        &self,
        mut cell: Stateful<Div>,
        p: &Page,
        index: usize,
        grid: bool,
        size: f32,
        cx: &Context<'_, Self>,
    ) -> Stateful<Div> {
        if let Some(movement) = &self.reorder_motion
            && let Some(band) = self.metrics.last()
        {
            let (dx, dy) = movement.offset(index, self.columns, size + 16., band.height);
            cell = cell.left(px(dx)).top(px(dy));
        }
        let id = &p.order[index];
        let label = p
            .albums
            .get(id)
            .map(|a| a.title.clone())
            .or_else(|| self.catalog.items.get(id).map(|i| i.name.clone()))
            .unwrap_or_default();
        let group = p
            .sections
            .iter()
            .find(|(_, r)| r.contains(&index))
            .map_or("", |s| s.0);
        let route = p.route.clone();
        let drag = Drag {
            from: index,
            route: route.clone(),
            id: id.clone(),
            group,
            label,
        };
        let target = id.clone();
        let cell = if grid {
            cell.on_drag(drag, |drag, _, _, cx| cx.new(|_| Label(drag.label.clone())))
        } else {
            let handle = div()
                .id(format!("move-{id}"))
                .role(gpui_kit::Role::Button)
                .aria_label("Move to position")
                .text_size(px(16.))
                .text_color(rgb(style::FG_TERTIARY))
                .px(px(4.))
                .cursor_grab()
                .child("⠿")
                .on_drag(drag, |drag, _, _, cx| cx.new(|_| Label(drag.label.clone())))
                .on_click(cx.listener(move |v, _, w, cx| {
                    cx.stop_propagation();
                    v.cursor_id = Some(target.clone());
                    v.open(Dialog::Position, w, cx);
                }));
            cell.child(handle)
        };
        cell.drag_over::<Drag>(move |d, drag, _, _| {
            if drag.group != group || drag.route != route || drag.from == index {
                return d;
            }
            let d = match (grid, drag.from < index) {
                (true, true) => d.border_r_2(),
                (false, true) => d.border_b_2(),
                (true, false) => d.border_l_2(),
                (false, false) => d.border_t_2(),
            };
            d.border_color(rgb(style::FOCUS))
        })
        .on_drop(cx.listener(move |v, drag: &Drag, _, cx| {
            if let Some(page) = &v.page
                && page.route == drag.route
                && let Some(from) = page.order.iter().position(|id| *id == drag.id)
            {
                if !cx.reduce_motion()
                    && from != index
                    && let Some(group) = page.group(from).filter(|group| group.contains(&index))
                {
                    v.reorder_motion = Some(Reorder {
                        from,
                        to: index,
                        id: drag.id.clone(),
                        group,
                        started: cx.background_executor().now(),
                        progress: 1.,
                    });
                }
                v.reorder(from, index, from < index, cx);
            }
        }))
    }
    pub(super) fn collection_key(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(p) = self.page.clone() else {
            return false;
        };
        if p.order.is_empty() || p.route == "shared" {
            return false;
        }
        let key = e.keystroke.key.as_str();
        let mods = e.keystroke.modifiers;
        let at = self.active_index(&p);
        if mods.alt && matches!(key, "up" | "down") {
            if p.sort != SortMode::Manual {
                self.open(Dialog::Manual, w, cx);
                return true;
            }
            if let Some(g) = p.group(at) {
                let below = key == "down";
                let to = match (below, mods.shift) {
                    (true, true) => g.end - 1,
                    (true, false) => (at + 1).min(g.end - 1),
                    (false, true) => g.start,
                    (false, false) => at.saturating_sub(1).max(g.start),
                };
                self.reorder(at, to, below, cx);
            }
            return true;
        }
        if mods.alt || ((mods.platform || mods.control) && !matches!(key, "home" | "end")) {
            return false;
        }
        let last = p.order.len() - 1;
        let previous = if at == 0 && p.gatefold {
            last
        } else {
            at.saturating_sub(1)
        };
        let next = if at == last && p.gatefold {
            0
        } else {
            (at + 1).min(last)
        };
        let ends = p.gatefold || mods.platform || mods.control || p.layout == "rows";
        let to = match key {
            "/" if p.gatefold => {
                self.open(Dialog::Index, w, cx);
                return true;
            }
            "o" if p.albums.contains_key(&p.order[at]) => {
                self.open(Dialog::Services, w, cx);
                return true;
            }
            // A tabbed button handles Enter on key-up. Don't move its focus first.
            "enter" if self.focus.is_focused(w) => {
                let target = p.order[at].clone();
                let edit = self.device.editing && p.albums.contains_key(&target);
                self.activate(&target, w, cx);
                if edit && self.nav.current.selection.as_ref() == Some(&target) {
                    self.start_editor(Some("title"), w, cx);
                }
                return true;
            }
            "k" | "left" => previous,
            "j" | "right" => next,
            "up" => at.saturating_sub(self.columns),
            "down" => (at + self.columns).min(last),
            "home" if ends => 0,
            "end" if ends => last,
            "home" => at / self.columns * self.columns,
            "end" => ((at / self.columns + 1) * self.columns - 1).min(last),
            _ => return false,
        };
        if self.finish_editor(w, cx) {
            self.choose(to, cx);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Reorder;

    #[test]
    fn only_dropped_range_moves_and_wraps_stay_within_a_cell() {
        let mut motion = Reorder {
            from: 3,
            to: 7,
            id: "album".into(),
            group: 2..9,
            progress: 0.5,
            started: std::time::Instant::now(),
        };
        assert_eq!(
            (2..9).map(|i| motion.previous(i)).collect::<Vec<_>>(),
            [2, 4, 5, 6, 7, 3, 8]
        );
        assert_eq!(motion.offset(1, 3, 180., 240.), (0., 0.));
        assert_eq!(motion.offset(4, 3, 180., 240.), (-90., 120.));
        assert_eq!(motion.offset(7, 1, 180., 36.), (0., -18.));
        std::mem::swap(&mut motion.from, &mut motion.to);
        assert_eq!(
            (2..9).map(|i| motion.previous(i)).collect::<Vec<_>>(),
            [2, 7, 3, 4, 5, 6, 8]
        );
    }
}
