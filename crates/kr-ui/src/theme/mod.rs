mod paint;
mod palette;
mod widgets;

use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, Vec2};

pub use self::paint::*;
pub use self::palette::*;
pub use self::widgets::*;

static KEYBOARD_NAV: AtomicBool = AtomicBool::new(false);

pub fn sync_keyboard_nav(ctx: &egui::Context) {
    if ctx.input(|i| i.key_pressed(egui::Key::Tab)) {
        KEYBOARD_NAV.store(true, Ordering::Relaxed);
    } else if ctx.input(|i| i.pointer.any_pressed()) {
        KEYBOARD_NAV.store(false, Ordering::Relaxed);
    }
}

pub fn show_focus_ring(resp: &egui::Response) -> bool {
    resp.has_focus() && KEYBOARD_NAV.load(Ordering::Relaxed)
}

pub fn draw_app_icon(ui: &mut egui::Ui, size: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let cache_id = Id::unique("kr_sidebar_icon_tex");
    let tex = if let Some(existing) = ui
        .ctx()
        .data(|d| d.get_temp::<egui::TextureHandle>(cache_id))
    {
        Some(existing)
    } else {
        let bytes = include_bytes!("../../../../assets/icon_64.png");
        image::load_from_memory(bytes).ok().map(|img| {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let ci =
                egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
            let handle = ui
                .ctx()
                .load_texture("kr_app_icon", ci, egui::TextureOptions::LINEAR);
            ui.ctx()
                .data_mut(|d| d.insert_temp(cache_id, handle.clone()));
            handle
        })
    };
    if let Some(t) = tex {
        ui.painter().image(
            t.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    rect
}

pub fn bold_text(text: impl Into<String>, size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new(text)
        .font(egui::FontId::new(
            size,
            egui::FontFamily::Name("bold".into()),
        ))
        .color(color)
}

fn load_cjk_fallbacks(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let regular_candidates: &[&str] = if cfg!(windows) {
        &[
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
        ]
    } else {
        &["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
    };
    let mut loaded_reg = false;
    for path in regular_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "ui_regular".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                fam.insert(0, "ui_regular".to_owned());
            }
            loaded_reg = true;
            break;
        }
    }

    let bold_candidates: &[&str] = if cfg!(windows) {
        &[
            r"C:\Windows\Fonts\seguisb.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
        ]
    } else {
        &["/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"]
    };
    let mut bold_chain = Vec::new();
    for path in bold_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "ui_bold".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            bold_chain.push("ui_bold".to_owned());
            break;
        }
    }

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
    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        fam.extend(added.iter().cloned());
    }
    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        fam.extend(added.iter().cloned());
    }
    if let Some(prop) = fonts.families.get(&egui::FontFamily::Proportional).cloned() {
        bold_chain.extend(prop);
    }
    if loaded_reg || !added.is_empty() || !bold_chain.is_empty() {
        fonts
            .families
            .insert(egui::FontFamily::Name("bold".into()), bold_chain);
        ctx.set_fonts(fonts);
    }
}

pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    load_cjk_fallbacks(ctx);
    apply_visuals(ctx, dark);
}

pub fn apply_visuals(ctx: &egui::Context, dark: bool) {
    DARK_MODE.store(dark, Ordering::Relaxed);
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let bg = bg_base();
    let card = surface_card();
    let elev = surface_elevated();
    let strong = surface_strong();
    let b_sub = border_subtle();
    let b_hov = border_hover();
    let b_foc = border_focus();
    let tx_p = text_primary();
    let tx_s = text_secondary();

    visuals.panel_fill = bg;
    visuals.window_fill = card;
    visuals.extreme_bg_color = field_bg();
    visuals.faint_bg_color = elev;
    visuals.window_stroke = Stroke::new(1.0, b_sub);
    visuals.window_corner_radius = CornerRadius::same(CARD_RADIUS as u8);
    visuals.selection.bg_fill = selection_bg();
    visuals.selection.stroke = Stroke::new(1.0, tx_p);

    visuals.widgets.noninteractive.bg_fill = card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, b_sub);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, tx_s);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(CONTROL_RADIUS as u8);

    visuals.widgets.inactive.bg_fill = field_bg();
    visuals.widgets.inactive.weak_bg_fill = elev;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, b_sub);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, tx_p);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(CONTROL_RADIUS as u8);

    visuals.widgets.hovered.bg_fill = strong;
    visuals.widgets.hovered.weak_bg_fill = strong;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, b_hov);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, tx_p);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(CONTROL_RADIUS as u8);

    visuals.widgets.active.bg_fill = strong;
    visuals.widgets.active.weak_bg_fill = strong;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, b_foc);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, tx_p);
    visuals.widgets.active.corner_radius = CornerRadius::same(CONTROL_RADIUS as u8);

    visuals.widgets.open.bg_fill = elev;
    visuals.widgets.open.weak_bg_fill = elev;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, b_hov);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, tx_p);
    visuals.widgets.open.corner_radius = CornerRadius::same(CONTROL_RADIUS as u8);

    visuals.slider_trailing_fill = true;

    let mut style = (*ctx.global_style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(11.0, 5.0);
    style.spacing.interact_size.y = 26.0;
    style.spacing.slider_rail_height = 3.0;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style.spacing.scroll.bar_outer_margin = 3.0;
    style.spacing.scroll.dormant_background_opacity = 0.0;
    style.spacing.scroll.active_background_opacity = 0.0;
    style.spacing.scroll.dormant_handle_opacity = 0.25;
    style.spacing.scroll.active_handle_opacity = 0.55;
    ctx.set_global_style(style);
}
