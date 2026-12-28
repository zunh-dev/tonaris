mod probe;

use anyhow::{Result, ensure};
use gpui_cn::{Button, Theme, ThemeMode};
use gpui_kit::{
    App, AppContext, Bounds, FontWeight, RenderImage, SharedString, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, img, prelude::*, px, rgb, size,
};
use std::{borrow::Cow, cell::RefCell, process::Command, rc::Rc, sync::Arc};

const INTER: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");
const SLEEVE: &[u8] = include_bytes!("../../../../apps/web/public/art/sleeves/bus.webp");

// DS-12, converted with packages/ui's toHex.
const BG_APP: u32 = 0x0010_1012;
const BG_PANEL: u32 = 0x0017_1719;
const BORDER_SUBTLE: u32 = 0x0030_3032;
const FG_PRIMARY: u32 = 0x00f4_f3f0;
const FG_SECONDARY: u32 = 0x00c5_c5c9;

#[derive(Clone, Copy)]
enum Destination {
    Web,
    Spotify,
}
impl Destination {
    const fn url(self) -> &'static str {
        match self {
            Self::Web => "https://tonaris.app/",
            Self::Spotify => "spotify:search:Sodium%20Choir",
        }
    }

    fn open(self) -> Result<()> {
        let program = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let status = Command::new(program).arg(self.url()).status()?;
        ensure!(status.success(), "The system could not open this link");
        Ok(())
    }
}

struct Proof {
    cover: Arc<RenderImage>,
    status: SharedString,
}

impl Proof {
    fn link(
        id: &'static str,
        label: &'static str,
        dest: Destination,
        cx: &Context<'_, Self>,
    ) -> Button {
        Button::new(id)
            .outline()
            .label(label)
            .on_click(cx.listener(move |view, _, _, cx| {
                view.status = "Opening…".into();
                cx.notify();
                let result = cx.background_spawn(async move { dest.open() });
                cx.spawn(async move |view, cx| {
                    let opened = result.await.is_ok();
                    let _ = view.update(cx, |view, cx| {
                        view.status = if opened {
                            "Opened".into()
                        } else {
                            "No app could open this link".into()
                        };
                        cx.notify();
                    });
                })
                .detach();
            }))
    }
}

impl Render for Proof {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG_APP))
            .font_family("Inter Variable")
            .text_color(rgb(FG_PRIMARY))
            .text_size(px(14.))
            .child(
                div()
                    .h(px(52.))
                    .px(px(24.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Tonaris"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(FG_SECONDARY))
                            .child(self.status.clone()),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .bg(rgb(BG_PANEL))
                    .items_center()
                    .justify_center()
                    .gap(px(32.))
                    .child(img(self.cover.clone()).size(px(224.)).rounded_md())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_color(rgb(FG_SECONDARY))
                                    .child("Album   /   1996"),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(28.))
                                    .child("Night Bus Hymns"),
                            )
                            .child(div().text_size(px(16.)).child("Sodium Choir"))
                            .child(
                                div()
                                    .mt(px(18.))
                                    .flex()
                                    .gap(px(8.))
                                    .child(Self::link(
                                        "web",
                                        "Tonaris on the web",
                                        Destination::Web,
                                        cx,
                                    ))
                                    .child(Self::link(
                                        "spotify",
                                        "Search Spotify",
                                        Destination::Spotify,
                                        cx,
                                    )),
                            ),
                    ),
            )
    }
}

fn init(cx: &mut App) -> Result<()> {
    gpui_kit::init(cx);
    gpui_cn::init(cx);
    Theme::change(ThemeMode::Dark, cx);
    cx.text_system().add_fonts(vec![Cow::Borrowed(INTER)])?;
    Ok(())
}

fn show(view: Proof, smoke: bool, cx: &mut App) -> Result<()> {
    init(cx)?;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(760.), px(414.)),
            cx,
        ))),
        window_min_size: Some(size(px(680.), px(340.))),
        titlebar: Some(TitlebarOptions {
            title: Some("Tonaris".into()),
            ..Default::default()
        }),
        app_id: Some("dev.zunh.tonaris".into()),
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        if smoke {
            window.on_next_frame(|window, _| window.on_next_frame(|_, cx| cx.quit()));
        }
        cx.new(|_| view)
    })?;
    cx.on_window_closed(|cx, _| cx.quit()).detach();
    cx.activate(true);
    Ok(())
}

fn main() -> Result<()> {
    let smoke = std::env::args().any(|arg| arg == "--smoke");
    probe::database()?;
    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(probe::callback())?;
    let (frame, status) = if let Ok(url) = std::env::var("TONARIS_PROBE_COVER") {
        (
            probe::decode(&runtime.block_on(probe::fetch(&url))?)?,
            "API connected",
        )
    } else {
        (probe::decode(SLEEVE)?, "Local preview")
    };
    let view = Proof {
        cover: Arc::new(RenderImage::new(vec![frame])),
        status: status.into(),
    };
    let result = Rc::new(RefCell::new(Ok(())));
    let startup = result.clone();
    gpui_kit::application().run(move |cx| {
        if let Err(error) = show(view, smoke, cx) {
            *startup.borrow_mut() = Err(error);
            cx.quit();
        }
    });
    result.replace(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::{Proof, init};
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AppContext as _, RenderImage, TestAppContext, px, size};
    use std::sync::Arc;

    #[test]
    #[ignore = "opens a browser and the Spotify app"]
    fn launch_external_links() -> anyhow::Result<()> {
        super::Destination::Web.open()?;
        super::Destination::Spotify.open()
    }

    #[gpui_kit::test]
    fn renders_both_destinations(cx: &mut TestAppContext) {
        assert!(cx.update(init).is_ok());
        let view = Proof {
            cover: Arc::new(RenderImage::new(vec![image::Frame::new(
                image::RgbaImage::new(1, 1),
            )])),
            status: "Local preview".into(),
        };
        let window = cx.open_window(size(px(760.), px(414.)), |w, cx| {
            let entity = cx.new(|_| view);
            gpui_kit::base::Root::new(entity, w, cx)
        });
        assert!(
            cx.update_window(window.into(), |_, w, cx| {
                w.render_frame(cx);
                assert_eq!(w.find_all("web").len(), 1);
                assert_eq!(w.find_all("spotify").len(), 1);
            })
            .is_ok()
        );
    }
}
