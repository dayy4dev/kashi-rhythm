use crate::SettingsApp;
use crate::theme::{
    TEXT_MUTED, color_row, form_row, preview_stage_frame, section_card_toggle, slider_value_badge,
};

impl SettingsApp {
    pub fn render_text_fx(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;

        // Live Text FX Preview stage matching the prototype.
        preview_stage_frame(ui, 108.0, |ui| {
            ui.label(
                egui::RichText::new("LIVE TEXT FX PREVIEW")
                    .size(10.5)
                    .color(TEXT_MUTED),
            );
            ui.add_space(10.0);
            let sample = "Sample lyric line";
            let font_id = egui::FontId::proportional(28.0);
            let galley = ui.painter().layout_no_wrap(
                sample.to_owned(),
                font_id.clone(),
                egui::Color32::WHITE,
            );
            let (rect, _) = ui
                .allocate_exact_size(galley.size() + egui::vec2(24.0, 12.0), egui::Sense::hover());
            let center = rect.center();
            let p = ui.painter();

            if self.cfg.glow.enabled && self.cfg.glow.intensity > 0.01 {
                let a = (self.cfg.glow.intensity * 32.0).round().clamp(4.0, 72.0) as u8;
                let glow_col = egui::Color32::from_rgba_unmultiplied(242, 211, 79, a);
                for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0), (0.0, 0.0)] {
                    p.text(
                        center + egui::vec2(dx, dy),
                        egui::Align2::CENTER_CENTER,
                        sample,
                        font_id.clone(),
                        glow_col,
                    );
                }
            }
            if self.cfg.shadow.enabled && self.cfg.shadow.opacity > 0.01 {
                let sc = self.cfg.shadow.color;
                let sa = (self.cfg.shadow.opacity * 255.0).round().clamp(0.0, 255.0) as u8;
                let s_col = egui::Color32::from_rgba_unmultiplied(sc.r, sc.g, sc.b, sa);
                p.text(
                    center
                        + egui::vec2(
                            self.cfg.shadow.offset_x as f32,
                            self.cfg.shadow.offset_y as f32,
                        ),
                    egui::Align2::CENTER_CENTER,
                    sample,
                    font_id.clone(),
                    s_col,
                );
            }
            if self.cfg.outline.enabled && self.cfg.outline.width > 0.05 {
                let oc = self.cfg.outline.color;
                let o_col = egui::Color32::from_rgb(oc.r, oc.g, oc.b);
                let w = self.cfg.outline.width.min(3.0);
                for (dx, dy) in [(-w, 0.0), (w, 0.0), (0.0, -w), (0.0, w)] {
                    p.text(
                        center + egui::vec2(dx, dy),
                        egui::Align2::CENTER_CENTER,
                        sample,
                        font_id.clone(),
                        o_col,
                    );
                }
            }
            p.text(
                center,
                egui::Align2::CENTER_CENTER,
                sample,
                font_id,
                egui::Color32::WHITE,
            );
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
                        ui.spacing_mut().slider_width = 210.0;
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
                        ui.spacing_mut().slider_width = 210.0;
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
                        ui.spacing_mut().slider_width = 210.0;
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
                        ui.spacing_mut().slider_width = 210.0;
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
            self.cfg.shadow = Default::default();
            changed = true;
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
                        ui.spacing_mut().slider_width = 210.0;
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
            self.cfg.glow = Default::default();
            changed = true;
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
                        ui.spacing_mut().slider_width = 210.0;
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
            self.cfg.outline = Default::default();
            changed = true;
        }

        if changed {
            self.mark_dirty();
        }
    }
}
