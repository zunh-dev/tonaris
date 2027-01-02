use super::{Edge, Layout, Workspace, editor::Editor, motion, workspace_body};
use gpui_kit::{
    Context, Div, MouseButton, ScrollHandle, Window, base::transition, div, prelude::*, px,
};
use std::time::Duration;

/// Presentation state only. Never persist an intermediate width or change
/// the route, focus or editor lifetime to wait for an animation.
#[derive(Default)]
pub(super) struct Panes {
    sidebar: f32,
    pub panel: f32,
    pub docked: bool,
    pub overlay: bool,
    pub selection: Option<String>,
    pub scroll: ScrollHandle,
    pub leaving: Option<Editor>,
    route: String,
    standalone: bool,
}

impl Workspace {
    fn sidebar_view(&self, width: f32, closing: bool, cx: &Context<'_, Self>) -> Div {
        div()
            .relative()
            .flex_shrink_0()
            .h_full()
            .w(px(width))
            .overflow_hidden()
            .child(
                self.tree_view(self.panes.sidebar, cx)
                    .absolute()
                    .top_0()
                    .right_0(),
            )
            .when(closing, |d| d.child(div().absolute().inset_0().occlude()))
    }

    fn panel_progress(
        &mut self,
        layout: &Layout,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> f32 {
        let current = &self.nav.current;
        let open = layout.panel > 0.;
        let same_page =
            self.panes.route == current.id && !self.panes.standalone && !current.standalone;
        let duration = if same_page && self.drag.is_none() {
            motion::duration(motion::PANEL, w)
        } else {
            Duration::ZERO
        };
        let progress = transition(
            "inspector-open",
            f32::from(open),
            motion::slide(duration),
            w,
            cx,
        );
        self.panes.route.clone_from(&current.id);
        self.panes.standalone = current.standalone;
        if open || progress <= 0. {
            self.panes.panel = layout.panel;
            self.panes.docked = layout.docked;
            self.panes.overlay = layout.overlay;
            self.panes.selection.clone_from(&current.selection);
            self.panes.scroll = self.inspector.scroll.clone();
            self.panes.leaving = None;
        } else if self.panes.leaving.is_none()
            && self
                .inspector
                .editor
                .as_ref()
                .is_some_and(|e| e.panel() && self.panes.selection.as_ref() == Some(&e.id))
        {
            // Let the departing form finish painting without keeping a live
            // draft in the inspector or flashing the list underneath it.
            self.panes.leaving = self.inspector.editor.take();
        }
        progress
    }

    pub(super) fn panes(
        &mut self,
        width: f32,
        layout: &Layout,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Div {
        let open = layout.sidebar > 0.;
        if open {
            self.panes.sidebar = layout.sidebar;
        }
        let key = if layout.drawer {
            "drawer-open"
        } else {
            "sidebar-open"
        };
        let duration = if self.drag.is_some() {
            Duration::ZERO
        } else {
            motion::duration(motion::SIDEBAR, w)
        };
        let fraction = transition(key, f32::from(open), motion::slide(duration), w, cx);
        let visible = (self.panes.sidebar * fraction).round();
        let mut body = workspace_body();
        if visible > 0. && !layout.drawer {
            body = body.child(self.sidebar_view(visible, !open, cx));
        }
        if let Some(page) = self.visible_page() {
            let progress = self.panel_progress(layout, w, cx);
            self.sample_reorder(&page, w, cx);
            self.prepare_album(&page, w, cx);
            self.prepare_list(&page, w, cx);
            if !self.nav.current.standalone
                || !self.nav.current.panel
                || self.nav.current.selection.is_none()
            {
                // Commit grid columns once per toggle. The sidebar clips to
                // its animated width without resizing every sleeve per frame.
                body = body.child(self.center(
                    width,
                    w.viewport_size().height.into(),
                    layout,
                    &page,
                    cx,
                ));
            }
            if layout.panel > 0. || progress > 0. {
                let shift = px((1. - progress) * 14.);
                let closing = layout.panel <= 0.;
                let panel = self
                    .panel(&page, cx)
                    .opacity(progress)
                    .when(layout.overlay || closing, |d| {
                        d.absolute().top_0().right(-shift)
                    })
                    .when(!layout.overlay && !closing, |d| d.relative().left(shift))
                    .when(closing, |d| d.child(div().absolute().inset_0().occlude()));
                body = body.child(panel);
            }
            if layout.panel > 0. && progress >= 1. {
                body = body.child(Self::divider(Edge::Panel, layout.panel, cx));
            }
        } else {
            self.panes.leaving = None;
            body = body.child(div().m_auto().child(self.failure.unwrap_or("Opening…")));
        }
        if layout.drawer && visible > 0. {
            if open {
                body = body.child(div().absolute().inset_0().occlude().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|v, _, w, cx| v.toggle_sidebar(w, cx)),
                ));
            }
            body = body.child(
                self.sidebar_view(visible, !open, cx)
                    .absolute()
                    .top_0()
                    .left_0()
                    .occlude(),
            );
        }
        if open && fraction >= 1. {
            body = body.child(Self::divider(Edge::Sidebar, layout.sidebar, cx));
        }
        body
    }
}
