use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, CornerRadius, Id, Margin, Pos2, Rect, Sense, Stroke, Vec2};
use kr_core::config::RgbColor;

static DARK_MODE: AtomicBool = AtomicBool::new(true);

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

pub fn accent_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    accent_button_sized(ui, label, 30.0, 12.0)
}

pub fn accent_button_sm(ui: &mut egui::Ui, label: &str) -> egui::Response {
    accent_button_sized(ui, label, 27.0, 11.5)
}

fn accent_button_sized(ui: &mut egui::Ui, label: &str, h: f32, size: f32) -> egui::Response {
    let enabled = ui.is_enabled();
    let (fill, fg, stroke) = if enabled {
        (accent(), accent_ink(), Stroke::NONE)
    } else {
        (
            surface_elevated(),
            text_muted(),
            Stroke::new(1.0, border_subtle()),
        )
    };
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(label).size(size).strong().color(fg))
            .fill(fill)
            .stroke(stroke)
            .min_size(Vec2::new(0.0, h))
            .corner_radius(CONTROL_RADIUS),
    );
    if enabled && resp.hovered() {
        ui.painter().rect_stroke(
            resp.rect,
            CONTROL_RADIUS,
            Stroke::new(1.0, accent_hover()),
            egui::StrokeKind::Inside,
        );
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(1.5),
            CONTROL_RADIUS + 1.0,
            Stroke::new(1.5, border_focus()),
            egui::StrokeKind::Outside,
        );
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    })
}

pub fn ghost_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ghost_button_sized(ui, label, 30.0, 12.0)
}

pub fn ghost_button_sm(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ghost_button_sized(ui, label, 27.0, 11.5)
}

fn ghost_button_sized(ui: &mut egui::Ui, label: &str, h: f32, size: f32) -> egui::Response {
    let enabled = ui.is_enabled();
    let fg = if enabled {
        text_primary()
    } else {
        text_muted()
    };
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(label).size(size).color(fg))
            .fill(if enabled {
                surface_elevated()
            } else {
                bg_base()
            })
            .stroke(Stroke::new(1.0, border_subtle()))
            .min_size(Vec2::new(0.0, h))
            .corner_radius(CONTROL_RADIUS),
    );
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(1.5),
            CONTROL_RADIUS + 1.0,
            Stroke::new(1.5, border_focus()),
            egui::StrokeKind::Outside,
        );
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    })
}

pub fn danger_ghost_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    danger_ghost_button_sized(ui, label, 30.0, 12.0)
}

pub fn danger_ghost_button_sm(ui: &mut egui::Ui, label: &str) -> egui::Response {
    danger_ghost_button_sized(ui, label, 27.0, 11.5)
}

fn danger_ghost_button_sized(ui: &mut egui::Ui, label: &str, h: f32, size: f32) -> egui::Response {
    let enabled = ui.is_enabled();
    let (fg, stroke) = if enabled {
        (danger_text(), Stroke::new(1.0, danger_border()))
    } else {
        (text_muted(), Stroke::new(1.0, border_subtle()))
    };
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(label).size(size).color(fg))
            .fill(Color32::TRANSPARENT)
            .stroke(stroke)
            .min_size(Vec2::new(0.0, h))
            .corner_radius(CONTROL_RADIUS),
    );
    if enabled && resp.hovered() {
        ui.painter()
            .rect_filled(resp.rect, CONTROL_RADIUS, danger_hover_bg());
        ui.painter().text(
            resp.rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(size),
            danger_text(),
        );
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(1.5),
            CONTROL_RADIUS + 1.0,
            Stroke::new(1.5, border_focus()),
            egui::StrokeKind::Outside,
        );
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    })
}

