use egui::{Align, Layout, Margin, Stroke, Vec2};
use kr_core::config::RgbColor;

use super::super::*;
use super::{
    ghost_button_sm, slider_value_controls_f32, slider_value_controls_i32, themed_slider_f32,
    themed_slider_i32, toggle_switch,
};

pub fn section_label(ui: &mut egui::Ui, title: &str, hint: Option<&str>) {
    ui.horizontal(|ui| {
        ui.add_space(2.0);
        ui.label(bold_text(title, 13.5, text_primary()));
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
        ui.label(bold_text(title, 13.5, text_primary()));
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

fn card_row_impl(
    ui: &mut egui::Ui,
    salt: &str,
    default_rw: f32,
    min_left_w: f32,
    add_left: impl FnOnce(&mut egui::Ui),
    add_right: impl FnOnce(&mut egui::Ui),
) {
    let row_id = ui
        .scope_id()
        .with(("kr_card_row_sz", salt, ui.next_auto_id()));
    let (prev_rw, prev_lh, prev_rh) = ui
        .ctx()
        .data(|d| d.get_temp::<(f32, f32, f32)>(row_id))
        .unwrap_or((default_rw, 20.0, 26.0));
    egui::Frame::new()
        .inner_margin(Margin::symmetric(18, 12))
        .show(ui, |ui| {
            let full_w = ui.available_width().max(160.0);
            ui.set_width(full_w);
            let gap = 16.0;
            let max_rw = (full_w - min_left_w - gap).max(24.0);
            let clamped_prev_rw = prev_rw.clamp(24.0, max_rw);
            let left_w =
                (full_w - clamped_prev_rw - gap).clamp(min_left_w, (full_w - 40.0).max(min_left_w));
            let row_left = ui.cursor().left();
            let row_right = row_left + full_w;
            let top = ui.cursor().top();
            let row_h = prev_lh.max(prev_rh).max(26.0);

            let left_y = top + ((row_h - prev_lh) * 0.5).max(0.0);
            let left_max =
                egui::Rect::from_min_size(egui::pos2(row_left, left_y), Vec2::new(left_w, 1000.0));
            let mut left_child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_max)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            left_child.set_max_width(left_w);
            left_child.spacing_mut().item_spacing.y = 2.0;
            add_left(&mut left_child);
            let actual_lh = left_child.min_rect().height();

            let rx = (row_right - clamped_prev_rw).max(row_left + left_w + gap);
            let right_max =
                egui::Rect::from_min_max(egui::pos2(rx, top), egui::pos2(row_right, top + row_h));
            let mut right_child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_max)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            right_child.spacing_mut().item_spacing.x = 8.0;
            add_right(&mut right_child);
            let actual_rw = right_child.min_rect().width().clamp(24.0, max_rw);
            let actual_rh = right_child.min_rect().height();

            let final_h = actual_lh.max(actual_rh).max(26.0);
            ui.allocate_space(Vec2::new(full_w, final_h));

            if (actual_rw - prev_rw).abs() > 1.0
                || (actual_lh - prev_lh).abs() > 1.0
                || (actual_rh - prev_rh).abs() > 1.0
            {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(row_id, (actual_rw, actual_lh, actual_rh)));
                ui.ctx().request_repaint();
            }
        });
}

fn card_row_titled(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    title_bold: bool,
    add_right: impl FnOnce(&mut egui::Ui),
) {
    let enabled = ui.is_enabled();
    let title_color = if enabled {
        text_primary()
    } else {
        text_muted()
    };
    card_row_impl(
        ui,
        title,
        160.0,
        100.0,
        |ui| {
            let rt = if title_bold {
                bold_text(title, 13.5, title_color)
            } else {
                egui::RichText::new(title).size(13.5).color(title_color)
            };
            ui.add(egui::Label::new(rt).wrap());
            if let Some(d) = desc {
                ui.add(
                    egui::Label::new(egui::RichText::new(d).size(12.0).color(text_muted())).wrap(),
                );
            }
        },
        add_right,
    );
}

pub fn card_row(
    ui: &mut egui::Ui,
    title: &str,
    desc: Option<&str>,
    add_right: impl FnOnce(&mut egui::Ui),
) {
    card_row_titled(ui, title, desc, false, add_right);
}

pub fn card_row_custom_left(
    ui: &mut egui::Ui,
    add_left: impl FnOnce(&mut egui::Ui),
    add_right: impl FnOnce(&mut egui::Ui),
) {
    card_row_impl(ui, "custom_left", 300.0, 140.0, add_left, add_right);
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

#[allow(clippy::too_many_arguments)]
pub fn card_slider_row_f32(
    ui: &mut egui::Ui,
    id_salt: &str,
    title: &str,
    desc: Option<&str>,
    val: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    step: Option<f32>,
    default: f32,
    fmt: impl FnOnce(f32) -> String,
) -> bool {
    let badge = fmt(*val);
    let mut changed = false;
    card_row(ui, title, desc, |ui| {
        ui.spacing_mut().slider_width = 138.0;
        let r = range.clone();
        changed |= themed_slider_f32(ui, val, range, step).changed();
        let (ed_changed, _) =
            slider_value_controls_f32(ui, id_salt, &badge, val, r, default, 58.0, None);
        changed |= ed_changed;
    });
    changed
}

#[allow(clippy::too_many_arguments)]
pub fn card_slider_row_i32(
    ui: &mut egui::Ui,
    id_salt: &str,
    title: &str,
    desc: Option<&str>,
    val: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    default: i32,
    fmt: impl FnOnce(i32) -> String,
) -> bool {
    let badge = fmt(*val);
    let mut changed = false;
    card_row(ui, title, desc, |ui| {
        ui.spacing_mut().slider_width = 138.0;
        let r = range.clone();
        changed |= themed_slider_i32(ui, val, range).changed();
        let (ed_changed, _) = slider_value_controls_i32(ui, id_salt, &badge, val, r, default, 58.0);
        changed |= ed_changed;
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
    card_row_titled(ui, title, desc, true, |ui| {
        if ghost_button_sm(ui, reset_label).clicked() {
            reset = true;
        }
        toggled = toggle_switch(ui, enabled, false).changed();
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
        ui.label(bold_text(title, 13.5, text_primary()));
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
            ui.label(bold_text(title, 13.5, text_primary()));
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
                let sw_resp = ui.color_edit_button_srgb(&mut rgb);
                if sw_resp.changed() {
                    color.r = rgb[0];
                    color.g = rgb[1];
                    color.b = rgb[2];
                    draft = color.to_hex();
                    changed = true;
                }
                let sw_border = if is_dark() {
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 46)
                } else {
                    egui::Color32::from_rgba_unmultiplied(0, 0, 0, 64)
                };
                ui.painter().rect_stroke(
                    sw_resp.rect,
                    4.0,
                    Stroke::new(1.0, sw_border),
                    egui::StrokeKind::Inside,
                );
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut draft)
                        .frame(egui::Frame::NONE)
                        .desired_width(68.0)
                        .min_size(egui::vec2(68.0, 20.0))
                        .align(egui::Align2::CENTER_CENTER)
                        .font(egui::FontId::proportional(11.5))
                        .text_color(text_primary())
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
