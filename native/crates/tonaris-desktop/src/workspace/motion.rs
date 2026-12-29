//! Short transitions, scoped to mounted controls. GPUI samples from the
//! current value on reversal and requests frames only until the target is met.
use super::content::{count, units};
use crate::style;
use gpui_kit::{
    App, Div, MouseButton, RenderOnce, Stateful, Transformation, Window,
    base::{Interpolate as _, Presence, Transition, transition},
    canvas, div, fill,
    prelude::*,
    px, radians, rgb,
};
use std::{cell::Cell, rc::Rc, time::Duration};

pub(super) const PRESS: Duration = Duration::from_millis(70);
pub const STATE: Duration = Duration::from_millis(100);
pub(super) const CHOICE: Duration = Duration::from_millis(120);
pub(super) const MODE: Duration = Duration::from_millis(140);
pub(super) const DIALOG: Duration = Duration::from_millis(150);
pub(super) const PANEL: Duration = Duration::from_millis(160);
pub(super) const REORDER: Duration = Duration::from_millis(160);
pub(super) const SIDEBAR: Duration = Duration::from_millis(180);
pub(super) const NOTICE: Duration = Duration::from_millis(180);

pub(super) fn duration(time: Duration, w: &Window) -> Duration {
    if w.last_input_was_keyboard() {
        Duration::ZERO
    } else {
        time
    }
}

pub(super) fn slide(time: Duration) -> Transition {
    Transition::new(time).ease(|t| t * t * 2f32.mul_add(-t, 3.))
}

pub(super) fn enter(
    id: impl Into<gpui_kit::base::TransitionId>,
    time: Duration,
    w: &mut Window,
    cx: &mut App,
) -> f32 {
    if w.last_input_was_keyboard() {
        return 1.;
    }
    Presence::new(id, true)
        .transition(Transition::new(time))
        .sample(w, cx)
        .progress
}

