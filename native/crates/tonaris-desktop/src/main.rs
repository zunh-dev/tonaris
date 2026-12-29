// GPUI’s IntoElement derive refers to the facade by this name.
extern crate gpui_kit as gpui;
mod active_share;
mod auth;
mod backend;
mod browse;
mod deletion;
mod menu;
mod navigation;
mod oauth;
mod sleeves;
mod startup;
mod style;
mod vault;
mod welcome;
mod workspace;

use anyhow::Result;
mod geometry;
use gpui_kit::{App, AppContext as _, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use startup::{Options, WindowState};
use std::{borrow::Cow, cell::RefCell, rc::Rc};

const INTER: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");

fn init(cx: &mut App) -> Result<()> {
    gpui_kit::init(cx);
    gpui_cn::init(cx);
    style::init(cx);
    menu::init(cx);
    cx.text_system().add_fonts(vec![
        Cow::Borrowed(INTER),
        Cow::Borrowed(include_bytes!("../assets/fonts/JetBrainsMonoVariable.ttf")),
    ])?;
    Ok(())
}
fn show(
    state: WindowState,
    frame: geometry::Frame,
    smoke: bool,
    started: std::time::Instant,
    cx: &mut App,
) -> Result<()> {
    timing(smoke, started, "GPUI ready");
    init(cx)?;
    timing(smoke, started, "Theme loaded");
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(frame.bounds(cx))),
        window_min_size: Some(size(px(520.), px(480.))),
        titlebar: Some(TitlebarOptions {
            title: Some("Tonaris".into()),
            appears_transparent: cfg!(target_os = "macos"),
            traffic_light_position: cfg!(target_os = "macos")
                .then_some(gpui_kit::point(px(18.), px(19.))),
        }),
        app_id: Some("dev.zunh.tonaris".into()),
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, move |w, cx| {
        timing(smoke, started, "Platform window");
        let view = cx.new(|cx| {
            frame.track(w, cx);
            welcome::Desktop::new(state, w, cx)
        });
        if smoke {
            let probe = view.clone();
            w.on_next_frame(move |w, cx| {
                timing(true, started, "Next display callback");
                wait_for_screen(probe, started, w, cx);
            });
        }
        view
    })?;
    timing(smoke, started, "First GPUI draw");
    cx.on_window_closed(|cx, _| cx.quit()).detach();
    cx.activate(true);
    Ok(())
}

// A blank frame or an error screen must never count as a successful package test.
fn wait_for_screen(
    view: gpui_kit::Entity<welcome::Desktop>,
    started: std::time::Instant,
    w: &gpui_kit::Window,
    cx: &App,
) {
    if let Some(label) = view.read(cx).ready(cx) {
        timing(true, started, label);
        w.on_next_frame(|_, cx| cx.quit());
    } else if started.elapsed() > std::time::Duration::from_secs(30) {
        timing(true, started, "Startup timeout");
        cx.quit();
    } else {
        w.on_next_frame(move |w, cx| wait_for_screen(view, started, w, cx));
    }
}

fn timing(enabled: bool, started: std::time::Instant, event: &str) {
    if enabled {
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), "{event} in {:?}", started.elapsed());
    }
}

fn main() -> Result<()> {
    if std::env::args_os().nth(1).is_some_and(|s| s == "--version") {
        use std::io::Write as _;
        writeln!(
            std::io::stdout(),
            "tonaris-desktop {}",
            env!("CARGO_PKG_VERSION")
        )?;
        return Ok(());
    }
    let started = std::time::Instant::now();
    let options = Options::parse()?;
    let smoke = options.smoke;
    let frame = geometry::Frame::new(&options);
    let runtime = tokio::runtime::Runtime::new()?;
    let (state, worker) = WindowState::start(&runtime, options)?;
    timing(smoke, started, "Backend ready");
    let result = Rc::new(RefCell::new(Ok(())));
    let startup = result.clone();
    gpui_kit::application().run(move |cx| {
        if let Err(error) = show(state, frame, smoke, started, cx) {
            *startup.borrow_mut() = Err(error);
            cx.quit();
        }
    });
    // Give an in-progress sign-out time to clear the local grant and revoke it.
    runtime.block_on(async {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(8), worker).await;
    });
    runtime.shutdown_timeout(std::time::Duration::from_secs(2));
    result.replace(Ok(()))
}
