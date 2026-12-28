use crate::startup::Options;
use gpui_kit::AppContext as _;
use gpui_kit::{App, Bounds, Context, Pixels, Window, WindowBounds, point, px, size};
use std::path::PathBuf;
use tonaris_sync::Paths;

pub struct Frame {
    path: Option<PathBuf>,
    preset: Option<(u16, u16)>,
}

impl Frame {
    pub fn new(options: &Options) -> Self {
        let path = if options.preset.is_none() && !options.demo && !options.smoke {
            Paths::system(&options.api, "desktop")
                .ok()
                .and_then(|p| p.window_file())
        } else {
            None
        };
        Self {
            path,
            preset: options.preset,
        }
    }

    pub fn bounds(&self, cx: &App) -> Bounds<Pixels> {
        if let Some(path) = &self.path
            && let Ok(raw) = std::fs::read(path)
            && let Ok(coords) = serde_json::from_slice::<[f32; 4]>(&raw)
            && let Some(bounds) = restore(coords, cx.displays().iter().map(|d| d.bounds()))
        {
            return bounds;
        }
        let (width, height) = self.preset.unwrap_or((1280, 800));
        Bounds::centered(None, size(px(width.into()), px(height.into())), cx)
    }
    pub fn track<T: 'static>(self, w: &mut Window, cx: &Context<'_, T>) {
        let Some(path) = self.path else {
            return;
        };
        let mut save: Option<gpui_kit::Task<()>> = None;
        cx.observe_window_bounds(w, move |_, w, cx| {
            if let WindowBounds::Windowed(b) = w.window_bounds() {
                let path = path.clone();
                let coords = [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from);
                let delay = cx
                    .background_executor()
                    .timer(std::time::Duration::from_millis(100));
                drop(save.take());
                save.replace(cx.background_spawn(async move {
                    delay.await;
                    if let Ok(raw) = serde_json::to_vec(&coords) {
                        let _ = std::fs::write(path, raw);
                    }
                }));
            }
        })
        .detach();
    }
}

fn restore(
    [x, y, width, height]: [f32; 4],
    displays: impl Iterator<Item = Bounds<Pixels>>,
) -> Option<Bounds<Pixels>> {
    if width < 520. || height < 480. {
        return None;
    }
    let window = Bounds::new(point(px(x), px(y)), size(px(width), px(height)));
    displays
        .into_iter()
        .any(|d| {
            d.contains(&window.origin)
                && d.contains(&point(px(x + width - 1.), px(y + height - 1.)))
        })
        .then_some(window)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignores_missing_monitor() {
        let screen = Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.)));
        assert!(restore([1440., 32., 1280., 800.], std::iter::once(screen)).is_none());
        assert!(restore([44., 32., 1280., 800.], std::iter::once(screen)).is_some());
    }
}
