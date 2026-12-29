use std::ops::RangeInclusive;

use egui::{Color32, Margin, Pos2, Rect, Sense, Stroke, Vec2};

use super::super::*;
use super::button_cursor;

fn themed_slider_f64(
    ui: &mut egui::Ui,
    value: &mut f64,
    min: f64,
    max: f64,
    step: Option<f64>,
) -> egui::Response {
    let w = ui.spacing().slider_width.max(60.0);
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click_and_drag());
    let enabled = ui.is_enabled();
    let thumb_r = 7.5_f32;
    let track_h = 5.0_f32;
    let track_left = rect.left() + thumb_r;
    let track_right = (rect.right() - thumb_r).max(track_left + 1.0);
    let track_w = track_right - track_left;
    let cy = rect.center().y;
    let span = (max - min).max(f64::EPSILON);

    let snap = |v: f64| -> f64 {
        let mut out = v.clamp(min, max);
        if let Some(s) = step
            && s > 0.0
        {
            out = (out / s).round() * s;
            out = out.clamp(min, max);
        }
        out
    };

    if enabled
        && (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let frac = ((pos.x - track_left) / track_w).clamp(0.0, 1.0) as f64;
        let next = snap(min + frac * span);
        if (next - *value).abs() > 1e-9 {
            *value = next;
            resp.mark_changed();
        }
    }

    if enabled && resp.has_focus() {
        let delta_step = step.unwrap_or(span / 100.0);
        let mul = if ui.input(|i| i.modifiers.shift) {
            10.0
        } else {
            1.0
        };
        let dir = ui.input(|i| {
            if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp) {
                1.0
            } else if i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown) {
                -1.0
            } else {
                0.0
            }
        });
        if dir != 0.0 {
            let next = snap(*value + dir * delta_step * mul);
            if (next - *value).abs() > 1e-9 {
                *value = next;
                resp.mark_changed();
            }
        }
    }

    let frac = ((*value - min) / span).clamp(0.0, 1.0) as f32;
    let thumb_x = track_left + track_w * frac;
    let track_rect = Rect::from_min_max(
        Pos2::new(track_left, cy - track_h * 0.5),
        Pos2::new(track_right, cy + track_h * 0.5),
    );
    let p = ui.painter();
    p.rect_filled(track_rect, track_h * 0.5, border_hover());

    let acc = accent();
    let tail = mix_color(accent_2(), acc, 0.38);
    let fill_pair = if min < 0.0 && max > 0.0 {
        let zero_t = ((-min) / span).clamp(0.0, 1.0) as f32;
        let zero_x = track_left + track_w * zero_t;
        if thumb_x >= zero_x {
            Some((zero_x, thumb_x, tail, acc))
        } else {
            Some((thumb_x, zero_x, acc, tail))
        }
    } else {
        Some((track_left, thumb_x, tail, acc))
    };

    if let Some((fx0, fx1, lcol, rcol)) = fill_pair
        && fx1 - fx0 > 1.0
    {
        let fill_rect = Rect::from_min_max(
            Pos2::new(fx0, cy - track_h * 0.5),
            Pos2::new(fx1, cy + track_h * 0.5),
        );
        if enabled {
            paint_hgrad_bar(p, fill_rect, lcol, rcol);
        } else {
            p.rect_filled(fill_rect, track_h * 0.5, surface_strong());
        }
    }

    let center = Pos2::new(thumb_x, cy);
    let draw_r = if enabled && (resp.hovered() || resp.dragged()) {
        p.circle_filled(
            center,
            thumb_r + 3.5,
            Color32::from_rgba_unmultiplied(acc.r(), acc.g(), acc.b(), 62),
        );
        thumb_r + 0.5
    } else {
        thumb_r
    };
    p.circle_filled(
        Pos2::new(center.x, center.y + 1.0),
        draw_r,
        Color32::from_rgba_unmultiplied(0, 0, 0, if is_dark() { 80 } else { 36 }),
    );
    p.circle_filled(
        center,
        draw_r,
        if enabled {
            Color32::WHITE
        } else {
            surface_strong()
        },
    );
    if !is_dark() {
        p.circle_stroke(
            center,
            draw_r,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 40)),
        );
    }
    if show_focus_ring(&resp) {
        p.circle_stroke(center, draw_r + 2.5, Stroke::new(1.5, border_focus()));
    }
    resp.on_hover_cursor(button_cursor(enabled))
}

pub fn themed_slider_f32(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
) -> egui::Response {
    let mut v = *value as f64;
    let resp = themed_slider_f64(
        ui,
        &mut v,
        *range.start() as f64,
        *range.end() as f64,
        step.map(|s| s as f64),
    );
    if resp.changed() {
        *value = v as f32;
    }
    resp
}

pub fn themed_slider_i32(
    ui: &mut egui::Ui,
    value: &mut i32,
    range: RangeInclusive<i32>,
) -> egui::Response {
    let mut v = *value as f64;
    let resp = themed_slider_f64(
        ui,
        &mut v,
        *range.start() as f64,
        *range.end() as f64,
        Some(1.0),
    );
    if resp.changed() {
        *value = v.round() as i32;
    }
    resp
}

