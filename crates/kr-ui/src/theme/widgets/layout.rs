use egui::{Align, Layout, Margin, Stroke, Vec2};
use kr_core::config::RgbColor;

use super::super::*;
use super::{
    danger_ghost_button_sm, ghost_button_sm, themed_slider_f32, themed_slider_i32, toggle_switch,
};

pub fn section_label(ui: &mut egui::Ui, title: &str, hint: Option<&str>) {
    ui.horizontal(|ui| {
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(title)
                .size(13.5)
                .strong()
                .color(text_primary()),
        );
        if let Some(h) = hint {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(2.0);
                ui.label(egui::RichText::new(h).size(11.5).color(text_muted()));
            });
        }
    });
    ui.add_space(7.0);
}

pub fn section_label_with(ui: &mut egui::Ui, title: &str, add_right: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(title)
                .size(13.5)
                .strong()
                .color(text_primary()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(2.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            add_right(ui);
        });
    });
    ui.add_space(7.0);
}

pub fn group_card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(surface_card())
        .stroke(Stroke::new(1.0, border_subtle()))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(120.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            add_contents(ui);
        });
}

pub fn group_card_pad(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(surface_card())
        .stroke(Stroke::new(1.0, border_subtle()))
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(120.0));
            add_contents(ui);
        });
}

pub fn card_row_sep(ui: &mut egui::Ui) {
    let rect = ui.allocate_space(Vec2::new(ui.available_width(), 1.0)).1;
    ui.painter().rect_filled(rect, 0.0, border_subtle());
}

pub fn card_row(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    add_right: impl FnOnce(&mut egui::Ui),
) {
    let enabled = ui.is_enabled();
    let row_id = egui::Id::unique(("kr_card_row_rw", title));
    let prev_rw = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(row_id))
        .unwrap_or(200.0);
    egui::Frame::new()
        .inner_margin(Margin::symmetric(18, 10))
        .show(ui, |ui| {
            let full_w = ui.available_width().max(160.0);
            ui.set_width(full_w);
            ui.set_min_height(26.0);
            let left_w = (full_w - prev_rw - 18.0).clamp(110.0, (full_w - 60.0).max(110.0));
            let mut measured_rw = prev_rw;
            ui.horizontal(|ui| {
                let left_resp = ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_max_width(left_w);
                        ui.spacing_mut().item_spacing.y = 1.5;
                        ui.add(
                            egui::Label::new(egui::RichText::new(title).size(13.0).color(
                                if enabled {
                                    text_primary()
                                } else {
                                    text_muted()
                                },
                            ))
                            .wrap(),
                        );
                        if let Some(d) = desc {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(d).size(11.5).color(text_muted()),
                                )
                                .wrap(),
                            );
                        }
                    },
                );
                ui.add_space(10.0);
                let mut right_max = ui.available_rect_before_wrap();
                right_max.set_height(left_resp.response.rect.height().max(26.0));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(right_max)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                child.spacing_mut().item_spacing.x = 8.0;
                add_right(&mut child);
                measured_rw = child.min_rect().width().clamp(32.0, full_w * 0.72);
                ui.advance_cursor_after_rect(child.min_rect());
            });
            if (measured_rw - prev_rw).abs() > 1.5 {
                ui.ctx().data_mut(|d| d.insert_temp(row_id, measured_rw));
                ui.ctx().request_repaint();
            }
        });
}

