use super::Workspace;
use crate::{backend::DemoBackend, style};
use gpui_kit::{Div, ObjectFit, RenderImage, Task, div, img, prelude::*, px, rgb};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    io::Cursor,
    sync::Arc,
    time::Instant,
};
use tonaris_sync::core::wire::Album;

#[derive(Clone, Hash, PartialEq, Eq)]
struct Key {
    url: String,
    sig: Option<String>,
    size: u32,
}
struct Decoded {
    image: Arc<RenderImage>,
    color: u32,
}
fn decode(bytes: &[u8], width: u32) -> Option<Decoded> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let original = reader.decode().ok()?;
    let mut rgba = if original.width().max(original.height()) > width {
        original.thumbnail(width, width).into_rgba8()
    } else {
        original.into_rgba8()
    };
    let mut sum = [0_u32; 3];
    let mut total = 0;
    for p in rgba.pixels_mut() {
        for (s, c) in sum.iter_mut().zip(p.0) {
            *s += u32::from(c);
        }
        total += 1;
        p.0.swap(0, 2);
    }
    let [r, g, b] = sum.map(|v| v / total.max(1));
    Some(Decoded {
        image: Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])),
        color: (r << 16) | (g << 8) | b,
    })
}

#[derive(Default)]
pub(super) struct Covers {
    ready: HashMap<Key, (Instant, Option<Decoded>)>,
    wanted: RefCell<HashSet<Key>>,
    loading: HashMap<Key, Task<()>>,
}
impl Covers {
    fn get(&self, album: &Album, size: f32) -> Option<&Decoded> {
        let key = Key {
            url: album.artwork_url.clone()?,
            sig: album.artwork_signature.clone(),
            size: if size <= 50. {
                100
            } else if size < 270. {
                480
            } else {
                960
            },
        };
        self.wanted.borrow_mut().insert(key.clone());
        self.ready.get(&key)?.1.as_ref()
    }
    pub fn image(&self, a: &Album, size: f32) -> Option<(Arc<RenderImage>, u32)> {
        self.get(a, size).map(|d| (d.image.clone(), d.color))
    }
    pub fn sleeve(&self, a: &Album, size: f32) -> Div {
        let mut tile = div()
            .size(px(size))
            .flex_shrink_0()
            .rounded(px(if size < 50. { 3. } else { 6. }))
            .relative()
            .overflow_hidden()
            .bg(rgb(style::BG_RAISED))
            .flex()
            .items_center()
            .justify_center();
        if let Some((source, _)) = self.image(a, size) {
            tile = tile.child(img(source).size_full().object_fit(ObjectFit::Contain));
        } else {
            let initials = a
                .artist_credit
                .split_whitespace()
                .take(2)
                .filter_map(|s| s.chars().next())
                .collect::<String>()
                .to_uppercase();
            tile = tile
                .text_color(rgb(style::FG_TERTIARY))
                .text_size(px((size * 0.22).clamp(10., 48.)))
                .child(initials);
        }
        tile.child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(if size < 50. { 3. } else { 6. }))
                .border_1()
                .border_color(rgb(style::FG_PRIMARY).opacity(0.13))
                .hover(|d| d.border_color(rgb(style::FG_PRIMARY).opacity(0.50))),
        )
    }
}

impl Workspace {
    pub(super) fn schedule_art(&mut self, cx: &mut Context<'_, Self>) {
        let covers = &mut self.covers;
        let visible = covers.wanted.take();
        covers.loading.retain(|key, _| visible.contains(key));
        let now = Instant::now();
        for key in &visible {
            if let Some((time, d)) = covers.ready.get_mut(key) {
                if d.is_some() {
                    *time = now;
                    continue;
                }
                if time.elapsed().as_secs() < 30 {
                    continue;
                }
            }
            if covers.loading.contains_key(key) || covers.loading.len() >= 6 {
                continue;
            }
            let source = self.library.artwork.clone();
            // The headless benchmark pairs a disk snapshot with the bundled sleeves.
            let demo = self.library.demo.is_some() || (cfg!(test) && source.is_none());
            let k = key.clone();
            let next = cx.background_spawn(async move {
                if demo {
                    return decode(DemoBackend::cover(&k.url)?, k.size);
                }
                let crate::startup::Remote {
                    images: cache,
                    runtime,
                    ..
                } = source?;
                let sig = k.sig?;
                let bytes = runtime
                    .spawn(async move { cache.get(&sig, &k.url).await })
                    .await
                    .ok()?
                    .ok()?;
                decode(&bytes, k.size)
            });
            let id = key.clone();
            let task = cx.spawn(async move |view, cx| {
                let result = next.await;
                let _ = view.update(cx, |v, cx| {
                    v.covers.loading.remove(&id);
                    v.covers.ready.insert(id, (Instant::now(), result));
                    cx.notify();
                });
            });
            covers.loading.insert(key.clone(), task);
        }
        let mut used: u32 = covers.ready.keys().map(|k| k.size * k.size * 4).sum();
        while used > 96 * 1024 * 1024 || covers.ready.len() > 240 {
            let Some(old) = covers
                .ready
                .iter()
                .filter(|(k, _)| !visible.contains(k))
                .min_by_key(|(_, entry)| entry.0)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            used -= old.size * old.size * 4;
            if let Some((_, Some(d))) = covers.ready.remove(&old) {
                cx.drop_image(d.image, None);
            }
        }
    }
}