pub fn themed_slider_u32(
    ui: &mut egui::Ui,
    value: &mut u32,
    range: RangeInclusive<u32>,
) -> egui::Response {
    let mut v = *value as f64;
    let resp = themed_slider_f64(
        ui,
        &mut v,
        *range.start() as f64,
        *range.end() as f64,
        Some(1.0),
    );
    if resp.changed() {
        *value = v.round().max(0.0) as u32;
    }
    resp
}

pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool, small: bool) -> egui::Response {
    let desired = if small {
        Vec2::new(34.0, 19.0)
    } else {
        Vec2::new(38.0, 22.0)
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
    let r = desired.y * 0.5;
    let p = ui.painter();
    if !enabled {
        p.rect_filled(rect, r, surface_elevated());
        p.rect_stroke(
            rect,
            r,
            Stroke::new(1.0, border_subtle()),
            egui::StrokeKind::Inside,
        );
    } else if *on {
        paint_hgrad_bar(
            p,
            rect,
            mix_color(accent(), accent_btn(), 0.2),
            accent_btn(),
        );
    } else {
        p.rect_filled(rect, r, switch_track_off());
        let stroke = if resp.hovered() {
            border_hover()
        } else {
            border_subtle()
        };
        p.rect_stroke(rect, r, Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
    }

    let thumb_d = if small { 14.0 } else { 18.0 };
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

    if show_focus_ring(&resp) {
        p.rect_stroke(
            rect.expand(2.0),
            r + 2.0,
            Stroke::new(1.5, border_focus()),
            egui::StrokeKind::Outside,
        );
    }
    resp.on_hover_cursor(button_cursor(enabled))
}

pub fn toggle_row(ui: &mut egui::Ui, on: &mut bool, title: &str, subtitle: Option<&str>) -> bool {
    let mut changed = false;
    let text_w = (ui.available_width() - 48.0).max(120.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(text_w, 0.0),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(
                    egui::Label::new(egui::RichText::new(title).size(12.5).color(
                        if ui.is_enabled() {
                            text_primary()
                        } else {
                            text_muted()
                        },
                    ))
                    .wrap(),
                );
                if let Some(sub) = subtitle {
                    ui.add(
                        egui::Label::new(egui::RichText::new(sub).size(11.5).color(text_muted()))
                            .wrap(),
                    );
                }
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed = toggle_switch(ui, on, false).changed();
        });
    });
    changed
}

pub fn responsive_slider_width(ui: &egui::Ui, reserved: f32) -> f32 {
    (ui.available_width() - reserved).clamp(80.0, 260.0)
}

pub fn form_row(ui: &mut egui::Ui, label: &str, add_control: impl FnOnce(&mut egui::Ui)) {
    let total_w = ui.available_width();
    let label_w = 152.0_f32.min((total_w * 0.30).max(108.0));
    let spacing = ui.spacing().item_spacing.x;
    let ctrl_w = (total_w - label_w - spacing * 2.0 - 12.0).max(140.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(label_w, 28.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(label_w);
                ui.set_max_width(label_w);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(label)
                            .size(12.5)
                            .color(text_secondary()),
                    )
                    .wrap(),
                );
            },
        );
        ui.add_space(12.0);
        ui.allocate_ui_with_layout(
            Vec2::new(ctrl_w, 0.0),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_max_width(ctrl_w);
                add_control(ui);
            },
        );
    });
}

pub fn segmented_bar<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    segmented_bar_inner(ui, current, options, 12.0, 20.0, 25.0)
}

pub fn segmented_bar_sm<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    options: &[(T, &str)],
) -> bool {
    segmented_bar_inner(ui, current, options, 11.0, 12.0, 22.0)
}

fn segmented_bar_inner<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    options: &[(T, &str)],
    font_size: f32,
    pad_x: f32,
    pill_h: f32,
) -> bool {
    let mut changed = false;
    let tray = mix_color(surface_elevated(), field_bg(), 0.35);
    egui::Frame::new()
        .fill(tray)
        .stroke(Stroke::new(1.0, border_subtle()))
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                for &(value, label) in options {
                    let active = *current == value;
                    let fg = if active {
                        text_primary()
                    } else {
                        text_secondary()
                    };
                    let font = if active {
                        egui::FontId::new(font_size, egui::FontFamily::Name("bold".into()))
                    } else {
                        egui::FontId::proportional(font_size)
                    };
                    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
                    let desired = Vec2::new(galley.size().x + pad_x, pill_h);
                    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
                    if active {
                        let (top, bot, border) = active_tint_gradient();
                        paint_rounded_vgrad(ui.painter(), rect, INNER_RADIUS, top, bot);
                        ui.painter().rect_stroke(
                            rect,
                            INNER_RADIUS,
                            Stroke::new(1.0, border),
                            egui::StrokeKind::Inside,
                        );
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, INNER_RADIUS, nav_hover());
                    }
                    let text_pos = Pos2::new(
                        rect.center().x - galley.size().x * 0.5,
                        rect.center().y - galley.size().y * 0.5,
                    );
                    ui.painter().galley(text_pos, galley, fg);
                    if show_focus_ring(&resp) {
                        ui.painter().rect_stroke(
                            rect,
                            INNER_RADIUS,
                            Stroke::new(1.5, border_focus()),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.clicked() && !active {
                        *current = value;
                        changed = true;
                    }
                }
            });
        });
    changed
}
