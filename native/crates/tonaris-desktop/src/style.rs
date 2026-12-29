// DS-131, converted from the DS-12 roles in packages/ui.
pub const BG_APP: u32 = 0x0010_1012;
pub const BG_PANEL: u32 = 0x0017_1719;
pub const BORDER_SUBTLE: u32 = 0x0030_3032;
pub const FG_PRIMARY: u32 = 0x00f4_f3f0;
pub const FG_SECONDARY: u32 = 0x00c5_c5c9;
pub const FG_TERTIARY: u32 = 0x00a1_a1a6;
pub const ACCENT_FILL: u32 = 0x00e8_e6e2;
pub const ON_ACCENT: u32 = 0x0010_1012;

use gpui_cn::{Input, InputState, Textarea, TextareaState, Theme, ThemeConfig, ThemeMode};
use gpui_kit::{App, Entity, FontWeight, Svg, prelude::*, px, rgb, svg};
use std::collections::HashMap;
use std::sync::LazyLock;
use tonaris_sync::core::wire::ContainerColor;

pub const BG_FIELD: u32 = 0x0023_2326;
pub const BG_RAISED: u32 = 0x001f_1f22;
pub const BG_HOVER: u32 = 0x0027_272a;
pub const BG_SELECTED: u32 = 0x002c_2c30;
pub const FG_DISABLED: u32 = 0x005a_5a5e;
pub const BORDER_STRONG: u32 = 0x0075_7579;
pub const FOCUS: u32 = 0x00cf_d4e1;
pub const SUCCESS: u32 = 0x0043_c07a;
pub const WARNING: u32 = 0x00ed_b345;
pub const DANGER: u32 = 0x00f0_5653;
/// `--red-700` from `tokens.css`: destructive text on raised and selected surfaces (DS-131).
pub const DANGER_TEXT: u32 = FOLDERS[0];
pub const INHERITED_OPACITY: f32 = 0.65;
pub const INFO: u32 = 0x005e_ade2;
pub const UI: &str = "Inter Variable";
pub const MONO: &str = "JetBrains Mono";
const FOLDERS: [u32; 8] = [
    0x00f2_716a,
    0x00f5_9145,
    0x00ea_b946,
    0x0065_c67d,
    0x0043_c3c3,
    0x005d_a6ef,
    0x00a9_8cf4,
    0x00ec_7db5,
];

