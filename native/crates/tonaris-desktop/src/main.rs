mod auth;
mod backend;
mod oauth;
mod sleeves;
mod startup;
mod style;
mod vault;
mod welcome;

use anyhow::Result;
use gpui_cn::{Theme, ThemeMode};
use gpui_kit::{
    App, AppContext as _, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use startup::{Options, WindowState};
use std::{borrow::Cow, cell::RefCell, rc::Rc};

const INTER: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");

fn init(cx: &mut App) -> Result<()> {
    gpui_kit::init(cx);
    gpui_cn::init(cx);
    Theme::change(ThemeMode::Dark, cx);
    cx.text_system().add_fonts(vec![Cow::Borrowed(INTER)])?;
    Ok(())
}
fn show(state: WindowState, smoke: bool, cx: &mut App) -> Result<()> {
    init(cx)?;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1280.), px(800.)),
            cx,
        ))),
        window_min_size: Some(size(px(520.), px(480.))),
        titlebar: Some(TitlebarOptions {
            title: Some("Tonaris".into()),
            ..Default::default()
        }),
        app_id: Some("dev.zunh.tonaris".into()),
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, move |w, cx| {
        if smoke {
            w.on_next_frame(|w, _| w.on_next_frame(|_, cx| cx.quit()));
        }
        cx.new(|cx| welcome::Desktop::new(state, cx))
    })?;
    cx.on_window_closed(|cx, _| cx.quit()).detach();
    cx.activate(true);
    Ok(())
}

fn main() -> Result<()> {
    let options = Options::parse()?;
    let smoke = options.smoke;
    let runtime = tokio::runtime::Runtime::new()?;
    let state = WindowState::start(&runtime, options)?;
    let result = Rc::new(RefCell::new(Ok(())));
    let startup = result.clone();
    gpui_kit::application().run(move |cx| {
        if let Err(error) = show(state, smoke, cx) {
            *startup.borrow_mut() = Err(error);
            cx.quit();
        }
    });
    runtime.shutdown_timeout(std::time::Duration::from_secs(2));
    result.replace(Ok(()))
}