pub fn card_row_custom_left(
    ui: &mut egui::Ui,
    add_left: impl FnOnce(&mut egui::Ui),
    add_right: impl FnOnce(&mut egui::Ui),
) {
    let row_id = ui.scope_id().with("kr_card_row_custom_rw");
    let prev_rw = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(row_id))
        .unwrap_or(320.0);
    egui::Frame::new()
        .inner_margin(Margin::symmetric(18, 10))
        .show(ui, |ui| {
            let full_w = ui.available_width().max(160.0);
            ui.set_width(full_w);
            ui.set_min_height(26.0);
            let left_w = (full_w - prev_rw - 18.0).clamp(140.0, (full_w - 80.0).max(140.0));
            let mut measured_rw = prev_rw;
            ui.horizontal(|ui| {
                let left_resp = ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_max_width(left_w);
                        ui.spacing_mut().item_spacing.y = 1.5;
                        add_left(ui);
                    },
                );
                ui.add_space(10.0);
                let mut right_max = ui.available_rect_before_wrap();
                right_max.set_height(left_resp.response.rect.height().max(26.0));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(right_max)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                child.spacing_mut().item_spacing.x = 8.0;
                add_right(&mut child);
                measured_rw = child.min_rect().width().clamp(40.0, full_w * 0.72);
                ui.advance_cursor_after_rect(child.min_rect());
            });
            if (measured_rw - prev_rw).abs() > 1.5 {
                ui.ctx().data_mut(|d| d.insert_temp(row_id, measured_rw));
                ui.ctx().request_repaint();
            }
        });
}

pub fn card_row_stack(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .inner_margin(Margin::symmetric(18, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(100.0));
            add_contents(ui);
        });
}

pub fn card_toggle_row(ui: &mut egui::Ui, on: &mut bool, title: &str, desc: Option<&str>) -> bool {
    let mut changed = false;
    card_row(ui, title, desc, |ui| {
        changed = toggle_switch(ui, on, false).changed();
    });
    changed
}

pub fn card_slider_row_f32(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    val: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    step: Option<f32>,
    fmt: impl FnOnce(f32) -> String,
) -> bool {
    let badge = fmt(*val);
    let mut changed = false;
    card_row(ui, title, desc, |ui| {
        slider_value_badge(ui, &badge);
        ui.spacing_mut().slider_width = 152.0;
        changed = themed_slider_f32(ui, val, range, step).changed();
    });
    changed
}

pub fn card_slider_row_i32(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    val: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    fmt: impl FnOnce(i32) -> String,
) -> bool {
    let badge = fmt(*val);
    let mut changed = false;
    card_row(ui, title, desc, |ui| {
        slider_value_badge(ui, &badge);
        ui.spacing_mut().slider_width = 152.0;
        changed = themed_slider_i32(ui, val, range).changed();
    });
    changed
}

pub fn card_toggle_header(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    enabled: &mut bool,
    reset_label: &str,
) -> (bool, bool) {
    let mut toggled = false;
    let mut reset = false;
    card_row(ui, title, desc, |ui| {
        toggled = toggle_switch(ui, enabled, false).changed();
        if ghost_button_sm(ui, reset_label).clicked() {
            reset = true;
        }
    });
    (toggled, reset)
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

#[allow(dead_code)]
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
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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

#[allow(dead_code)]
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

    egui::Frame::new()
        .fill(field_bg())
        .stroke(Stroke::new(1.0, border_hover()))
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(Margin {
            left: 4,
            right: 6,
            top: 3,
            bottom: 3,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    color.r = rgb[0];
                    color.g = rgb[1];
                    color.b = rgb[2];
                    draft = color.to_hex();
                    changed = true;
                }
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut draft)
                        .frame(egui::Frame::NONE)
                        .desired_width(66.0)
                        .min_size(egui::vec2(66.0, 20.0))
                        .align(egui::Align2::CENTER_CENTER)
                        .font(egui::FontId::proportional(11.5))
                        .margin(Margin::ZERO),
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
        });
    ui.ctx().data_mut(|d| d.insert_temp(draft_id, draft));
    changed
}

pub fn slider_value_badge(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new()
        .fill(field_bg())
        .stroke(Stroke::new(1.0, border_subtle()))
        .corner_radius(INNER_RADIUS)
        .inner_margin(Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(42.0, 16.0),
                Layout::centered_and_justified(egui::Direction::LeftToRight),
                |ui| {
                    ui.label(egui::RichText::new(text).size(11.5).color(text_secondary()));
                },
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
                .min_size(Vec2::new(64.0, 26.0))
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

    ui.add_space(4.0);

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
        .fill(field_bg())
        .stroke(Stroke::new(1.0, border_hover()))
        .corner_radius(5.0)
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(label)
                    .size(11.0)
                    .color(text_secondary()),
            );
        });
}
