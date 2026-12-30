mod controls;
mod layout;
mod slider_value;

pub use self::controls::*;
pub use self::layout::*;
pub use self::slider_value::*;

use egui::{Color32, Margin, Pos2, Rect, Sense, Stroke, Vec2};

use super::*;

fn paint_focus_ring(ui: &egui::Ui, rect: Rect, radius: f32) {
    ui.painter().rect_stroke(
        rect.expand(1.5),
        radius + 1.0,
        Stroke::new(1.5, border_focus()),
        egui::StrokeKind::Outside,
    );
}

fn button_cursor(enabled: bool) -> egui::CursorIcon {
    if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    }
}

pub fn accent_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    accent_button_sized(ui, label, 30.0, 12.0)
}

pub fn accent_button_sm(ui: &mut egui::Ui, label: &str) -> egui::Response {
    accent_button_sized(ui, label, 27.0, 11.5)
}

fn accent_button_sized(ui: &mut egui::Ui, label: &str, h: f32, size: f32) -> egui::Response {
    let enabled = ui.is_enabled();
    let fg = if enabled { accent_ink() } else { text_muted() };
    let font = egui::FontId::new(size, egui::FontFamily::Name("bold".into()));
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let pad_x = ui.spacing().button_padding.x;
    let desired = Vec2::new(galley.size().x + pad_x * 2.0, h);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let key_activate = enabled
        && resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    let hovered = enabled && resp.hovered();
    let fill = if !enabled {
        surface_elevated()
    } else if hovered {
        accent_hover()
    } else {
        accent_btn()
    };
    let stroke = if enabled {
        Stroke::NONE
    } else {
        Stroke::new(1.0, border_subtle())
    };
    ui.painter().rect_filled(rect, CONTROL_RADIUS, fill);
    if stroke != Stroke::NONE {
        ui.painter()
            .rect_stroke(rect, CONTROL_RADIUS, stroke, egui::StrokeKind::Inside);
    }
    let text_pos = Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(text_pos, galley, fg);
    if show_focus_ring(&resp) {
        paint_focus_ring(ui, rect, CONTROL_RADIUS);
    }
    let mut resp = resp.on_hover_cursor(button_cursor(enabled));
    if key_activate {
        resp.flags |= egui::response::Flags::CLICKED;
    }
    resp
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
                field_bg()
            })
            .stroke(Stroke::new(1.0, border_subtle()))
            .min_size(Vec2::new(0.0, h))
            .corner_radius(CONTROL_RADIUS),
    );
    if show_focus_ring(&resp) {
        paint_focus_ring(ui, resp.rect, CONTROL_RADIUS);
    }
    resp.on_hover_cursor(button_cursor(enabled))
}

pub fn danger_ghost_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    danger_ghost_button_sized(ui, label, 30.0, 12.0)
}

pub fn danger_ghost_button_sm(ui: &mut egui::Ui, label: &str) -> egui::Response {
    danger_ghost_button_sized(ui, label, 27.0, 11.5)
}

fn danger_ghost_button_sized(ui: &mut egui::Ui, label: &str, h: f32, size: f32) -> egui::Response {
    let enabled = ui.is_enabled();
    let font = egui::FontId::proportional(size);
    let temp_fg = if enabled { danger_text() } else { text_muted() };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, temp_fg);
    let pad_x = ui.spacing().button_padding.x;
    let desired = Vec2::new(galley.size().x + pad_x * 2.0, h);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let key_activate = enabled
        && resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    let hovered = enabled && resp.hovered();

    let (top, bot, border, fg) = if !enabled {
        (field_bg(), field_bg(), border_subtle(), text_muted())
    } else if hovered {
        let hbg = danger_hover_bg();
        (hbg, hbg, danger_hover_border(), danger_text_hover())
    } else {
        (
            danger_fill_top(),
            danger_fill_bottom(),
            danger_border(),
            danger_text(),
        )
    };
    paint_rounded_vgrad(ui.painter(), rect, CONTROL_RADIUS, top, bot);
    ui.painter().rect_stroke(
        rect,
        CONTROL_RADIUS,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let text_pos = Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(text_pos, galley, fg);
    if show_focus_ring(&resp) {
        paint_focus_ring(ui, rect, CONTROL_RADIUS);
    }
    let mut resp = resp.on_hover_cursor(button_cursor(enabled));
    if key_activate {
        resp.flags |= egui::response::Flags::CLICKED;
    }
    resp
}

