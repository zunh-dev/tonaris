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
        if smoke {
            w.on_next_frame(move |w, _| {
                timing(true, started, "Next display callback");
                w.on_next_frame(|_, cx| cx.quit());
            });
        }
        cx.new(|cx| {
            frame.track(w, cx);
            welcome::Desktop::new(state, w, cx)
        })
    })?;
    timing(smoke, started, "First GPUI draw");
    cx.on_window_closed(|cx, _| cx.quit()).detach();
    cx.activate(true);
    Ok(())
}

fn timing(enabled: bool, started: std::time::Instant, event: &str) {
    if enabled {
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), "{event} in {:?}", started.elapsed());
    }
}

fn main() -> Result<()> {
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