pub fn chip_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let (fill, fg, stroke) = if active {
        (
            surface_strong(),
            text_primary(),
            Stroke::new(1.0, border_hover()),
        )
    } else {
        (bg_base(), text_muted(), Stroke::new(1.0, border_subtle()))
    };
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(label).size(11.5).color(fg))
            .fill(fill)
            .stroke(stroke)
            .min_size(Vec2::new(0.0, 27.0))
            .corner_radius(CONTROL_RADIUS),
    );
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(1.5),
            CONTROL_RADIUS + 1.0,
            Stroke::new(1.5, border_focus()),
            egui::StrokeKind::Outside,
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn status_badge(ui: &mut egui::Ui, label: &str) {
    egui::Frame::new()
        .fill(warn_bg())
        .stroke(Stroke::new(1.0, warn_border()))
        .corner_radius(INNER_RADIUS)
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(label).size(11.0).strong().color(warn()));
        });
}

pub fn pill_tag(ui: &mut egui::Ui, label: &str) {
    egui::Frame::new()
        .fill(surface_strong())
        .corner_radius(INNER_RADIUS)
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(label)
                    .size(11.5)
                    .strong()
                    .color(text_primary()),
            );
        });
}

pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool, small: bool) -> egui::Response {
    let desired = if small {
        Vec2::new(30.0, 17.0)
    } else {
        Vec2::new(34.0, 19.0)
    };
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    let enabled = ui.is_enabled();
    let clicked_key = resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter));
    if enabled && (resp.clicked() || clicked_key) {
        *on = !*on;
        resp.mark_changed();
    }
    let anim = ui.ctx().animate_bool_with_time(resp.id, *on, 0.12);
    let track_fill = if !enabled {
        surface_elevated()
    } else if *on {
        accent()
    } else {
        switch_track_off()
    };
    let track_stroke = if !enabled {
        Stroke::new(1.0, border_subtle())
    } else if *on {
        Stroke::new(1.0, accent())
    } else if resp.hovered() {
        Stroke::new(1.0, border_hover())
    } else {
        Stroke::new(1.0, border_subtle())
    };
    let p = ui.painter();
    p.rect_filled(rect, desired.y * 0.5, track_fill);
    p.rect_stroke(
        rect,
        desired.y * 0.5,
        track_stroke,
        egui::StrokeKind::Inside,
    );

    let thumb_d = if small { 11.0 } else { 13.0 };
    let pad = (desired.y - thumb_d) * 0.5;
    let cx = egui::lerp(
        (rect.left() + pad + thumb_d * 0.5)..=(rect.right() - pad - thumb_d * 0.5),
        anim,
    );
    let thumb_col = if !enabled {
        text_muted()
    } else if *on {
        accent_ink()
    } else {
        switch_thumb_off()
    };
    p.circle_filled(egui::pos2(cx, rect.center().y), thumb_d * 0.5, thumb_col);

    if resp.has_focus() {
        p.rect_stroke(
            rect.expand(2.0),
            desired.y * 0.5 + 2.0,
            Stroke::new(1.5, border_focus()),
            egui::StrokeKind::Outside,
        );
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    })
}

pub fn toggle_row(ui: &mut egui::Ui, on: &mut bool, title: &str, subtitle: Option<&str>) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                egui::RichText::new(title)
                    .size(12.5)
                    .color(if ui.is_enabled() {
                        text_primary()
                    } else {
                        text_muted()
                    }),
            );
            if let Some(sub) = subtitle {
                ui.label(egui::RichText::new(sub).size(11.5).color(text_muted()));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed = toggle_switch(ui, on, false).changed();
        });
    });
    changed
}

pub fn form_row(ui: &mut egui::Ui, label: &str, add_control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let label_w = 176.0_f32.min((ui.available_width() * 0.34).max(110.0));
        ui.allocate_ui_with_layout(
            Vec2::new(label_w, 28.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(label)
                        .size(12.5)
                        .color(text_secondary()),
                );
            },
        );
        ui.add_space(12.0);
        ui.vertical(|ui| {
            add_control(ui);
        });
    });
}

pub fn segmented_bar<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(bg_base())
        .stroke(Stroke::new(1.0, border_subtle()))
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                for &(value, label) in options {
                    let active = *current == value;
                    let (fill, fg) = if active {
                        (surface_strong(), text_primary())
                    } else {
                        (Color32::TRANSPARENT, text_secondary())
                    };
                    let resp = ui
                        .add(
                            egui::Button::new(egui::RichText::new(label).size(12.0).color(fg))
                                .fill(fill)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(0.0, 25.0))
                                .corner_radius(INNER_RADIUS),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.has_focus() {
                        ui.painter().rect_stroke(
                            resp.rect,
                            INNER_RADIUS,
                            Stroke::new(1.5, border_focus()),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if resp.clicked() && !active {
                        *current = value;
                        changed = true;
                    }
                }
            });
        });
    changed
}

