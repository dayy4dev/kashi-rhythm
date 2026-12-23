use crate::SettingsApp;
use crate::theme::{
    BORDER_SUBTLE, PILL_RADIUS, SURFACE_STRONG, TEXT_MUTED, TEXT_PRIMARY, divider, form_row,
    ghost_button, preview_stage_frame, section_card_toggle, slider_value_badge, toggle_row,
};

impl SettingsApp {
    pub fn render_cover_card(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;
        let mut preview_clicked = false;

        preview_stage_frame(ui, 112.0, |ui| {
            ui.label(
                egui::RichText::new("DYNAMIC ISLAND NOTCH PREVIEW")
                    .size(10.5)
                    .color(TEXT_MUTED),
            );
            ui.add_space(12.0);
            let card_alpha = (self.cfg.card.opacity * 255.0).round().clamp(60.0, 255.0) as u8;
            let notch_bg = egui::Color32::from_rgba_unmultiplied(24, 24, 28, card_alpha);
            egui::Frame::new()
                .fill(notch_bg)
                .stroke(egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 30),
                ))
                .corner_radius(PILL_RADIUS)
                .inner_margin(egui::Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.set_min_width(270.0);
                    ui.horizontal(|ui| {
                        let (art_rect, _) =
                            ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                        ui.painter().rect_filled(art_rect, 7.0, SURFACE_STRONG);
                        ui.painter().rect_stroke(
                            art_rect,
                            7.0,
                            egui::Stroke::new(1.0, BORDER_SUBTLE),
                            egui::StrokeKind::Inside,
                        );
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                egui::RichText::new("Track Title")
                                    .size(12.5)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.label(egui::RichText::new("Artist").size(11.0).color(TEXT_MUTED));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (wave_rect, _) = ui
                                .allocate_exact_size(egui::vec2(20.0, 16.0), egui::Sense::hover());
                            let heights = [5.0, 10.0, 14.0, 7.0];
                            for (i, h) in heights.iter().enumerate() {
                                let x = wave_rect.left() + i as f32 * 5.0;
                                let bar = egui::Rect::from_center_size(
                                    egui::pos2(x + 1.25, wave_rect.center().y),
                                    egui::vec2(2.5, *h),
                                );
                                ui.painter().rect_filled(bar, 1.2, TEXT_PRIMARY);
                            }
                        });
                    });
                });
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

                form_row(ui, "Blur radius", |ui| {
                    ui.add_enabled_ui(self.cfg.card.blur, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().slider_width = 210.0;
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
                        ui.spacing_mut().slider_width = 210.0;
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
                        ui.spacing_mut().slider_width = 210.0;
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
                            ui.spacing_mut().slider_width = 210.0;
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
            self.cfg.card = Default::default();
            changed = true;
        }

        if changed {
            self.mark_dirty();
        }
        if preview_clicked {
            self.trigger_preview();
        }
    }
}