pub fn avatar_color(name: &str, hue: Option<u64>) -> gpui_kit::Hsla {
    let hue = hue.unwrap_or_else(|| {
        name.chars()
            .fold(0_u64, |h, c| (h * 137 + u64::from(u32::from(c))) % 360)
    });
    gpui_kit::hsla(
        f32::from(u16::try_from(hue % 360).unwrap_or_default()) / 360.,
        0.36,
        0.28,
        1.,
    )
}
// GPUI needs a unique ID for each text node in the accessibility tree.
// A call site alone collides when a list draws multiple labels in a loop.
// Allocate in display order so the same frame produces the same IDs.
thread_local! {
    static LABEL_INDEX: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
pub fn begin_labels() {
    LABEL_INDEX.set(0);
}
pub fn label(text: impl Into<String>) -> gpui_kit::Text {
    let i = LABEL_INDEX.get();
    LABEL_INDEX.set(i + 1);
    gpui_kit::Text::new(("tonaris-label", i).into(), text.into().into())
}

// DS-131. The GPUI controls keep their native caret, selection and focus treatment.
fn field<T: Styled>(control: T) -> T {
    control
        .flex_shrink_0()
        .bg(rgb(BG_FIELD))
        .font_weight(FontWeight::NORMAL)
        .text_size(px(14.))
        .line_height(px(20.))
}

pub fn input(state: &Entity<InputState>) -> Input {
    field(Input::new(state)).h(px(32.))
}

pub fn textarea(state: &Entity<TextareaState>) -> Textarea {
    field(Textarea::new(state))
}

pub fn init(cx: &mut App) {
    let mut dark = ThemeConfig::dark();
    dark.surface = rgb(BG_APP).into();
    dark.ink = rgb(FG_PRIMARY).into();
    dark.accent = rgb(FOCUS).into();
    dark.fonts.ui = Some(UI.into());
    dark.fonts.code = Some(MONO.into());
    dark.semantic.success = rgb(SUCCESS).into();
    dark.semantic.warning = rgb(WARNING).into();
    dark.semantic.destructive = rgb(DANGER).into();
    Theme::update(cx, |t| {
        t.dark = dark;
        t.motion.fast = crate::workspace::motion::STATE;
        t.mode = ThemeMode::Dark;
        t.ui_font_size = px(13.);
        t.code_font_size = px(12.);
    });
}

pub const fn folder(color: Option<&ContainerColor>) -> u32 {
    use ContainerColor::{Amber, Blue, Green, Orange, Pink, Red, Teal, Unknown, Violet};
    match color {
        Some(Red) => FOLDERS[0],
        Some(Orange) => FOLDERS[1],
        Some(Amber) => FOLDERS[2],
        Some(Green) => FOLDERS[3],
        Some(Teal) => FOLDERS[4],
        Some(Blue) => FOLDERS[5],
        Some(Violet) => FOLDERS[6],
        Some(Pink) => FOLDERS[7],
        None | Some(Unknown(_)) => FG_SECONDARY,
    }
}

static ICONS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    include_str!("../assets/icons.txt")
        .lines()
        .filter_map(|line| line.split_once(' '))
        .collect()
});
pub fn icon(key: &str, color: u32) -> Svg {
    let data = ICONS
        .get(key)
        .or_else(|| ICONS.get("list"))
        .copied()
        .unwrap_or_default();
    svg()
        .data(data.as_bytes())
        .size(px(16.))
        .flex_shrink_0()
        .text_color(rgb(color))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(c: u32) -> f64 {
        let channel = |shift: u32| {
            let v = f64::from((c >> shift) & 255) / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        f64::mul_add(
            channel(0),
            0.0722,
            f64::mul_add(channel(8), 0.7152, channel(16) * 0.2126),
        )
    }
    fn check(a: u32, b: u32, min: f64) {
        let (x, y) = (luminance(a), luminance(b));
        let ratio = (x.max(y) + 0.05) / (x.min(y) + 0.05);
        assert!(ratio >= min, "{a:x} on {b:x} has contrast {ratio} < {min}");
    }
    fn blend(fg: u32, bg: u32, alpha: f64) -> u32 {
        let mix = |shift: u32| {
            let f = f64::from((fg >> shift) & 255);
            let b = f64::from((bg >> shift) & 255);
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let v = f.mul_add(alpha, b * (1. - alpha)).round() as u32;
            v << shift
        };
        mix(16) | mix(8) | mix(0)
    }
    #[test]
    fn desktop_drawings() {
        let drawings = tonaris_sync::core::tables::DRAWINGS;
        assert_eq!(drawings.len(), 120);
        for drawing in drawings {
            assert!(
                ICONS
                    .get(drawing.icon)
                    .is_some_and(|s| s.starts_with("<svg ") && s.contains("<path "))
            );
        }
    }

    #[test]
    fn control_icons_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![root];
        let mut checked = 0_usize;
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                    continue;
                }
                let Ok(source) = std::fs::read_to_string(&path) else {
                    continue;
                };
                for marker in ["icon(\"", "tool(\""] {
                    let mut rest = source.as_str();
                    while let Some(at) = rest.find(marker) {
                        rest = &rest[at + marker.len()..];
                        let Some(end) = rest.find('"') else {
                            break;
                        };
                        let key = &rest[..end];
                        if marker == "icon(\"" {
                            assert!(
                                ICONS.contains_key(key),
                                "Missing icon {key:?} in {}",
                                path.display()
                            );
                            checked += 1;
                        }
                    }
                }
            }
        }
        assert!(ICONS.contains_key("Disc3"));
        assert!(checked > 20);
    }

    #[test]
    fn desktop_contrast() {
        for surface in [BG_APP, BG_PANEL, BG_FIELD, BG_RAISED, BG_HOVER, BG_SELECTED] {
            for ink in [FG_PRIMARY, FG_SECONDARY, FG_TERTIARY, DANGER_TEXT] {
                check(ink, surface, if surface == BG_SELECTED { 4.5 } else { 5. });
            }
            for symbol in
                FOLDERS
                    .into_iter()
                    .chain([FOCUS, BORDER_STRONG, SUCCESS, WARNING, DANGER, INFO])
            {
                check(symbol, surface, 3.);
            }
            check(
                blend(FG_TERTIARY, surface, f64::from(INHERITED_OPACITY)),
                surface,
                3.,
            );
        }
        check(ON_ACCENT, ACCENT_FILL, 4.5);
    }
}
