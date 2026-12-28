use egui::{Color32, Margin, Sense, Stroke, Vec2};
use kr_core::config::RgbColor;

use super::*;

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
            .wrap_mode(egui::TextWrapMode::Extend)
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
            .wrap_mode(egui::TextWrapMode::Extend)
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
            .wrap_mode(egui::TextWrapMode::Extend)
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
            .wrap_mode(egui::TextWrapMode::Extend)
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
                                .wrap_mode(egui::TextWrapMode::Extend)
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
    let draft_id = ui.scope_id().with(("hex_draft", ui.next_auto_id()));
    let mut draft = ui
        .ctx()
        .data(|d| d.get_temp::<String>(draft_id))
        .unwrap_or_else(|| color.to_hex());

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            color.r = rgb[0];
            color.g = rgb[1];
            color.b = rgb[2];
            draft = color.to_hex();
            changed = true;
        }
        let resp = ui.add(
            egui::TextEdit::singleline(&mut draft)
                .desired_width(74.0)
                .min_size(egui::vec2(74.0, 22.0))
                .align(egui::Align2::CENTER_CENTER)
                .font(egui::FontId::monospace(11.5))
                .margin(egui::Margin::symmetric(8, 0)),
        );
        if resp.changed() {
            let trimmed = draft.trim();
            let normalized = if trimmed.starts_with('#') {
                trimmed.to_owned()
            } else {
                format!("#{trimmed}")
            };
            if let Some(parsed) = RgbColor::parse_hex(&normalized) {
                *color = parsed;
                changed = true;
            }
        }
        if !resp.has_focus() {
            draft = color.to_hex();
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(draft_id, draft));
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

/// Interactive timing offset row: click the numeric badge to type with the keyboard,
/// and use the adjacent Reset button (requires 2 clicks within 3 seconds).
/// Returns `(value_changed, reset_confirmed)`.
pub fn offset_value_editor(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    decimals: usize,
) -> (bool, bool) {
    use std::time::{Duration, Instant};

    let edit_id = egui::Id::unique((id_salt, "editing"));
    let buf_id = egui::Id::unique((id_salt, "buf"));
    let confirm_id = egui::Id::unique((id_salt, "reset_confirm_at"));

    let mut changed = false;
    let mut reset_confirmed = false;
    let mut editing = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(edit_id))
        .unwrap_or(false);

    if editing {
        let mut buf = ui
            .ctx()
            .data(|d| d.get_temp::<String>(buf_id))
            .unwrap_or_else(|| format!("{:.prec$}", *value, prec = decimals));
        let te_id = egui::Id::unique((id_salt, "text_edit"));
        let resp = ui.add(
            egui::TextEdit::singleline(&mut buf)
                .id(te_id)
                .desired_width(66.0)
                .margin(Margin::symmetric(6, 4))
                .font(egui::TextStyle::Monospace),
        );
        if !resp.has_focus() && ui.ctx().memory(|m| m.focused().is_none()) {
            resp.request_focus();
        }
        let cancelled = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let submitted = ui.input(|i| i.key_pressed(egui::Key::Enter)) || resp.lost_focus();
        if cancelled {
            editing = false;
        } else if submitted {
            let cleaned = buf.trim().trim_end_matches('s').trim().replace(',', ".");
            if let Ok(parsed) = cleaned.parse::<f32>()
                && parsed.is_finite()
            {
                let clamped = parsed.clamp(min, max);
                if (clamped - *value).abs() > f32::EPSILON {
                    *value = clamped;
                    changed = true;
                }
            }
            editing = false;
        }
        ui.ctx().data_mut(|d| {
            d.insert_temp(edit_id, editing);
            d.insert_temp(buf_id, buf);
        });
    } else {
        let label = format!("{:+.prec$} s", *value, prec = decimals);
        let resp = ui
            .add(
                egui::Button::new(
                    egui::RichText::new(label)
                        .size(11.5)
                        .color(text_secondary())
                        .monospace(),
                )
                .fill(bg_base())
                .stroke(Stroke::new(1.0, border_subtle()))
                .min_size(Vec2::new(66.0, 27.0))
                .corner_radius(INNER_RADIUS),
            )
            .on_hover_text("Click to type offset value")
            .on_hover_cursor(egui::CursorIcon::Text);
        if resp.clicked() {
            ui.ctx().data_mut(|d| {
                d.insert_temp(edit_id, true);
                d.insert_temp(buf_id, format!("{:.prec$}", *value, prec = decimals));
            });
            ui.ctx().request_repaint();
        }
    }

    ui.add_space(6.0);

    let timeout = Duration::from_secs(3);
    let mut confirm_at = ui
        .ctx()
        .data(|d| d.get_temp::<Option<Instant>>(confirm_id))
        .flatten();
    if let Some(t0) = confirm_at {
        if t0.elapsed() >= timeout {
            confirm_at = None;
            ui.ctx()
                .data_mut(|d| d.remove::<Option<Instant>>(confirm_id));
        } else {
            ui.ctx().request_repaint_after(Duration::from_millis(120));
        }
    }

    let confirming = confirm_at.is_some();
    let btn_resp = if confirming {
        danger_ghost_button_sm(ui, "Confirm?")
    } else {
        ghost_button_sm(ui, "Reset")
    };
    if btn_resp.clicked() {
        if confirming {
            *value = 0.0;
            changed = true;
            reset_confirmed = true;
            ui.ctx()
                .data_mut(|d| d.remove::<Option<Instant>>(confirm_id));
        } else {
            ui.ctx()
                .data_mut(|d| d.insert_temp(confirm_id, Some(Instant::now())));
            ui.ctx().request_repaint_after(timeout);
        }
    }

    (changed, reset_confirmed)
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
