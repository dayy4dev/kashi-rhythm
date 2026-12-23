use kr_core::config::{RgbColor, ScreensaverBgMode};

use crate::SettingsApp;
use crate::theme::{color_row, muted_color, outline_pill_button, section_card};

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
            r: 0x14,
            g: 0x18,
            b: 0x24,
        },
    ),
    (
        "Chroma Green",
        RgbColor {
            r: 0x00,
            g: 0xFF,
            b: 0x00,
        },
    ),
    (
        "Chroma Blue",
        RgbColor {
            r: 0x00,
            g: 0x00,
            b: 0xFF,
        },
    ),
];

impl SettingsApp {
    pub fn render_screensaver(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;

        section_card(ui, "Screen Saver & Stream Stage", |ui| {
            ui.label(
                egui::RichText::new(
                    "Open from the system tray (Open Screen Saver). Uses a standard window with no deadzones so Discord Screen Share and OBS Window Capture can capture it cleanly.",
                )
                .size(12.5)
                .color(muted_color()),
            );
            ui.add_space(10.0);

            egui::Grid::new("grid_screensaver_bg")
                .num_columns(2)
                .spacing([18.0, 10.0])
                .show(ui, |ui| {
                    ui.label("Background mode");
                    ui.horizontal(|ui| {
                        for (mode, label) in [
                            (ScreensaverBgMode::Solid, "Solid color"),
                            (ScreensaverBgMode::Gradient, "Album gradient"),
                            (ScreensaverBgMode::Cover, "Blurred cover"),
                        ] {
                            if ui
                                .selectable_label(self.cfg.screensaver.bg_mode == mode, label)
                                .clicked()
                            {
                                self.cfg.screensaver.bg_mode = mode;
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Background color");
                    ui.vertical(|ui| {
                        changed |= color_row(ui, &mut self.cfg.screensaver.bg_color);
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for (label, color) in BG_SWATCHES {
                                if outline_pill_button(ui, label).clicked() {
                                    self.cfg.screensaver.bg_color = color;
                                    self.cfg.screensaver.bg_mode = ScreensaverBgMode::Solid;
                                    changed = true;
                                }
                            }
                        });
                    });
                    ui.end_row();
                });
        });

        ui.add_space(10.0);

        section_card(ui, "Behavior & Protection", |ui| {
            changed |= ui
                .checkbox(
                    &mut self.cfg.screensaver.start_fullscreen,
                    "Start in fullscreen mode",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.cfg.screensaver.hide_cursor,
                    "Hide mouse cursor in fullscreen",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.cfg.screensaver.oled_drift,
                    "Subtle OLED pixel drift",
                )
                .changed();
            changed |= ui
                .checkbox(&mut self.cfg.screensaver.show_clock, "Show clock in corner")
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.cfg.screensaver.show_track,
                    "Show song title & artist",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.cfg.screensaver.exit_on_input,
                    "Close on click or Esc (turn off when streaming to Discord/OBS)",
                )
                .changed();

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Auto-open when idle");
                let mut mins = self.cfg.screensaver.auto_idle_mins as f32;
                let resp = ui.add(
                    egui::Slider::new(&mut mins, 0.0..=60.0)
                        .step_by(1.0)
                        .suffix(" min"),
                );
                if resp.changed() {
                    self.cfg.screensaver.auto_idle_mins = mins.round() as u32;
                    changed = true;
                }
                if self.cfg.screensaver.auto_idle_mins == 0 {
                    ui.label(egui::RichText::new("Off").color(muted_color()).size(12.0));
                }
            });
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(
                    "Right-click the Stage window for Fullscreen (F11), Background Mode, Clock, Track Info, and Close. Auto-open only triggers while music is playing.",
                )
                .size(12.0)
                .color(muted_color()),
            );
        });

        if changed {
            self.mark_dirty();
        }
    }
}
