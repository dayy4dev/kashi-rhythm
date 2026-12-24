use kr_core::config::ColorMode;

use crate::SettingsApp;
use crate::theme::{
    CARD_RADIUS, border_subtle, color_row, form_row, ghost_button_sm, section_card,
    section_card_toggle, segmented_bar, slider_value_badge, text_primary,
};

impl SettingsApp {
    pub fn render_text_fx(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;

        let sample = self
            .now_playing
            .title
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Kashi Rhythm");
        let fx_tex = self.text_fx_preview.render(
            ui.ctx(),
            &self.cfg,
            sample,
            self.now_playing.cover_bytes.as_deref(),
            self.now_playing.cover_rev,
        );

        // Render via `kr_render::SoftwareRenderer` over a mid-tone stage so dark shadows, blur, glow, and outline stay clearly visible.
        egui::Frame::new()
            .fill(egui::Color32::from_rgb(0x48, 0x4D, 0x57))
            .stroke(egui::Stroke::new(1.0, border_subtle()))
            .corner_radius(CARD_RADIUS)
            .inner_margin(egui::Margin::symmetric(20, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(92.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("Live text FX preview")
                            .size(11.0)
                            .color(egui::Color32::from_rgb(0xE2, 0xE5, 0xEB)),
                    );
                    ui.add_space(8.0);
                    if let Some((tex, size)) = fx_tex {
                        let scale = (ui.available_width() / size.x).min(1.0);
                        ui.add(egui::Image::new((tex.id(), size * scale)));
                    }
                });
            });

        ui.add_space(14.0);
        section_card(ui, "Text Color", |ui| {
            form_row(ui, "Color mode", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    changed |= segmented_bar(
                        ui,
                        &mut self.cfg.color,
                        &[
                            (ColorMode::Album, "Album colors"),
                            (ColorMode::White, "White"),
                            (ColorMode::Custom, "Custom"),
                        ],
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ghost_button_sm(ui, tr.reset).clicked() {
                            self.confirm_action = Some(crate::ConfirmAction::ResetTextColor);
                        }
                    });
                });
            });
            if self.cfg.color == ColorMode::Custom {
                ui.add_space(8.0);
                form_row(ui, "Custom color", |ui| {
                    changed |= color_row(ui, &mut self.cfg.text_color);
                });
            }
            let _ = text_primary();
        });

        ui.add_space(14.0);
        let (toggled, reset) = section_card_toggle(
            ui,
            tr.shadow_title,
            &mut self.cfg.shadow.enabled,
            tr.reset,
            |ui| {
                form_row(ui, "Opacity", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            (ui.available_width() - 80.0).clamp(160.0, 380.0);
                        let mut pct = self.cfg.shadow.opacity * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 0.0..=100.0).show_value(false))
                            .changed()
                        {
                            self.cfg.shadow.opacity = pct / 100.0;
                            changed = true;
                        }
                        slider_value_badge(ui, &format!("{pct:.0}%"));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Blur", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            (ui.available_width() - 80.0).clamp(160.0, 380.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.shadow.blur, 0.0..=2.0)
                                    .show_value(false),
                            )
                            .changed();
                        slider_value_badge(ui, &format!("{:.2}", self.cfg.shadow.blur));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Offset X", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            (ui.available_width() - 80.0).clamp(160.0, 380.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.shadow.offset_x, -16..=16)
                                    .show_value(false),
                            )
                            .changed();
                        slider_value_badge(ui, &format!("{} px", self.cfg.shadow.offset_x));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Offset Y", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            (ui.available_width() - 80.0).clamp(160.0, 380.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.shadow.offset_y, -16..=16)
                                    .show_value(false),
                            )
                            .changed();
                        slider_value_badge(ui, &format!("{} px", self.cfg.shadow.offset_y));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Color", |ui| {
                    changed |= color_row(ui, &mut self.cfg.shadow.color);
                });
            },
        );
        changed |= toggled;
        if reset {
            self.confirm_action = Some(crate::ConfirmAction::ResetShadow);
        }

        ui.add_space(14.0);
        let (toggled, reset) = section_card_toggle(
            ui,
            tr.glow_title,
            &mut self.cfg.glow.enabled,
            tr.reset,
            |ui| {
                form_row(ui, "Intensity", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            (ui.available_width() - 80.0).clamp(160.0, 380.0);
                        let mut pct = self.cfg.glow.intensity * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 0.0..=200.0).show_value(false))
                            .changed()
                        {
                            self.cfg.glow.intensity = pct / 100.0;
                            changed = true;
                        }
                        slider_value_badge(ui, &format!("{pct:.0}%"));
                    });
                });
            },
        );
        changed |= toggled;
        if reset {
            self.confirm_action = Some(crate::ConfirmAction::ResetGlow);
        }

        ui.add_space(14.0);
        let (toggled, reset) = section_card_toggle(
            ui,
            tr.outline_title,
            &mut self.cfg.outline.enabled,
            tr.reset,
            |ui| {
                form_row(ui, "Width", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            (ui.available_width() - 80.0).clamp(160.0, 380.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.outline.width, 0.5..=4.0)
                                    .show_value(false),
                            )
                            .changed();
                        slider_value_badge(ui, &format!("{:.2} px", self.cfg.outline.width));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Color", |ui| {
                    changed |= color_row(ui, &mut self.cfg.outline.color);
                });
            },
        );
        changed |= toggled;
        if reset {
            self.confirm_action = Some(crate::ConfirmAction::ResetOutline);
        }

        ui.add_space(14.0);
        let (toggled, reset) = section_card_toggle(
            ui,
            "Text Depth (3D)",
            &mut self.cfg.depth.enabled,
            tr.reset,
            |ui| {
                form_row(ui, "Layers", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            (ui.available_width() - 80.0).clamp(160.0, 380.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.depth.layers, 1..=8)
                                    .show_value(false),
                            )
                            .changed();
                        slider_value_badge(ui, &format!("{} px", self.cfg.depth.layers));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Step X", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            (ui.available_width() - 80.0).clamp(160.0, 380.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.depth.offset_x, -4..=4)
                                    .show_value(false),
                            )
                            .changed();
                        slider_value_badge(ui, &format!("{} px", self.cfg.depth.offset_x));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Step Y", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            (ui.available_width() - 80.0).clamp(160.0, 380.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.depth.offset_y, -4..=4)
                                    .show_value(false),
                            )
                            .changed();
                        slider_value_badge(ui, &format!("{} px", self.cfg.depth.offset_y));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, "Color", |ui| {
                    changed |= color_row(ui, &mut self.cfg.depth.color);
                });
            },
        );
        changed |= toggled;
        if reset {
            self.confirm_action = Some(crate::ConfirmAction::ResetDepth);
        }

        if changed {
            self.mark_dirty();
        }
    }
}
