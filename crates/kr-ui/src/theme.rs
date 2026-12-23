use egui::{Color32, CornerRadius, Margin, Rect, Sense, Stroke, Vec2};
use kr_core::config::RgbColor;

// Neutral Studio Dark tokens (WCAG AA verified across all text pairings).
pub const BG_BASE: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
pub const SURFACE_SIDEBAR: Color32 = Color32::from_rgb(0x17, 0x17, 0x17);
pub const SURFACE_CARD: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x1B);
pub const SURFACE_ELEVATED: Color32 = Color32::from_rgb(0x23, 0x23, 0x23);
pub const SURFACE_STRONG: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
pub const STAGE_DARK: Color32 = Color32::from_rgb(0x10, 0x10, 0x10);
pub const PREVIEW_BG: Color32 = Color32::from_rgb(0x11, 0x11, 0x11);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 19);
pub const BORDER_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 36);
pub const BORDER_FOCUS: Color32 = Color32::from_rgba_unmultiplied_const(237, 237, 237, 170);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xED, 0xED, 0xED);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xB4, 0xB4, 0xB4);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x94, 0x94, 0x94);

pub const ACCENT: Color32 = Color32::from_rgb(0xED, 0xED, 0xED);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const ACCENT_INK: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);

pub const DANGER_TEXT: Color32 = Color32::from_rgb(0xE9, 0x9A, 0x9C);
pub const DANGER_BORDER: Color32 = Color32::from_rgba_unmultiplied_const(229, 107, 111, 72);
pub const DANGER_HOVER_BG: Color32 = Color32::from_rgba_unmultiplied_const(229, 107, 111, 31);

pub const SUCCESS: Color32 = Color32::from_rgb(0x6F, 0xCF, 0x97);
pub const WARN: Color32 = Color32::from_rgb(0xD9, 0xA4, 0x41);
pub const WARN_BG: Color32 = Color32::from_rgba_unmultiplied_const(217, 164, 65, 36);
pub const WARN_BORDER: Color32 = Color32::from_rgba_unmultiplied_const(217, 164, 65, 72);

pub const SIDEBAR_WIDTH: f32 = 220.0;
pub const CARD_RADIUS: f32 = 10.0;
pub const CONTROL_RADIUS: f32 = 7.0;
pub const INNER_RADIUS: f32 = 5.0;
pub const PILL_RADIUS: f32 = 999.0;

pub const SWITCH_TRACK_OFF: Color32 = Color32::from_rgb(0x2E, 0x2E, 0x2E);
pub const SWITCH_THUMB_OFF: Color32 = Color32::from_rgb(0x9A, 0x9A, 0x9A);
pub const NAV_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 12);

pub fn divider(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    let rect = ui.allocate_space(Vec2::new(ui.available_width(), 1.0)).1;
    ui.painter().rect_filled(rect, 0.0, BORDER_SUBTLE);
    ui.add_space(6.0);
}

