use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, Vec2};

pub(super) static DARK_MODE: AtomicBool = AtomicBool::new(true);

pub const SIDEBAR_WIDTH: f32 = 220.0;
pub const CARD_RADIUS: f32 = 10.0;
pub const CONTROL_RADIUS: f32 = 7.0;
pub const INNER_RADIUS: f32 = 5.0;
pub const PREVIEW_INK: Color32 = Color32::from_rgb(0xED, 0xED, 0xED);
pub const PREVIEW_GRID_LINE: Color32 = Color32::from_rgba_premultiplied(18, 18, 18, 18);
pub const PREVIEW_BOX_FILL: Color32 = Color32::from_rgba_premultiplied(54, 54, 54, 96);

pub fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

pub fn bg_base() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x14, 0x14, 0x14)
    } else {
        Color32::from_rgb(0xF7, 0xF6, 0xF4)
    }
}

pub fn surface_sidebar() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x17, 0x17, 0x17)
    } else {
        Color32::from_rgb(0xEF, 0xEC, 0xE8)
    }
}

pub fn surface_card() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x1B, 0x1B, 0x1B)
    } else {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    }
}

pub fn surface_elevated() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x23, 0x23, 0x23)
    } else {
        Color32::from_rgb(0xF1, 0xEF, 0xEA)
    }
}

pub fn surface_strong() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x2B, 0x2B, 0x2B)
    } else {
        Color32::from_rgb(0xE5, 0xE1, 0xDA)
    }
}

pub fn stage_dark() -> Color32 {
    Color32::from_rgb(0x10, 0x10, 0x10)
}

pub fn preview_bg() -> Color32 {
    Color32::from_rgb(0x1A, 0x1A, 0x1E)
}

pub fn border_subtle() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 16)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 14)
    }
}

pub fn border_hover() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 32)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 28)
    }
}

pub fn border_focus() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(237, 237, 237, 170)
    } else {
        Color32::from_rgba_unmultiplied(24, 24, 24, 150)
    }
}

pub fn text_primary() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xED, 0xED, 0xED)
    } else {
        Color32::from_rgb(0x18, 0x18, 0x18)
    }
}

pub fn text_secondary() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xB4, 0xB4, 0xB4)
    } else {
        Color32::from_rgb(0x4A, 0x4A, 0x4A)
    }
}

pub fn text_muted() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x94, 0x94, 0x94)
    } else {
        Color32::from_rgb(0x63, 0x63, 0x63)
    }
}

pub fn accent() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xED, 0xED, 0xED)
    } else {
        Color32::from_rgb(0x18, 0x18, 0x18)
    }
}

pub fn accent_hover() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    } else {
        Color32::from_rgb(0x00, 0x00, 0x00)
    }
}

pub fn selection_bg() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x3E, 0x52, 0x6E)
    } else {
        Color32::from_rgb(0xC7, 0xD6, 0xEA)
    }
}

pub fn accent_ink() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x14, 0x14, 0x14)
    } else {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    }
}

pub fn danger_text() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xE9, 0x9A, 0x9C)
    } else {
        Color32::from_rgb(0xB4, 0x23, 0x18)
    }
}

pub fn danger_border() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(229, 107, 111, 72)
    } else {
        Color32::from_rgba_unmultiplied(180, 35, 24, 90)
    }
}

pub fn danger_hover_bg() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(229, 107, 111, 31)
    } else {
        Color32::from_rgba_unmultiplied(180, 35, 24, 24)
    }
}

pub fn success() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x6F, 0xCF, 0x97)
    } else {
        Color32::from_rgb(0x06, 0x76, 0x47)
    }
}

pub fn warn() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0xD9, 0xA4, 0x41)
    } else {
        Color32::from_rgb(0x9A, 0x67, 0x00)
    }
}

pub fn warn_bg() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(217, 164, 65, 36)
    } else {
        Color32::from_rgba_unmultiplied(154, 103, 0, 24)
    }
}

pub fn warn_border() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(217, 164, 65, 72)
    } else {
        Color32::from_rgba_unmultiplied(154, 103, 0, 80)
    }
}

pub fn switch_track_off() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x2E, 0x2E, 0x2E)
    } else {
        Color32::from_rgb(0xD6, 0xD2, 0xCC)
    }
}

pub fn switch_thumb_off() -> Color32 {
    if is_dark() {
        Color32::from_rgb(0x9A, 0x9A, 0x9A)
    } else {
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    }
}

pub fn nav_hover() -> Color32 {
    if is_dark() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 12)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 12)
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
