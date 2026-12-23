use std::sync::atomic::{AtomicBool, Ordering};

use kr_core::config::RgbColor;

static DARK_MODE: AtomicBool = AtomicBool::new(false);

pub const EGGSHELL: egui::Color32 = egui::Color32::from_rgb(0xFD, 0xFC, 0xFC);
pub const WARM_TAUPE: egui::Color32 = egui::Color32::from_rgb(0xF5, 0xF3, 0xF1);
pub const STONE: egui::Color32 = egui::Color32::from_rgb(0xEB, 0xE8, 0xE4);
pub const STONE_DARK: egui::Color32 = egui::Color32::from_rgb(0xD6, 0xD2, 0xCC);
pub const INK: egui::Color32 = egui::Color32::from_rgb(0x00, 0x00, 0x00);
pub const GRAPHITE: egui::Color32 = egui::Color32::from_rgb(0x44, 0x40, 0x3B);
pub const SMOKE: egui::Color32 = egui::Color32::from_rgb(0x77, 0x71, 0x69);
pub const ASH: egui::Color32 = egui::Color32::from_rgb(0xA5, 0x9F, 0x97);
pub const EMBER_ORANGE: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x47, 0x04);
pub const PILL_RADIUS: f32 = 9999.0;
pub const CARD_RADIUS: f32 = 20.0;

pub const GEMINI_BG: egui::Color32 = egui::Color32::from_rgb(0x13, 0x13, 0x14);
pub const GEMINI_SURFACE: egui::Color32 = egui::Color32::from_rgb(0x1E, 0x1F, 0x20);
pub const GEMINI_HOVER: egui::Color32 = egui::Color32::from_rgb(0x28, 0x2A, 0x2C);
pub const GEMINI_BORDER: egui::Color32 = egui::Color32::from_rgb(0x30, 0x31, 0x34);
pub const GEMINI_TEXT: egui::Color32 = egui::Color32::from_rgb(0xE3, 0xE3, 0xE3);
pub const GEMINI_MUTED: egui::Color32 = egui::Color32::from_rgb(0x9A, 0xA0, 0xA6);
pub const GEMINI_SUBTLE: egui::Color32 = egui::Color32::from_rgb(0xC4, 0xC7, 0xC5);

pub fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

pub fn bg_color() -> egui::Color32 {
    if is_dark() { GEMINI_BG } else { EGGSHELL }
}

pub fn surface_color() -> egui::Color32 {
    if is_dark() {
        GEMINI_SURFACE
    } else {
        WARM_TAUPE
    }
}

pub fn hover_color() -> egui::Color32 {
    if is_dark() { GEMINI_HOVER } else { STONE }
}

pub fn border_color() -> egui::Color32 {
    if is_dark() { GEMINI_BORDER } else { STONE_DARK }
}

pub fn hairline_color() -> egui::Color32 {
    if is_dark() { GEMINI_BORDER } else { STONE }
}

pub fn ink_color() -> egui::Color32 {
    if is_dark() { GEMINI_TEXT } else { INK }
}

pub fn title_color() -> egui::Color32 {
    if is_dark() { GEMINI_SUBTLE } else { GRAPHITE }
}

pub fn muted_color() -> egui::Color32 {
    if is_dark() { GEMINI_MUTED } else { SMOKE }
}

pub fn hairline(ui: &mut egui::Ui) {
    let rect = ui.allocate_space(egui::vec2(ui.available_width(), 1.0)).1;
    ui.painter().rect_filled(rect, 0.0, hairline_color());
}

pub fn filled_pill_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let (fill, fg) = if is_dark() {
        (GEMINI_TEXT, GEMINI_BG)
    } else {
        (INK, EGGSHELL)
    };
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(13.5).color(fg))
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, fill))
            .min_size(egui::vec2(0.0, 32.0))
            .corner_radius(PILL_RADIUS),
    )
}

pub fn outline_pill_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(13.0).color(ink_color()))
            .fill(bg_color())
            .stroke(egui::Stroke::new(1.0, border_color()))
            .min_size(egui::vec2(0.0, 30.0))
            .corner_radius(PILL_RADIUS),
    )
}

pub fn section_card(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(surface_color())
        .corner_radius(CARD_RADIUS)
        .inner_margin(egui::Margin::symmetric(24, 20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(title)
                    .size(14.5)
                    .strong()
                    .color(title_color()),
            );
            ui.add_space(10.0);
            add_contents(ui);
        });
}

pub fn color_row(ui: &mut egui::Ui, color: &mut RgbColor) -> bool {
    let mut rgb = [color.r, color.g, color.b];
    let mut changed = false;
    ui.horizontal(|ui| {
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            color.r = rgb[0];
            color.g = rgb[1];
            color.b = rgb[2];
            changed = true;
        }
        ui.label(
            egui::RichText::new(color.to_hex())
                .color(muted_color())
                .size(12.5)
                .monospace(),
        );
    });
    changed
}

fn load_cjk_fallbacks(ctx: &egui::Context) {
    let candidates: &[(&str, &str)] = if cfg!(windows) {
        &[
            ("cjk_zh", r"C:\Windows\Fonts\msyh.ttc"),
            ("cjk_ja", r"C:\Windows\Fonts\YuGothR.ttc"),
            ("cjk_ko", r"C:\Windows\Fonts\malgun.ttf"),
        ]
    } else {
        &[
            (
                "cjk_zh",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ),
            (
                "cjk_ja",
                "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            ),
            (
                "cjk_ko",
                "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
            ),
        ]
    };

    let mut fonts = egui::FontDefinitions::default();
    let mut added = Vec::new();
    for &(name, path) in candidates {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        fonts.font_data.insert(
            name.to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        added.push(name.to_owned());
    }
    if added.is_empty() {
        return;
    }
    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        fam.extend(added.iter().cloned());
    }
    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        fam.extend(added);
    }
    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    load_cjk_fallbacks(ctx);
    apply_visuals(ctx, dark);
}

pub fn apply_visuals(ctx: &egui::Context, dark: bool) {
    DARK_MODE.store(dark, Ordering::Relaxed);
    let (bg, surface, hover, border, text, muted, sel_bg, sel_fg) = if dark {
        (
            GEMINI_BG,
            GEMINI_SURFACE,
            GEMINI_HOVER,
            GEMINI_BORDER,
            GEMINI_TEXT,
            GEMINI_SUBTLE,
            GEMINI_TEXT,
            GEMINI_BG,
        )
    } else {
        (
            EGGSHELL, WARM_TAUPE, STONE, STONE_DARK, INK, GRAPHITE, INK, EGGSHELL,
        )
    };

    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = bg;
    visuals.window_fill = bg;
    visuals.extreme_bg_color = bg;
    visuals.faint_bg_color = surface;
    visuals.window_stroke = egui::Stroke::new(1.0, border);
    visuals.selection.bg_fill = sel_bg;
    visuals.selection.stroke = egui::Stroke::new(1.0, sel_fg);

    visuals.widgets.noninteractive.bg_fill = surface;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, border);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, muted);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.inactive.bg_fill = bg;
    visuals.widgets.inactive.weak_bg_fill = bg;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, border);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, text);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.hovered.bg_fill = hover;
    visuals.widgets.hovered.weak_bg_fill = hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, muted);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, text);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.active.bg_fill = sel_bg;
    visuals.widgets.active.weak_bg_fill = sel_bg;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, sel_bg);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, sel_fg);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(4);

    ctx.set_visuals(visuals);
}
