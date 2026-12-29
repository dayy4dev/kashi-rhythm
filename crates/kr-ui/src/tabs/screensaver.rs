use kr_core::config::{RgbColor, ScreensaverBgMode};

use crate::SettingsApp;
use crate::tabs::visual_tiles::screensaver_bg_tiles;
use crate::theme::{
    card_row, card_row_sep, card_row_stack, card_slider_row_f32, card_toggle_row, chip_button,
    color_row, group_card, note_bg, section_label, slider_value_badge, text_muted,
    themed_slider_u32,
};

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
                "Lyric font scale",
                None,
                &mut self.cfg.screensaver.font_scale,
                0.6..=2.2,
                Some(0.05),
                |v| format!("{v:.2}x"),
            );
            card_row_sep(ui);

            card_row(ui, "Background color", None, |ui| {
                changed |= color_row(ui, &mut self.cfg.screensaver.bg_color);
            });
            card_row_stack(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (label, color) in BG_SWATCHES.iter().rev() {
                        let active = self.cfg.screensaver.bg_mode == ScreensaverBgMode::Solid
                            && self.cfg.screensaver.bg_color == *color;
                        if chip_button(ui, label, active).clicked() {
                            self.cfg.screensaver.bg_color = *color;
                            self.cfg.screensaver.bg_mode = ScreensaverBgMode::Solid;
                            changed = true;
                        }
                    }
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
                    slider_value_badge(ui, &label);
                    ui.spacing_mut().slider_width = 152.0;
                    changed |=
                        themed_slider_u32(ui, &mut self.cfg.screensaver.auto_idle_mins, 0..=60)
                            .changed();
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