pub fn hairline(ui: &mut egui::Ui) {
    let rect = ui.allocate_space(Vec2::new(ui.available_width(), 1.0)).1;
    ui.painter().rect_filled(rect, 0.0, BORDER_SUBTLE);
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
        (ACCENT, ACCENT_INK, Stroke::NONE)
    } else {
        (
            SURFACE_ELEVATED,
            TEXT_MUTED,
            Stroke::new(1.0, BORDER_SUBTLE),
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
            Stroke::new(1.0, ACCENT_HOVER),
            egui::StrokeKind::Inside,
        );
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(1.5),
            CONTROL_RADIUS + 1.0,
            Stroke::new(1.5, BORDER_FOCUS),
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
    let fg = if enabled { TEXT_PRIMARY } else { TEXT_MUTED };
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(label).size(size).color(fg))
            .fill(if enabled { SURFACE_ELEVATED } else { BG_BASE })
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .min_size(Vec2::new(0.0, h))
            .corner_radius(CONTROL_RADIUS),
    );
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(1.5),
            CONTROL_RADIUS + 1.0,
            Stroke::new(1.5, BORDER_FOCUS),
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
        (DANGER_TEXT, Stroke::new(1.0, DANGER_BORDER))
    } else {
        (TEXT_MUTED, Stroke::new(1.0, BORDER_SUBTLE))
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
            .rect_filled(resp.rect, CONTROL_RADIUS, DANGER_HOVER_BG);
        ui.painter().text(
            resp.rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(size),
            DANGER_TEXT,
        );
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(1.5),
            CONTROL_RADIUS + 1.0,
            Stroke::new(1.5, BORDER_FOCUS),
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
        (SURFACE_STRONG, TEXT_PRIMARY, Stroke::new(1.0, BORDER_HOVER))
    } else {
        (BG_BASE, TEXT_MUTED, Stroke::new(1.0, BORDER_SUBTLE))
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
            Stroke::new(1.5, BORDER_FOCUS),
            egui::StrokeKind::Outside,
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn status_badge(ui: &mut egui::Ui, label: &str) {
    egui::Frame::new()
        .fill(WARN_BG)
        .stroke(Stroke::new(1.0, WARN_BORDER))
        .corner_radius(INNER_RADIUS)
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(label).size(11.0).strong().color(WARN));
        });
}

pub fn pill_tag(ui: &mut egui::Ui, label: &str) {
    egui::Frame::new()
        .fill(SURFACE_STRONG)
        .corner_radius(INNER_RADIUS)
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(label)
                    .size(11.5)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
        });
}

/// Accessible pill toggle switch matching the Neutral Studio Dark prototype.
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
        SURFACE_ELEVATED
    } else if *on {
        ACCENT
    } else {
        SWITCH_TRACK_OFF
    };
    let track_stroke = if !enabled {
        Stroke::new(1.0, BORDER_SUBTLE)
    } else if *on {
        Stroke::new(1.0, ACCENT)
    } else if resp.hovered() {
        Stroke::new(1.0, BORDER_HOVER)
    } else {
        Stroke::new(1.0, BORDER_SUBTLE)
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
        TEXT_MUTED
    } else if *on {
        ACCENT_INK
    } else {
        SWITCH_THUMB_OFF
    };
    p.circle_filled(egui::pos2(cx, rect.center().y), thumb_d * 0.5, thumb_col);

    if resp.has_focus() {
        p.rect_stroke(
            rect.expand(2.0),
            desired.y * 0.5 + 2.0,
            Stroke::new(1.5, BORDER_FOCUS),
            egui::StrokeKind::Outside,
        );
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    })
}

/// Label + optional description on the left, toggle switch on the right.
pub fn toggle_row(ui: &mut egui::Ui, on: &mut bool, title: &str, subtitle: Option<&str>) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                egui::RichText::new(title)
                    .size(12.5)
                    .color(if ui.is_enabled() {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    }),
            );
            if let Some(sub) = subtitle {
                ui.label(egui::RichText::new(sub).size(11.5).color(TEXT_MUTED));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed = toggle_switch(ui, on, false).changed();
        });
    });
    changed
}

/// Two-column form row with a consistent 180px label column.
pub fn form_row(ui: &mut egui::Ui, label: &str, add_control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let label_w = 176.0_f32.min((ui.available_width() * 0.34).max(110.0));
        ui.allocate_ui_with_layout(
            Vec2::new(label_w, 28.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(egui::RichText::new(label).size(12.5).color(TEXT_SECONDARY));
            },
        );
        ui.add_space(12.0);
        ui.vertical(|ui| {
            add_control(ui);
        });
    });
}

