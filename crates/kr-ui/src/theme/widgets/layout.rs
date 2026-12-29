use egui::{Margin, Stroke, Vec2};
use kr_core::config::RgbColor;

use super::super::*;
use super::{danger_ghost_button_sm, ghost_button_sm, toggle_switch};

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
                .min_size(egui::vec2(74.0, 24.0))
                .align(egui::Align2::CENTER_CENTER)
                .font(egui::FontId::proportional(11.5))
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
        .fill(field_bg())
        .stroke(Stroke::new(1.0, border_subtle()))
        .corner_radius(INNER_RADIUS)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.5).color(text_secondary()));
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
                .font(egui::FontId::proportional(11.5)),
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
                        .color(text_secondary()),
                )
                .fill(field_bg())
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
                    .color(text_secondary()),
            );
        });
}
