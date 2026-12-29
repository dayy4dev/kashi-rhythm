use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use egui::{Color32, Vec2};
use kr_render::colors::{lch_to_rgb, rgb_to_lch};

pub(super) static DARK_MODE: AtomicBool = AtomicBool::new(true);

const DEFAULT_ACCENT: u32 = 0xE2_5C_73;
const DEFAULT_ACCENT_BTN: u32 = 0xB3_30_49;
const DEFAULT_ACCENT_2: u32 = 0x4A_1D_28;

static ACCENT_RGB: AtomicU32 = AtomicU32::new(DEFAULT_ACCENT);
static ACCENT_BTN_RGB: AtomicU32 = AtomicU32::new(DEFAULT_ACCENT_BTN);
static ACCENT_2_RGB: AtomicU32 = AtomicU32::new(DEFAULT_ACCENT_2);

pub const SIDEBAR_WIDTH: f32 = 232.0;
pub const CARD_RADIUS: f32 = 12.0;
pub const CONTROL_RADIUS: f32 = 8.0;
pub const INNER_RADIUS: f32 = 6.0;
pub const PREVIEW_INK: Color32 = Color32::from_rgb(0xED, 0xED, 0xED);
pub const PREVIEW_GRID_LINE: Color32 = Color32::from_rgba_premultiplied(18, 18, 18, 18);
pub const PREVIEW_BOX_FILL: Color32 = Color32::from_rgba_premultiplied(54, 54, 54, 96);

fn pack_rgb(rgb: [u8; 3]) -> u32 {
    ((rgb[0] as u32) << 16) | ((rgb[1] as u32) << 8) | (rgb[2] as u32)
}

fn unpack_rgb(v: u32) -> Color32 {
    Color32::from_rgb(
        ((v >> 16) & 0xFF) as u8,
        ((v >> 8) & 0xFF) as u8,
        (v & 0xFF) as u8,
    )
}

fn wcag_luminance(rgb: [u8; 3]) -> f32 {
    let ch = |c: u8| {
        let v = c as f32 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(rgb[0]) + 0.7152 * ch(rgb[1]) + 0.0722 * ch(rgb[2])
}

fn contrast_vs_white(rgb: [u8; 3]) -> f32 {
    let l = wcag_luminance(rgb);
    1.05 / (l + 0.05)
}

pub fn set_album_accent(primary: Option<[u8; 3]>) {
    let Some(raw) = primary else {
        ACCENT_RGB.store(DEFAULT_ACCENT, Ordering::Relaxed);
        ACCENT_BTN_RGB.store(DEFAULT_ACCENT_BTN, Ordering::Relaxed);
        ACCENT_2_RGB.store(DEFAULT_ACCENT_2, Ordering::Relaxed);
        return;
    };
    let [_l, c, h] = rgb_to_lch(raw);
    if c < 0.035 {
        ACCENT_RGB.store(DEFAULT_ACCENT, Ordering::Relaxed);
        ACCENT_BTN_RGB.store(DEFAULT_ACCENT_BTN, Ordering::Relaxed);
        ACCENT_2_RGB.store(DEFAULT_ACCENT_2, Ordering::Relaxed);
        return;
    }
    let acc = lch_to_rgb(0.66, c.clamp(0.10, 0.16), h);
    // Step button lightness down until white text clears WCAG AA (>= 4.6:1).
    let mut btn_l = 0.48;
    let mut btn = lch_to_rgb(btn_l, c.clamp(0.10, 0.14), h);
    while btn_l > 0.28 && contrast_vs_white(btn) < 4.6 {
        btn_l -= 0.03;
        btn = lch_to_rgb(btn_l, c.clamp(0.09, 0.14), h);
    }
    let deep = lch_to_rgb(0.27, c.clamp(0.05, 0.09), h);

    ACCENT_RGB.store(pack_rgb(acc), Ordering::Relaxed);
    ACCENT_BTN_RGB.store(pack_rgb(btn), Ordering::Relaxed);
    ACCENT_2_RGB.store(pack_rgb(deep), Ordering::Relaxed);
}

pub fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

pub fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    let ch = |x: u8, y: u8| (x as f32 * inv + y as f32 * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(
        ch(a.r(), b.r()),
        ch(a.g(), b.g()),
        ch(a.b(), b.b()),
        ch(a.a(), b.a()),
    )
}

pub fn bg_base() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x09, 0x09, 0x0B)
    } else {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    }
}

pub fn surface_sidebar() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x0E, 0x0E, 0x11)
    } else {
        Color32::from_rgb(0xF5, 0xF5, 0xF7)
    }
}

pub fn surface_card() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x1C, 0x1C, 0x1F)
    } else {
        Color32::from_rgb(0xF2, 0xF2, 0xF7)
    }
}

pub fn surface_elevated() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x2A, 0x2A, 0x2E)
    } else {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    }
}

pub fn surface_strong() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x38, 0x38, 0x3D)
    } else {
        Color32::from_rgb(0xE5, 0xE5, 0xEA)
    }
}

pub fn field_bg() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x14, 0x14, 0x18)
    } else {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    }
}

pub fn note_bg() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x16, 0x16, 0x1A)
    } else {
        Color32::from_rgb(0xF6, 0xF6, 0xFA)
    }
}