fn chip_painted(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    hide_style: bool,
    show_check: bool,
) -> egui::Response {
    let font = egui::FontId::proportional(11.5);
    let icon_w = if (show_check && active) || (hide_style && active) {
        16.0
    } else {
        0.0
    };
    let enabled = ui.is_enabled();
    let fg = if !enabled {
        text_muted()
    } else if active {
        if hide_style {
            danger_text()
        } else {
            text_primary()
        }
    } else {
        text_muted()
    };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let pad_x = 11.0;
    let desired = Vec2::new(galley.size().x + pad_x * 2.0 + icon_w, 27.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hovered = enabled && resp.hovered();
    let key_activate = enabled
        && resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));

    if active && enabled {
        let (top, bot, border) = if hide_style {
            hide_tint_gradient()
        } else {
            active_tint_gradient()
        };
        paint_rounded_vgrad(ui.painter(), rect, CONTROL_RADIUS, top, bot);
        ui.painter().rect_stroke(
            rect,
            CONTROL_RADIUS,
            Stroke::new(1.0, if hovered { border_hover() } else { border }),
            egui::StrokeKind::Inside,
        );
    } else {
        let fill = if hovered {
            surface_elevated()
        } else {
            field_bg()
        };
        ui.painter().rect_filled(rect, CONTROL_RADIUS, fill);
        ui.painter().rect_stroke(
            rect,
            CONTROL_RADIUS,
            Stroke::new(
                1.0,
                if hovered {
                    border_hover()
                } else {
                    border_subtle()
                },
            ),
            egui::StrokeKind::Inside,
        );
    }

    let mut text_x = rect.left() + pad_x;
    if hide_style && active {
        draw_eye_off_icon(
            ui.painter(),
            Pos2::new(text_x + 5.0, rect.center().y),
            11.0,
            danger_text(),
        );
        text_x += icon_w;
    } else if show_check && active {
        draw_check_icon(
            ui.painter(),
            Pos2::new(text_x + 4.5, rect.center().y),
            9.5,
            accent(),
        );
        text_x += icon_w;
    }
    let text_pos = Pos2::new(text_x, rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(text_pos, galley, fg);
    if enabled && show_focus_ring(&resp) {
        paint_focus_ring(ui, rect, CONTROL_RADIUS);
    }
    let mut resp = resp.on_hover_cursor(button_cursor(enabled));
    if key_activate {
        resp.flags |= egui::response::Flags::CLICKED;
    }
    resp
}

pub fn chip_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    chip_painted(ui, label, active, false, false)
}

pub fn chip_button_check(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    chip_painted(ui, label, active, false, true)
}

pub fn chip_button_hide(ui: &mut egui::Ui, label: &str, hidden: bool) -> egui::Response {
    chip_painted(ui, label, hidden, true, false)
}

pub fn status_badge_dot(ui: &mut egui::Ui, label: &str, dot_color: Color32) {
    egui::Frame::new()
        .fill(surface_elevated())
        .stroke(Stroke::new(1.0, border_subtle()))
        .corner_radius(INNER_RADIUS)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                ui.painter()
                    .circle_filled(dot_rect.center(), 3.0, dot_color);
                ui.label(
                    egui::RichText::new(label)
                        .size(11.0)
                        .strong()
                        .color(text_secondary()),
                );
            });
        });
}

pub fn status_badge(ui: &mut egui::Ui, label: &str) {
    status_badge_dot(ui, label, status_warn_dot());
}

pub fn pill_tag(ui: &mut egui::Ui, label: &str) {
    egui::Frame::new()
        .fill(surface_elevated())
        .stroke(Stroke::new(1.0, border_subtle()))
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

pub fn themed_checkbox(ui: &mut egui::Ui, checked: &mut bool, label: &str) -> egui::Response {
    let enabled = ui.is_enabled();
    let mut toggled = false;
    let resp = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (box_rect, mut box_resp) =
                ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
            let key_toggle = box_resp.has_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter));
            if enabled && (box_resp.clicked() || key_toggle) {
                toggled = true;
            }
            let r = 4.5;
            if *checked {
                let top = if enabled {
                    mix_color(accent(), accent_btn(), 0.18)
                } else {
                    surface_strong()
                };
                let bot = if enabled {
                    accent_btn()
                } else {
                    surface_strong()
                };
                paint_rounded_vgrad(ui.painter(), box_rect, r, top, bot);
                draw_check_icon(
                    ui.painter(),
                    box_rect.center(),
                    9.5,
                    if enabled { accent_ink() } else { text_muted() },
                );
            } else {
                ui.painter().rect_filled(box_rect, r, field_bg());
                let stroke_col = if box_resp.hovered() && enabled {
                    accent()
                } else {
                    border_hover()
                };
                ui.painter().rect_stroke(
                    box_rect,
                    r,
                    Stroke::new(1.0, stroke_col),
                    egui::StrokeKind::Inside,
                );
            }
            if show_focus_ring(&box_resp) {
                paint_focus_ring(ui, box_rect, r);
            }
            box_resp = box_resp.on_hover_cursor(button_cursor(enabled));

            if !label.is_empty() {
                let fg = if enabled {
                    text_primary()
                } else {
                    text_muted()
                };
                let lbl_resp = ui
                    .add(
                        egui::Label::new(egui::RichText::new(label).size(12.5).color(fg))
                            .wrap()
                            .sense(Sense::click()),
                    )
                    .on_hover_cursor(button_cursor(enabled));
                if enabled && lbl_resp.clicked() {
                    toggled = true;
                }
                box_resp |= lbl_resp;
            }
            box_resp
        })
        .inner;

    let mut out = resp;
    if toggled {
        *checked = !*checked;
        out.mark_changed();
    }
    out
}
