use kr_core::config::{RgbColor, ScreensaverBgMode};

use crate::SettingsApp;
use crate::theme::{
    chip_button, color_row, divider, form_row, section_card, section_card_with_desc, segmented_bar,
    slider_value_badge, text_muted, toggle_row,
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

        section_card_with_desc(
            ui,
            "Screen Saver",
            Some(
                "Open from the system tray (Open Screen Saver). Displays lyrics in a dedicated window with no deadzones.",
            ),
            |ui| {
                form_row(ui, "Background mode", |ui| {
                    changed |= segmented_bar(
                        ui,
                        &mut self.cfg.screensaver.bg_mode,
                        &[
                            (ScreensaverBgMode::Solid, "Solid color"),
                            (ScreensaverBgMode::Gradient, "Album gradient"),
                            (ScreensaverBgMode::Cover, "Blurred cover"),
                        ],
                    );
                });
                ui.add_space(10.0);

                form_row(ui, "Background color", |ui| {
                    changed |= color_row(ui, &mut self.cfg.screensaver.bg_color);
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                        for (label, color) in BG_SWATCHES {
                            let active = self.cfg.screensaver.bg_mode == ScreensaverBgMode::Solid
                                && self.cfg.screensaver.bg_color == color;
                            if chip_button(ui, label, active).clicked() {
                                self.cfg.screensaver.bg_color = color;
                                self.cfg.screensaver.bg_mode = ScreensaverBgMode::Solid;
                                changed = true;
                            }
                        }
                    });
                });
            },
        );

        ui.add_space(14.0);

        section_card(ui, "Behavior & Protection", |ui| {
            changed |= toggle_row(
                ui,
                &mut self.cfg.screensaver.start_fullscreen,
                "Start in fullscreen mode",
                None,
            );
            ui.add_space(10.0);
            changed |= toggle_row(
                ui,
                &mut self.cfg.screensaver.hide_cursor,
                "Hide mouse cursor in fullscreen",
                None,
            );
            ui.add_space(10.0);
            changed |= toggle_row(
                ui,
                &mut self.cfg.screensaver.oled_drift,
                "Subtle OLED pixel drift",
                None,
            );
            ui.add_space(10.0);
            changed |= toggle_row(
                ui,
                &mut self.cfg.screensaver.show_clock,
                "Show clock in corner",
                None,
            );
            ui.add_space(10.0);
            changed |= toggle_row(
                ui,
                &mut self.cfg.screensaver.show_track,
                "Show song title & artist",
                None,
            );
            ui.add_space(10.0);
            changed |= toggle_row(
                ui,
                &mut self.cfg.screensaver.exit_on_input,
                "Close on click or Esc",
                None,
            );

            divider(ui);

            form_row(ui, "Auto-open when idle", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width = 210.0;
                    let mut mins = self.cfg.screensaver.auto_idle_mins as f32;
                    let resp = ui.add(
                        egui::Slider::new(&mut mins, 0.0..=60.0)
                            .step_by(1.0)
                            .show_value(false),
                    );
                    if resp.changed() {
                        self.cfg.screensaver.auto_idle_mins = mins.round() as u32;
                        changed = true;
                    }
                    let label = if self.cfg.screensaver.auto_idle_mins == 0 {
                        "Off".to_owned()
                    } else {
                        format!("{} min", self.cfg.screensaver.auto_idle_mins)
                    };
                    slider_value_badge(ui, &label);
                });
            });
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "Right-click the Stage window for Fullscreen (F11), Background Mode, Clock, Track Info, and Close. Auto-open only triggers while music is playing.",
                )
                .size(11.5)
                .color(text_muted()),
            );
        });

        if changed {
            self.mark_dirty();
        }
    }
}
