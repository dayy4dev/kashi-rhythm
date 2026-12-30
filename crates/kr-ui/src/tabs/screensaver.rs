use kr_core::config::{RgbColor, ScreensaverBgMode};

use crate::SettingsApp;
use crate::tabs::visual_tiles::screensaver_bg_tiles;
use crate::theme::{
    CONTROL_RADIUS, active_tint_gradient, border_focus, border_hover, border_subtle, card_row,
    card_row_sep, card_row_stack, card_slider_row_f32, card_toggle_row, color_row, field_bg,
    group_card, note_bg, paint_rounded_vgrad, section_label, slider_value_controls_u32,
    surface_elevated, text_muted, text_primary, themed_slider_u32,
};

fn swatch_chip(ui: &mut egui::Ui, label: &str, color: RgbColor, active: bool) -> egui::Response {
    let font = egui::FontId::proportional(11.5);
    let fg = if active { text_primary() } else { text_muted() };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let pad_x = 10.0;
    let swatch = 10.0;
    let gap = 6.0;
    let desired = egui::vec2(galley.size().x + pad_x * 2.0 + swatch + gap, 27.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let enabled = ui.is_enabled();
    let hovered = enabled && resp.hovered();
    let key_activate = enabled
        && resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    if active && enabled {
        let (top, bot, border) = active_tint_gradient();
        paint_rounded_vgrad(ui.painter(), rect, CONTROL_RADIUS, top, bot);
        ui.painter().rect_stroke(
            rect,
            CONTROL_RADIUS,
            egui::Stroke::new(1.0, if hovered { border_hover() } else { border }),
            egui::StrokeKind::Inside,
        );
    } else {
        ui.painter().rect_filled(
            rect,
            CONTROL_RADIUS,
            if hovered {
                surface_elevated()
            } else {
                field_bg()
            },
        );
        ui.painter().rect_stroke(
            rect,
            CONTROL_RADIUS,
            egui::Stroke::new(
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
    let sw_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + pad_x, rect.center().y - swatch * 0.5),
        egui::vec2(swatch, swatch),
    );
    ui.painter().rect_filled(
        sw_rect,
        3.0,
        egui::Color32::from_rgb(color.r, color.g, color.b),
    );
    let sw_border = if crate::theme::is_dark() {
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 56)
    } else {
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, 56)
    };
    ui.painter().rect_stroke(
        sw_rect,
        3.0,
        egui::Stroke::new(1.0, sw_border),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(
        egui::pos2(
            sw_rect.right() + gap,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    if enabled && crate::theme::show_focus_ring(&resp) {
        ui.painter().rect_stroke(
            rect.expand(1.5),
            CONTROL_RADIUS + 1.0,
            egui::Stroke::new(1.5, border_focus()),
            egui::StrokeKind::Outside,
        );
    }
    let mut resp = resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    });
    if key_activate {
        resp.flags |= egui::response::Flags::CLICKED;
    }
    resp
}

const BG_SWATCHES: [(&str, RgbColor); 4] = [
    (
        "OLED Black",
        RgbColor {
            r: 0x0A,
            g: 0x0A,
            b: 0x0C,
        },
    ),
    (
        "Slate",
        RgbColor {
            r: 0x1E,
            g: 0x24,
            b: 0x2E,
        },
    ),
    (
        "Chroma Green",
        RgbColor {
            r: 0x00,
            g: 0xB1,
            b: 0x40,
        },
    ),
    (
        "Chroma Blue",
        RgbColor {
            r: 0x00,
            g: 0x47,
            b: 0xAB,
        },
    ),
];

impl SettingsApp {
    pub fn render_screensaver(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;

        section_label(ui, "Background mode", None);
        let mut bg_mode = self.cfg.screensaver.bg_mode;
        if screensaver_bg_tiles(
            ui,
            &mut bg_mode,
            &self.cfg.screensaver,
            self.now_playing.title.as_deref(),
            self.now_playing.artist.as_deref(),
            self.now_playing.cover_bytes.as_deref(),
            self.now_playing.cover_rev,
        ) {
            self.cfg.screensaver.bg_mode = bg_mode;
            changed = true;
        }

        ui.add_space(18.0);
        section_label(ui, "Display & Color", None);
        group_card(ui, |ui| {
            if !self.monitors.is_empty() {
                card_row(ui, "Display monitor", None, |ui| {
                    let current_label = if self.cfg.screensaver.monitor.is_empty() {
                        "Primary / Default".to_owned()
                    } else {
                        self.monitors
                            .iter()
                            .find(|m| m.key == self.cfg.screensaver.monitor)
                            .map(|m| m.label.clone())
                            .unwrap_or_else(|| self.cfg.screensaver.monitor.clone())
                    };
                    egui::ComboBox::from_id_salt("kr_ss_monitor")
                        .selected_text(current_label)
                        .width(210.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(
                                    self.cfg.screensaver.monitor.is_empty(),
                                    "Primary / Default",
                                )
                                .clicked()
                            {
                                self.cfg.screensaver.monitor.clear();
                                changed = true;
                            }
                            for mon in &self.monitors {
                                let active = self.cfg.screensaver.monitor == mon.key;
                                if ui.selectable_label(active, &mon.label).clicked() {
                                    self.cfg.screensaver.monitor = mon.key.clone();
                                    changed = true;
                                }
                            }
                        });
                });
                card_row_sep(ui);
            }

            changed |= card_slider_row_f32(
                ui,
                "ss_font_scale",
                "Lyric font scale",
                None,
                &mut self.cfg.screensaver.font_scale,
                0.6..=2.2,
                Some(0.05),
                1.15,
                |v| format!("{v:.2}x"),
            );
            card_row_sep(ui);

            card_row(ui, "Background color", None, |ui| {
                if color_row(ui, &mut self.cfg.screensaver.bg_color) {
                    self.cfg.screensaver.bg_mode = ScreensaverBgMode::Solid;
                    changed = true;
                }
            });
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: 18,
                    right: 18,
                    top: 0,
                    bottom: 12,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width().max(100.0));
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for (label, color) in BG_SWATCHES.iter().rev() {
                                let active = self.cfg.screensaver.bg_mode
                                    == ScreensaverBgMode::Solid
                                    && self.cfg.screensaver.bg_color == *color;
                                if swatch_chip(ui, label, *color, active).clicked() {
                                    self.cfg.screensaver.bg_color = *color;
                                    self.cfg.screensaver.bg_mode = ScreensaverBgMode::Solid;
                                    changed = true;
                                }
                            }
                        });
                    });
                });
        });

        ui.add_space(18.0);
        section_label(ui, "Behavior & Protection", None);
        group_card(ui, |ui| {
            changed |= card_toggle_row(
                ui,
                &mut self.cfg.screensaver.start_fullscreen,
                "Start in fullscreen mode",
                None,
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut self.cfg.screensaver.hide_cursor,
                "Hide mouse cursor in fullscreen",
                None,
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut self.cfg.screensaver.oled_drift,
                "Subtle OLED pixel drift",
                None,
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut self.cfg.screensaver.beat_pulse,
                "Beat-reactive background pulse",
                Some("Gently lifts background brightness on kick beats"),
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut self.cfg.screensaver.show_clock,
                "Show clock in corner",
                None,
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut self.cfg.screensaver.show_track,
                "Show song title & artist",
                None,
            );
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut self.cfg.screensaver.exit_on_input,
                "Close on click or Esc",
                None,
            );
            card_row_sep(ui);

            card_row(
                ui,
                "Auto-open when idle",
                Some("Only triggers while music is playing"),
                |ui| {
                    let label = if self.cfg.screensaver.auto_idle_mins == 0 {
                        "Off".to_owned()
                    } else {
                        format!("{} min", self.cfg.screensaver.auto_idle_mins)
                    };
                    ui.spacing_mut().slider_width = 138.0;
                    changed |=
                        themed_slider_u32(ui, &mut self.cfg.screensaver.auto_idle_mins, 0..=60)
                            .changed();
                    let (ed_changed, _) = slider_value_controls_u32(
                        ui,
                        "ss_auto_idle",
                        &label,
                        &mut self.cfg.screensaver.auto_idle_mins,
                        0..=60,
                        0,
                        58.0,
                        true,
                    );
                    changed |= ed_changed;
                },
            );
            card_row_sep(ui);
            card_row_stack(ui, |ui| {
                egui::Frame::new()
                    .fill(note_bg())
                    .stroke(egui::Stroke::new(1.0, crate::theme::border_subtle()))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            egui::RichText::new(
                                "Right-click the Stage window for Fullscreen (F11), Background Mode, Clock, Track Info, and Close. Auto-open only triggers while music is playing.",
                            )
                            .size(11.5)
                            .color(text_muted()),
                        );
                    });
            });
        });

        if changed {
            self.mark_dirty();
        }
    }
}
