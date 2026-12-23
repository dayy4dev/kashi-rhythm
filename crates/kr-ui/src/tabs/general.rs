use kr_core::config::{
    AnimationStyle, ColorMode, DisplayMode, HeldStyle, Position, RECOMMENDED_FONTS, TitleDropMode,
};

use crate::SettingsApp;
use crate::theme::{SMOKE, section_card};

impl SettingsApp {
    pub fn render_general(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;
        self.render_presets_card(ui);

        ui.add_space(10.0);
        section_card(ui, tr.overlay_layout, |ui| {
            egui::Grid::new("grid_layout")
                .num_columns(2)
                .spacing([18.0, 10.0])
                .show(ui, |ui| {
                    ui.label("Display mode");
                    ui.horizontal(|ui| {
                        for (mode, label) in [
                            (DisplayMode::Classic, "Classic"),
                            (DisplayMode::Edit, "Edit"),
                            (DisplayMode::Typewriter, "Typewriter"),
                        ] {
                            if ui.selectable_label(self.cfg.mode == mode, label).clicked() {
                                self.cfg.mode = mode;
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Position");
                    ui.horizontal(|ui| {
                        for (pos, label) in [
                            (Position::Left, "Left"),
                            (Position::Center, "Center"),
                            (Position::Right, "Right"),
                        ] {
                            if ui
                                .selectable_label(self.cfg.position == pos, label)
                                .clicked()
                            {
                                self.cfg.position = pos;
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Color palette");
                    ui.horizontal(|ui| {
                        for (col, label) in [
                            (ColorMode::Album, "Album colors"),
                            (ColorMode::White, "White"),
                        ] {
                            if ui.selectable_label(self.cfg.color == col, label).clicked() {
                                self.cfg.color = col;
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Animation style");
                    ui.horizontal(|ui| {
                        for (st, label) in [
                            (AnimationStyle::Kinetic, "Kinetic"),
                            (AnimationStyle::Karaoke, "Karaoke"),
                            (AnimationStyle::Simple, "Simple"),
                        ] {
                            if ui.selectable_label(self.cfg.style == st, label).clicked() {
                                self.cfg.style = st;
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Font family");
                    let current_font = if self.cfg.font.trim().is_empty() {
                        "Segoe UI Variable Display"
                    } else {
                        self.cfg.font.as_str()
                    };
                    egui::ComboBox::from_id_salt("installed_fonts_combo")
                        .selected_text(current_font)
                        .width(280.0)
                        .height(300.0)
                        .show_ui(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.font_search)
                                    .desired_width(ui.available_width())
                                    .hint_text("Search installed fonts..."),
                            );
                            ui.add_space(4.0);
                            let query = self.font_search.trim().to_ascii_lowercase();
                            egui::ScrollArea::vertical()
                                .max_height(240.0)
                                .show(ui, |ui| {
                                    if query.is_empty() {
                                        ui.label(
                                            egui::RichText::new("Recommended")
                                                .size(11.5)
                                                .color(SMOKE),
                                        );
                                        for &font in RECOMMENDED_FONTS {
                                            if self
                                                .installed_fonts
                                                .iter()
                                                .any(|f| f.eq_ignore_ascii_case(font))
                                            {
                                                let selected =
                                                    self.cfg.font.eq_ignore_ascii_case(font);
                                                if ui.selectable_label(selected, font).clicked() {
                                                    self.cfg.font = font.to_owned();
                                                    changed = true;
                                                }
                                            }
                                        }
                                        ui.add_space(4.0);
                                        ui.separator();
                                        ui.label(
                                            egui::RichText::new("All installed fonts")
                                                .size(11.5)
                                                .color(SMOKE),
                                        );
                                    }
                                    let mut any = false;
                                    for font in &self.installed_fonts {
                                        if !query.is_empty()
                                            && !font.to_ascii_lowercase().contains(&query)
                                        {
                                            continue;
                                        }
                                        any = true;
                                        let selected = self.cfg.font.eq_ignore_ascii_case(font);
                                        if ui.selectable_label(selected, font).clicked() {
                                            self.cfg.font = font.clone();
                                            changed = true;
                                        }
                                    }
                                    if !any {
                                        ui.label(
                                            egui::RichText::new("No matching fonts")
                                                .color(SMOKE)
                                                .italics(),
                                        );
                                    }
                                });
                        });
                    ui.end_row();

                    ui.label("Text scale");
                    changed |= ui
                        .add(egui::Slider::new(&mut self.cfg.scale, 0.7..=1.6).suffix("x"))
                        .changed();
                    ui.end_row();

                    ui.label("Timing offset");
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.cfg.offset, -5.0..=5.0)
                                .step_by(0.1)
                                .suffix(" s"),
                        )
                        .changed();
                    ui.end_row();

                    if !self.monitors.is_empty() {
                        ui.label("Display monitor");
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .selectable_label(self.cfg.screen.is_empty(), "Primary")
                                .clicked()
                            {
                                self.cfg.screen.clear();
                                changed = true;
                            }
                            for m in &self.monitors {
                                if ui
                                    .selectable_label(self.cfg.screen == m.key, &m.label)
                                    .clicked()
                                {
                                    self.cfg.screen = m.key.clone();
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();
                    }
                });
        });

        ui.add_space(10.0);
        if matches!(
            self.cfg.mode,
            DisplayMode::Classic | DisplayMode::Typewriter
        ) {
            section_card(ui, "Position (Classic & Typewriter)", |ui| {
                changed |= self.position_editor.show(ui, &mut self.cfg);
            });
            ui.add_space(10.0);
        }

        section_card(ui, tr.edit_animations, |ui| {
            changed |= ui
                .checkbox(&mut self.cfg.stack, "Stacked hero typography in Edit mode")
                .changed();
            changed |= ui
                .checkbox(&mut self.cfg.tilt, "Perspective tilt in Edit mode")
                .changed();
            changed |= ui
                .checkbox(&mut self.cfg.particles, "Glowing particles on held notes")
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.cfg.beat,
                    "Audio beat detection (notch waveform & dots)",
                )
                .changed();
            ui.add_enabled_ui(self.cfg.beat, |ui| {
                changed |= ui
                    .checkbox(&mut self.cfg.beat_text, "Subtle text bounce on beat")
                    .changed();
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Held-note style");
                for (hs, label) in [
                    (HeldStyle::Kinetic, "Kinetic"),
                    (HeldStyle::Float, "Float"),
                    (HeldStyle::Glow, "Glow"),
                    (HeldStyle::Stretch, "Stretch"),
                    (HeldStyle::Shimmer, "Shimmer"),
                    (HeldStyle::Wave, "Wave"),
                    (HeldStyle::Off, "Off"),
                ] {
                    if ui
                        .selectable_label(self.cfg.held_style == hs, label)
                        .clicked()
                    {
                        self.cfg.held_style = hs;
                        changed = true;
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Title drop flash");
                for (td, label) in [
                    (TitleDropMode::Always, "Always"),
                    (TitleDropMode::Desktop, "Desktop only"),
                    (TitleDropMode::Never, "Never"),
                ] {
                    if ui
                        .selectable_label(self.cfg.title_drop == td, label)
                        .clicked()
                    {
                        self.cfg.title_drop = td;
                        changed = true;
                    }
                }
            });
        });

        if changed {
            self.mark_dirty();
        }
    }
}
