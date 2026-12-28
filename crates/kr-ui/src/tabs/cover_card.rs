use crate::SettingsApp;
use crate::theme::{
    divider, form_row, ghost_button, preview_stage_frame, section_card_toggle, slider_value_badge,
    toggle_row,
};

impl SettingsApp {
    pub fn render_cover_card(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;
        let mut preview_clicked = false;

        let title = self
            .now_playing
            .title
            .as_deref()
            .unwrap_or("Nothing playing");
        let artist = self
            .now_playing
            .artist
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("Play music to preview real track");

        // Render the exact real Dynamic Island Notch via `kr_render::SoftwareRenderer`.
        let notch_frame = self.notch_preview.render(
            ui.ctx(),
            &self.cfg,
            title,
            artist,
            self.now_playing.cover_bytes.as_deref(),
            self.now_playing.cover_rev,
            self.now_playing.position_secs,
            self.now_playing.duration_secs.max(1.0),
            self.now_playing.playing,
        );
        if self.now_playing.playing {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(80));
        }

        preview_stage_frame(ui, 138.0, |ui| {
            ui.label(
                egui::RichText::new("Live notch preview")
                    .size(11.0)
                    .color(egui::Color32::from_rgb(0xA8, 0xA8, 0xB0)),
            );
            ui.add_space(6.0);
            if let Some((tex, size)) = notch_frame {
                let scale = (ui.available_width() / size.x).min(1.0);
                ui.add(egui::Image::new((tex.id(), size * scale)));
            }
        });

        ui.add_space(14.0);
        let (toggled, reset) = section_card_toggle(
            ui,
            tr.cover_card_title,
            &mut self.cfg.card.enabled,
            tr.reset,
            |ui| {
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.card.blur,
                    "Frosted blur",
                    Some("Blur album artwork behind the notch card."),
                );
                ui.add_space(10.0);
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.card.always_show,
                    "Always show while music is active",
                    Some("Keep the notch card pinned instead of auto-hiding."),
                );

                divider(ui);

                form_row(ui, "Notch scale", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            crate::theme::responsive_slider_width(ui, 76.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.card.scale, 0.6..=1.6)
                                    .step_by(0.05)
                                    .show_value(false),
                            )
                            .changed();
                        slider_value_badge(ui, &format!("{:.2}x", self.cfg.card.scale));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Blur radius", |ui| {
                    ui.add_enabled_ui(self.cfg.card.blur, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().slider_width =
                                crate::theme::responsive_slider_width(ui, 76.0);
                            changed |= ui
                                .add(
                                    egui::Slider::new(&mut self.cfg.card.blur_radius, 0..=32)
                                        .show_value(false),
                                )
                                .changed();
                            slider_value_badge(ui, &format!("{} px", self.cfg.card.blur_radius));
                        });
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Card opacity", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            crate::theme::responsive_slider_width(ui, 76.0);
                        let mut pct = self.cfg.card.opacity * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 35.0..=100.0).show_value(false))
                            .changed()
                        {
                            self.cfg.card.opacity = pct / 100.0;
                            changed = true;
                        }
                        slider_value_badge(ui, &format!("{pct:.0}%"));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Frost sheen", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            crate::theme::responsive_slider_width(ui, 76.0);
                        let mut pct = self.cfg.card.frost * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 0.0..=40.0).show_value(false))
                            .changed()
                        {
                            self.cfg.card.frost = pct / 100.0;
                            changed = true;
                        }
                        slider_value_badge(ui, &format!("{pct:.0}%"));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Display duration", |ui| {
                    ui.add_enabled_ui(!self.cfg.card.always_show, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().slider_width =
                                crate::theme::responsive_slider_width(ui, 76.0);
                            changed |= ui
                                .add(
                                    egui::Slider::new(&mut self.cfg.card.duration, 2.0..=15.0)
                                        .step_by(0.5)
                                        .show_value(false),
                                )
                                .changed();
                            slider_value_badge(ui, &format!("{:.1} s", self.cfg.card.duration));
                        });
                    });
                });

                ui.add_space(14.0);
                if ghost_button(ui, "Preview Notch on Screen").clicked() {
                    preview_clicked = true;
                }
            },
        );
        changed |= toggled;
        if reset {
            self.confirm_action = Some(crate::ConfirmAction::ResetCoverCard);
        }

        if changed {
            self.mark_dirty();
        }
        if preview_clicked {
            self.trigger_preview();
        }
    }
}
