use crate::SettingsApp;
use crate::theme::{color_row, section_card};

impl SettingsApp {
    pub fn render_text_fx(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;
        section_card(ui, tr.shadow_title, |ui| {
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(&mut self.cfg.shadow.enabled, "Enable text shadow")
                    .changed();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::outline_pill_button(ui, tr.reset).clicked() {
                        self.cfg.shadow = Default::default();
                        changed = true;
                    }
                });
            });
            ui.add_enabled_ui(self.cfg.shadow.enabled, |ui| {
                egui::Grid::new("grid_shadow")
                    .num_columns(2)
                    .spacing([18.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Opacity");
                        let mut pct = self.cfg.shadow.opacity * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix("%"))
                            .changed()
                        {
                            self.cfg.shadow.opacity = pct / 100.0;
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Blur");
                        changed |= ui
                            .add(egui::Slider::new(&mut self.cfg.shadow.blur, 0.0..=2.0))
                            .changed();
                        ui.end_row();

                        ui.label("Offset X");
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.shadow.offset_x, -16..=16)
                                    .suffix(" px"),
                            )
                            .changed();
                        ui.end_row();

                        ui.label("Offset Y");
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.shadow.offset_y, -16..=16)
                                    .suffix(" px"),
                            )
                            .changed();
                        ui.end_row();

                        ui.label("Color");
                        changed |= color_row(ui, &mut self.cfg.shadow.color);
                        ui.end_row();
                    });
            });
        });

        ui.add_space(10.0);
        section_card(ui, tr.glow_title, |ui| {
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(&mut self.cfg.glow.enabled, "Enable soft glow halo")
                    .changed();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::outline_pill_button(ui, tr.reset).clicked() {
                        self.cfg.glow = Default::default();
                        changed = true;
                    }
                });
            });
            ui.add_enabled_ui(self.cfg.glow.enabled, |ui| {
                egui::Grid::new("grid_glow")
                    .num_columns(2)
                    .spacing([18.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Intensity");
                        let mut pct = self.cfg.glow.intensity * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 0.0..=200.0).suffix("%"))
                            .changed()
                        {
                            self.cfg.glow.intensity = pct / 100.0;
                            changed = true;
                        }
                        ui.end_row();
                    });
            });
        });

        ui.add_space(10.0);
        section_card(ui, tr.outline_title, |ui| {
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(&mut self.cfg.outline.enabled, "Enable text outline")
                    .changed();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::outline_pill_button(ui, tr.reset).clicked() {
                        self.cfg.outline = Default::default();
                        changed = true;
                    }
                });
            });
            ui.add_enabled_ui(self.cfg.outline.enabled, |ui| {
                egui::Grid::new("grid_outline")
                    .num_columns(2)
                    .spacing([18.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Width");
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.outline.width, 0.5..=4.0)
                                    .suffix(" px"),
                            )
                            .changed();
                        ui.end_row();

                        ui.label("Color");
                        changed |= color_row(ui, &mut self.cfg.outline.color);
                        ui.end_row();
                    });
            });
        });

        if changed {
            self.mark_dirty();
        }
    }
}