/// Segmented control bar matching `.segmented` from the prototype.
pub fn segmented_bar<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(BG_BASE)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                for &(value, label) in options {
                    let active = *current == value;
                    let (fill, fg) = if active {
                        (SURFACE_STRONG, TEXT_PRIMARY)
                    } else {
                        (Color32::TRANSPARENT, TEXT_SECONDARY)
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
                            Stroke::new(1.5, BORDER_FOCUS),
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
                .color(TEXT_PRIMARY),
        );
        if let Some(d) = desc {
            ui.add_space(2.0);
            ui.label(egui::RichText::new(d).size(12.0).color(TEXT_MUTED));
        }
        ui.add_space(12.0);
        add_contents(ui);
    });
}

/// Card header with title + inline toggle on the left and a Reset button on the right.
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
                    .color(TEXT_PRIMARY),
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
        .fill(SURFACE_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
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
        .fill(PREVIEW_BG)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::symmetric(20, 18))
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
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            color.r = rgb[0];
            color.g = rgb[1];
            color.b = rgb[2];
            changed = true;
        }
        ui.label(
            egui::RichText::new(color.to_hex())
                .color(TEXT_SECONDARY)
                .size(11.5)
                .monospace(),
        );
    });
    changed
}

pub fn slider_value_badge(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new()
        .fill(BG_BASE)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(INNER_RADIUS)
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .size(11.5)
                    .color(TEXT_SECONDARY)
                    .monospace(),
            );
        });
}

pub fn kbd_badge(ui: &mut egui::Ui, label: &str) {
    egui::Frame::new()
        .fill(SURFACE_ELEVATED)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(4.0)
        .inner_margin(Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(label)
                    .size(10.5)
                    .color(TEXT_SECONDARY)
                    .monospace(),
            );
        });
}

/// Draw a small play-triangle brand mark inside a rounded `#EDEDED` square.
pub fn draw_brand_mark(ui: &mut egui::Ui, size: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, ACCENT);
    let c = rect.center();
    let tri = vec![
        egui::pos2(c.x - size * 0.16, c.y - size * 0.24),
        egui::pos2(c.x + size * 0.24, c.y),
        egui::pos2(c.x - size * 0.16, c.y + size * 0.24),
    ];
    p.add(egui::Shape::convex_polygon(tri, ACCENT_INK, Stroke::NONE));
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

pub fn apply_theme(ctx: &egui::Context) {
    load_cjk_fallbacks(ctx);
    apply_visuals(ctx);
}

pub fn apply_visuals(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_BASE;
    visuals.window_fill = SURFACE_CARD;
    visuals.extreme_bg_color = BG_BASE;
    visuals.faint_bg_color = SURFACE_ELEVATED;
    visuals.window_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.selection.bg_fill = SURFACE_STRONG;
    visuals.selection.stroke = Stroke::new(1.0, TEXT_PRIMARY);

    visuals.widgets.noninteractive.bg_fill = SURFACE_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_SECONDARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(CONTROL_RADIUS as u8);

    visuals.widgets.inactive.bg_fill = BG_BASE;
    visuals.widgets.inactive.weak_bg_fill = SURFACE_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(CONTROL_RADIUS as u8);

    visuals.widgets.hovered.bg_fill = SURFACE_STRONG;
    visuals.widgets.hovered.weak_bg_fill = SURFACE_STRONG;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_HOVER);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(CONTROL_RADIUS as u8);

    visuals.widgets.active.bg_fill = SURFACE_STRONG;
    visuals.widgets.active.weak_bg_fill = SURFACE_STRONG;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, BORDER_FOCUS);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(CONTROL_RADIUS as u8);

    visuals.widgets.open.bg_fill = SURFACE_ELEVATED;
    visuals.widgets.open.weak_bg_fill = SURFACE_ELEVATED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_HOVER);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = CornerRadius::same(CONTROL_RADIUS as u8);

    visuals.slider_trailing_fill = true;

    let mut style = (*ctx.global_style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(11.0, 5.0);
    style.spacing.interact_size.y = 26.0;
    style.spacing.slider_rail_height = 3.0;
    ctx.set_global_style(style);
}