pub fn stage_dark() -> Color32 {
    Color32::from_rgb(0x10, 0x10, 0x14)
}

pub fn preview_bg() -> Color32 {
    Color32::from_rgb(0x12, 0x12, 0x18)
}

pub fn border_subtle() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 22)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 22)
    }
}

pub fn border_hover() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 42)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 42)
    }
}

pub fn border_focus() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x66, 0xB2, 0xFF)
    } else {
        Color32::from_rgb(0x00, 0x55, 0xCC)
    }
}

pub fn text_primary() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    } else {
        Color32::from_rgb(0x11, 0x11, 0x14)
    }
}

pub fn text_secondary() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xD6, 0xD6, 0xDE)
    } else {
        Color32::from_rgb(0x3A, 0x3A, 0x42)
    }
}

pub fn text_muted() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xA8, 0xA8, 0xB3)
    } else {
        Color32::from_rgb(0x57, 0x57, 0x61)
    }
}

pub fn accent() -> Color32 {
    unpack_rgb(ACCENT_RGB.load(Ordering::Relaxed))
}

pub fn accent_btn() -> Color32 {
    unpack_rgb(ACCENT_BTN_RGB.load(Ordering::Relaxed))
}

pub fn accent_2() -> Color32 {
    unpack_rgb(ACCENT_2_RGB.load(Ordering::Relaxed))
}

pub fn accent_hover() -> Color32 {
    mix_color(accent_btn(), Color32::WHITE, 0.14)
}

pub fn selection_bg() -> Color32 {
    if is_dark() {
        mix_color(Color32::from_rgb(0x2C, 0x2C, 0x34), accent(), 0.42)
    } else {
        mix_color(Color32::from_rgb(0xE8, 0xE8, 0xF0), accent(), 0.28)
    }
}

pub fn accent_ink() -> Color32 {
    Color32::WHITE
}

pub fn danger_text() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xFF, 0x94, 0x8E)
    } else {
        Color32::from_rgb(0xB4, 0x23, 0x18)
    }
}

pub fn danger_text_hover() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xFF, 0xD7, 0xD4)
    } else {
        Color32::from_rgb(0x8F, 0x1A, 0x12)
    }
}

// Solid opaque danger button colors so buttons look identical on canvas and on cards.
pub fn danger_fill_top() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x3C, 0x22, 0x24)
    } else {
        Color32::from_rgb(0xFD, 0xF1, 0xF0)
    }
}

pub fn danger_fill_bottom() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x32, 0x1D, 0x1F)
    } else {
        Color32::from_rgb(0xF8, 0xE5, 0xE3)
    }
}

pub fn danger_border() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x7C, 0x38, 0x37)
    } else {
        Color32::from_rgb(0xDF, 0xA9, 0xA4)
    }
}

pub fn danger_hover_bg() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x4B, 0x27, 0x2A)
    } else {
        Color32::from_rgb(0xFB, 0xE4, 0xE2)
    }
}

pub fn danger_hover_border() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xA6, 0x4A, 0x47)
    } else {
        Color32::from_rgb(0xC8, 0x7B, 0x74)
    }
}

pub fn success() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x6D, 0xC9, 0x7E)
    } else {
        Color32::from_rgb(0x0B, 0x6E, 0x32)
    }
}

pub fn status_ok_dot() -> Color32 {
    Color32::from_rgb(0x38, 0xB7, 0x64)
}

pub fn status_warn_dot() -> Color32 {
    Color32::from_rgb(0xD9, 0x9B, 0x38)
}

pub fn status_err_dot() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xFF, 0x7B, 0x72)
    } else {
        Color32::from_rgb(0xB4, 0x23, 0x18)
    }
}

pub fn warn() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xD9, 0xB0, 0x66)
    } else {
        Color32::from_rgb(0x8A, 0x53, 0x00)
    }
}

pub fn switch_track_off() -> Color32 {
    surface_strong()
}

pub fn switch_thumb_off() -> Color32 {
    Color32::WHITE
}

pub fn nav_hover() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 12)
    }
}

pub fn nav_active_bg() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 20)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 15)
    }
}

pub fn divider(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    let rect = ui.allocate_space(Vec2::new(ui.available_width(), 1.0)).1;
    ui.painter().rect_filled(rect, 0.0, border_subtle());
    ui.add_space(6.0);
}

pub fn hairline(ui: &mut egui::Ui) {
    let rect = ui.allocate_space(Vec2::new(ui.available_width(), 1.0)).1;
    ui.painter().rect_filled(rect, 0.0, border_subtle());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn album_accent_maintains_button_contrast_and_resets_when_neutral() {
        for sample in [
            [250, 230, 80],
            [60, 220, 230],
            [40, 80, 220],
            [226, 92, 115],
        ] {
            set_album_accent(Some(sample));
            let b = accent_btn();
            let ratio = contrast_vs_white([b.r(), b.g(), b.b()]);
            assert!(
                ratio >= 4.5,
                "accent_btn contrast {ratio:.2} below WCAG AA for {sample:?}"
            );
        }
        set_album_accent(Some([128, 128, 128]));
        assert_eq!(accent(), unpack_rgb(DEFAULT_ACCENT));
        set_album_accent(None);
        assert_eq!(accent_btn(), unpack_rgb(DEFAULT_ACCENT_BTN));
    }
}
