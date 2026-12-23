use crate::SettingsApp;
use crate::theme::{outline_pill_button, section_card};

impl SettingsApp {
    pub fn render_cover_card(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;
        let mut preview_clicked = false;
        section_card(ui, tr.cover_card_title, |ui| {
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(
                        &mut self.cfg.card.enabled,
                        "Enable top-center notch cover card",
                    )
                    .changed();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if outline_pill_button(ui, tr.reset).clicked() {
                        self.cfg.card = Default::default();
                        changed = true;
                    }
                });
            });
            ui.add_enabled_ui(self.cfg.card.enabled, |ui| {
                egui::Grid::new("grid_card")
                    .num_columns(2)
                    .spacing([18.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Frosted blur");
                        changed |= ui
                            .checkbox(&mut self.cfg.card.blur, "Blur album artwork behind card")
                            .changed();
                        ui.end_row();

                        ui.label("Blur radius");
                        changed |= ui
                            .add_enabled(
                                self.cfg.card.blur,
                                egui::Slider::new(&mut self.cfg.card.blur_radius, 0..=32)
                                    .suffix(" px"),
                            )
                            .changed();
                        ui.end_row();

                        ui.label("Card opacity");
                        let mut pct = self.cfg.card.opacity * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 35.0..=100.0).suffix("%"))
                            .changed()
                        {
                            self.cfg.card.opacity = pct / 100.0;
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Frost sheen");
                        let mut pct = self.cfg.card.frost * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 0.0..=40.0).suffix("%"))
                            .changed()
                        {
                            self.cfg.card.frost = pct / 100.0;
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Display duration");
                        changed |= ui
                            .add_enabled(
                                !self.cfg.card.always_show,
                                egui::Slider::new(&mut self.cfg.card.duration, 2.0..=15.0)
                                    .step_by(0.5)
                                    .suffix(" s"),
                            )
                            .changed();
                        ui.end_row();

                        ui.label("Visibility");
                        changed |= ui
                            .checkbox(
                                &mut self.cfg.card.always_show,
                                "Always show while music is active",
                            )
                            .changed();
                        ui.end_row();
                    });

                ui.add_space(12.0);
                if outline_pill_button(ui, "Preview Notch on Screen").clicked() {
                    preview_clicked = true;
                }
            });
        });

        if changed {
            self.mark_dirty();
        }
        if preview_clicked {
            self.trigger_preview();
        }
    }
}