pub fn section_card(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    section_card_with_desc(ui, title, None, add_contents);
}

pub fn section_card_with_desc(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    card_frame(ui, |ui| {
        ui.label(
            egui::RichText::new(title)
                .size(13.5)
                .strong()
                .color(text_primary()),
        );
        if let Some(d) = desc {
            ui.add_space(2.0);
            ui.label(egui::RichText::new(d).size(12.0).color(text_muted()));
        }
        ui.add_space(12.0);
        add_contents(ui);
    });
}

pub fn section_card_toggle(
    ui: &mut egui::Ui,
    title: &str,
    enabled: &mut bool,
    reset_label: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> (bool, bool) {
    let mut toggled = false;
    let mut reset = false;
    card_frame(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(13.5)
                    .strong()
                    .color(text_primary()),
            );
            ui.add_space(6.0);
            toggled = toggle_switch(ui, enabled, false).changed();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ghost_button_sm(ui, reset_label).clicked() {
                    reset = true;
                }
            });
        });
        ui.add_space(12.0);
        ui.add_enabled_ui(*enabled, |ui| {
            add_contents(ui);
        });
    });
    (toggled, reset)
}

pub fn card_frame(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(surface_card())
        .stroke(Stroke::new(1.0, border_subtle()))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::symmetric(20, 18))
        .show(ui, |ui| {
            ui.set_width((ui.available_width()).max(120.0));
            add_contents(ui);
        });
}

pub fn preview_stage_frame(
    ui: &mut egui::Ui,
    min_h: f32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(preview_bg())
        .stroke(Stroke::new(1.0, border_subtle()))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(min_h);
            ui.vertical_centered(add_contents);
        });
}

pub fn color_row(ui: &mut egui::Ui, color: &mut RgbColor) -> bool {
    let mut rgb = [color.r, color.g, color.b];
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            color.r = rgb[0];
            color.g = rgb[1];
            color.b = rgb[2];
            changed = true;
        }
        ui.label(
            egui::RichText::new(color.to_hex())
                .color(text_secondary())
                .size(11.5)
                .monospace(),
        );
    });
    changed
}

pub fn slider_value_badge(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new()
        .fill(bg_base())
        .stroke(Stroke::new(1.0, border_subtle()))
        .corner_radius(INNER_RADIUS)
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .size(11.5)
                    .color(text_secondary())
                    .monospace(),
            );
        });
}

pub fn kbd_badge(ui: &mut egui::Ui, label: &str) {
    egui::Frame::new()
        .fill(surface_elevated())
        .stroke(Stroke::new(1.0, border_subtle()))
        .corner_radius(4.0)
        .inner_margin(Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(label)
                    .size(10.5)
                    .color(text_secondary())
                    .monospace(),
            );
        });
}

/// Renders the real embedded Kashi Rhythm icon (`assets/icon_64.png`).
pub fn draw_app_icon(ui: &mut egui::Ui, size: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let cache_id = Id::unique("kr_sidebar_icon_tex");
    let tex = if let Some(existing) = ui
        .ctx()
        .data(|d| d.get_temp::<egui::TextureHandle>(cache_id))
    {
        Some(existing)
    } else {
        let bytes = include_bytes!("../../../assets/icon_64.png");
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
    visuals.extreme_bg_color = bg;
    visuals.faint_bg_color = elev;
    visuals.window_stroke = Stroke::new(1.0, b_sub);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.selection.bg_fill = strong;
    visuals.selection.stroke = Stroke::new(1.0, tx_p);

    visuals.widgets.noninteractive.bg_fill = card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, b_sub);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, tx_s);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(CONTROL_RADIUS as u8);

    visuals.widgets.inactive.bg_fill = bg;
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