// The state lives under the parent button/option id, even in a virtual list.
// Newly mounted rows take their current value immediately.
#[derive(IntoElement)]
pub(super) enum Mark {
    Disclosure(bool),
    Check(bool),
    Selection(bool),
}
impl RenderOnce for Mark {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let (key, on, time) = match self {
            Self::Disclosure(on) => ("disclosure", on, CHOICE),
            Self::Check(on) => ("tick", on, STATE),
            Self::Selection(on) => ("selection", on, STATE),
        };
        let duration = duration(time, w);
        let t = transition(key, f32::from(on), slide(duration), w, cx);
        match self {
            Self::Disclosure(_) => style::icon("ChevronRight", style::FG_TERTIARY)
                .size(px(12.))
                .with_transformation(Transformation::rotate(radians(
                    std::f32::consts::FRAC_PI_2 * t,
                )))
                .into_any_element(),
            Self::Check(_) => {
                let mix = |base| rgb(base).blend(rgb(style::ACCENT_FILL).opacity(t));
                div()
                    .size(px(16.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(mix(style::BORDER_STRONG))
                    .bg(mix(style::BG_PANEL))
                    .when(t > 0., |d| {
                        d.child(
                            style::icon("Check", style::ON_ACCENT)
                                .size(px(13.))
                                .opacity(t),
                        )
                    })
                    .into_any_element()
            }
            Self::Selection(_) => div()
                .absolute()
                .inset(px(-3.))
                .rounded(px(8.))
                .when(t > 0., |d| {
                    d.border_2().border_color(rgb(style::FOCUS).opacity(t))
                })
                .into_any_element(),
        }
    }
}

// Read the actual segment rectangles every frame. Only the selected index
// interpolates, so unequal labels, resizing and scrolling track exactly.
pub(super) fn indicator(group: Div, key: &'static str, selected: usize) -> Div {
    let rects = Rc::new(Cell::new(Vec::new()));
    let measured = rects.clone();
    group
        .relative()
        .on_children_prepainted(move |children, _, _| measured.set(children))
        .child(
            canvas(
                move |_, w, cx| transition(key, units(selected), slide(duration(CHOICE, w)), w, cx),
                move |_, index, w, _| {
                    let bounds = rects.take();
                    // The canvas is the first child and paints behind all labels.
                    let i = count(index) + 1;
                    if let Some(first) = bounds.get(i) {
                        let last = bounds.get(i + 1).unwrap_or(first);
                        let rect = first.interpolate(last, index.fract());
                        w.paint_quad(fill(rect, rgb(style::BG_SELECTED)).corner_radii(px(4.)));
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
}

// An absolute wash leaves the label and the hit target in place. The
// previous frame's handlers own the value until prepaint installs new ones.
pub(super) fn press(button: Stateful<Div>) -> Stateful<Div> {
    let held = Rc::new(Cell::new(false));
    let event = |down| {
        let held = held.clone();
        move |w: &mut Window| {
            if held.replace(down) != down {
                w.refresh();
            }
        }
    };
    let down = event(true);
    let up = event(false);
    let outside = event(false);
    button
        .on_mouse_down(MouseButton::Left, move |_, w, _| down(w))
        .on_mouse_up(MouseButton::Left, move |_, w, _| up(w))
        .on_mouse_up_out(MouseButton::Left, move |_, w, _| outside(w))
        .child(
            canvas(
                move |_, w, cx| {
                    w.with_global_id("button-down".into(), |id, w| {
                        w.with_element_state(id, |previous: Option<Rc<Cell<bool>>>, w| {
                            held.set(w.is_window_active() && previous.is_some_and(|p| p.get()));
                            ((), held.clone())
                        });
                    });
                    transition(
                        "press",
                        f32::from(held.get()),
                        Transition::new(PRESS),
                        w,
                        cx,
                    )
                },
                |bounds, t, w, _| {
                    if t > 0. {
                        w.paint_quad(
                            fill(bounds, rgb(style::FG_PRIMARY).opacity(t * 0.10))
                                .corner_radii(px(5.)),
                        );
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
}

#[derive(Clone, Copy)]
pub(super) enum Origin {
    Center,
    Left,
    Right,
}

// Scale the floating surface from its anchor. Keep the content and its hit
// boxes at their final measurements from the first frame, even for text input.
pub(super) fn surface(t: f32, origin: Origin, radius: f32) -> Div {
    let edge = gpui_kit::relative((1. - t) * 0.02);
    let background = div()
        .absolute()
        .inset_0()
        .bg(rgb(style::BG_RAISED))
        .border_1()
        .border_color(rgb(style::BORDER_SUBTLE))
        .rounded(px(radius))
        .shadow_lg();
    let background = match origin {
        Origin::Center => background.inset(gpui_kit::relative((1. - t) * 0.01)),
        Origin::Left => background.right(edge).bottom(edge),
        Origin::Right => background.left(edge).bottom(edge),
    };
    // A dark menu over album artwork needs contrast even on the first frame.
    div()
        .relative()
        .opacity(t.mul_add(0.35, 0.65))
        .child(background)
}

#[cfg(test)]
mod tests {
    use crate::workspace::tests::demo_window_at;
    use gpui_kit::{AppContext as _, TestAppContext, px, test::TestWindowExt as _};
    use std::time::Duration;

    #[gpui_kit::test]
    fn desktop_pointer_motion(cx: &mut TestAppContext) {
        let result = exercise(cx);
        assert!(result.is_ok(), "{result:?}");
    }
    fn exercise(cx: &mut TestAppContext) -> anyhow::Result<()> {
        let (shell, window, _events) = demo_window_at(cx, false, 960., 680.)?;
        let root = "location-root";
        let edge = cx.update_window(window, |_, w, cx| {
            cx.set_reduce_motion(false);
            w.render_frame(cx);
            let edge = w.find(root).bounds().right();
            w.click("Toggle sidebar", cx);
            w.render_frame(cx);
            assert!(shell.read(cx).device.sidebar_hidden);
            assert_eq!(edge, w.find(root).bounds().right());
            edge
        })?;
        cx.executor().advance_clock(super::SIDEBAR / 2);
        cx.update_window(window, |_, w, cx| {
            w.simulate_next_frame(cx);
            w.render_frame(cx);
            let halfway = w.find(root).bounds().right();
            assert!(
                halfway > px(0.) && halfway < edge,
                "{halfway:?} of {edge:?}"
            );
            w.click("Toggle sidebar", cx);
            w.render_frame(cx);
            assert_eq!(halfway, w.find(root).bounds().right());
        })?;
        cx.executor().advance_clock(super::SIDEBAR);
        cx.update_window(window, |_, w, cx| {
            w.simulate_next_frame(cx);
            w.render_frame(cx);
            assert_eq!(edge, w.find(root).bounds().right());
            w.click("Toggle panel", cx);
            w.render_frame(cx);
            assert!(shell.read(cx).nav.current.panel);
        })?;
        cx.executor().advance_clock(super::PANEL / 2);
        let edge = cx.update_window(window, |_, w, cx| {
            w.simulate_next_frame(cx);
            w.render_frame(cx);
            w.find("Close panel").bounds().right()
        })?;
        cx.executor().advance_clock(super::PANEL);
        cx.update_window(window, |_, w, cx| {
            w.simulate_next_frame(cx);
            w.render_frame(cx);
            assert!(w.find("Close panel").bounds().right() < edge);
            w.click("Close panel", cx);
            w.render_frame(cx);
            assert!(!shell.read(cx).nav.current.panel);
            assert!(w.try_find("Close panel").is_some());
            // Changing the preference also interrupts a transition in flight.
            cx.set_reduce_motion(true);
            w.render_frame(cx);
            assert!(w.try_find("Close panel").is_none());
            w.click("Toggle sidebar", cx);
            w.render_frame(cx);
            assert!(w.try_find(root).is_none());
        })?;
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.update_window(window, |_, w, cx| {
            w.simulate_next_frame(cx);
            w.render_frame(cx);
            assert_eq!(w.simulate_next_frame(cx), 0);
            // Keyboard shortcuts snap View/Edit and popovers without scheduling motion frames.
            cx.set_reduce_motion(false);
            w.press("e", cx);
            w.render_frame(cx);
            assert!(shell.read(cx).device.editing);
            assert_eq!(w.simulate_next_frame(cx), 0);
            w.press("v", cx);
            w.render_frame(cx);
            assert!(shell.read(cx).dialog == Some(crate::workspace::Dialog::Display));
            assert_eq!(w.simulate_next_frame(cx), 0);
        })?;
        Ok(())
    }
}
