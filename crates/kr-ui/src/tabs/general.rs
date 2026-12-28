use kr_core::config::{
    AnimationStyle, ColorMode, DisplayMode, HeldStyle, InterludeStyle, Position, RECOMMENDED_FONTS,
    TitleDropMode,
};

use crate::SettingsApp;
use crate::hotkeys_ui::render_hotkeys_card;
use crate::theme::{
    chip_button, divider, form_row, offset_value_editor, pill_tag, section_card, segmented_bar,
    slider_value_badge, text_muted, toggle_row,
};

impl SettingsApp {
    pub fn render_general(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;
        self.render_presets_card(ui);

        ui.add_space(14.0);
        section_card(ui, tr.overlay_layout, |ui| {
            form_row(ui, "Display mode", |ui| {
                changed |= segmented_bar(
                    ui,
                    &mut self.cfg.mode,
                    &[
                        (DisplayMode::Classic, "Classic"),
                        (DisplayMode::Edit, "Edit"),
                        (DisplayMode::Typewriter, "Typewriter"),
                    ],
                );
            });
            ui.add_space(8.0);

            form_row(ui, "Position", |ui| {
                changed |= segmented_bar(
                    ui,
                    &mut self.cfg.position,
                    &[
                        (Position::Left, "Left"),
                        (Position::Center, "Center"),
                        (Position::Right, "Right"),
                    ],
                );
            });
            ui.add_space(8.0);

            form_row(ui, "Color palette", |ui| {
                changed |= segmented_bar(
                    ui,
                    &mut self.cfg.color,
                    &[
                        (ColorMode::Album, "Album colors"),
                        (ColorMode::White, "White"),
                        (ColorMode::Custom, "Custom"),
                    ],
                );
                if self.cfg.color == ColorMode::Custom {
                    ui.add_space(6.0);
                    changed |= crate::theme::color_row(ui, &mut self.cfg.text_color);
                }
            });
            ui.add_space(8.0);

            form_row(ui, "Animation style", |ui| {
                changed |= segmented_bar(
                    ui,
                    &mut self.cfg.style,
                    &[
                        (AnimationStyle::Kinetic, "Kinetic"),
                        (AnimationStyle::Karaoke, "Karaoke"),
                        (AnimationStyle::Simple, "Simple"),
                    ],
                );
            });
            ui.add_space(8.0);

            form_row(ui, "Font family", |ui| {
                let current_font = if self.cfg.font.trim().is_empty() {
                    "Segoe UI Variable Display"
                } else {
                    self.cfg.font.as_str()
                };
                let font_w = ui.available_width().clamp(140.0, 260.0);
                egui::ComboBox::from_id_salt("installed_fonts_combo")
                    .selected_text(current_font)
                    .width(font_w)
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
                                            .color(text_muted()),
                                    );
                                    for &font in RECOMMENDED_FONTS {
                                        if self
                                            .installed_fonts
                                            .iter()
                                            .any(|f| f.eq_ignore_ascii_case(font))
                                        {
                                            let selected = self.cfg.font.eq_ignore_ascii_case(font);
                                            if ui.selectable_label(selected, font).clicked() {
                                                self.cfg.font = font.to_owned();
                                                changed = true;
                                            }
                                        }
                                    }
                                    divider(ui);
                                    ui.label(
                                        egui::RichText::new("All installed fonts")
                                            .size(11.5)
                                            .color(text_muted()),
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
                                            .color(text_muted())
                                            .italics(),
                                    );
                                }
                            });
                    });
            });
            ui.add_space(8.0);

            form_row(ui, "Text scale", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width = crate::theme::responsive_slider_width(ui, 76.0);
                    changed |= ui
                        .add(egui::Slider::new(&mut self.cfg.scale, 0.7..=1.6).show_value(false))
                        .changed();
                    slider_value_badge(ui, &format!("{:.2}x", self.cfg.scale));
                });
            });
            ui.add_space(8.0);

            form_row(ui, "Timing offset", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width =
                        crate::theme::responsive_slider_width(ui, 154.0);
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.cfg.offset, -5.0..=5.0)
                                .step_by(0.05)
                                .show_value(false),
                        )
                        .changed();
                    let (ed_changed, _) = offset_value_editor(
                        ui,
                        "general_timing_offset",
                        &mut self.cfg.offset,
                        -5.0,
                        5.0,
                        2,
                    );
                    changed |= ed_changed;
                });
            });

            if !self.monitors.is_empty() {
                ui.add_space(8.0);
                form_row(ui, "Display monitor", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                        if self.monitors.len() == 1 && self.cfg.screen.is_empty() {
                            pill_tag(ui, "Primary");
                            ui.label(
                                egui::RichText::new(&self.monitors[0].label)
                                    .size(12.0)
                                    .color(text_muted()),
                            );
                        } else {
                            if chip_button(ui, "Primary", self.cfg.screen.is_empty()).clicked() {
                                self.cfg.screen.clear();
                                changed = true;
                            }
                            for m in &self.monitors {
                                if chip_button(ui, &m.label, self.cfg.screen == m.key).clicked() {
                                    self.cfg.screen = m.key.clone();
                                    changed = true;
                                }
                            }
                        }
                    });
                });
            }
        });

        ui.add_space(14.0);
        if matches!(
            self.cfg.mode,
            DisplayMode::Classic | DisplayMode::Typewriter
        ) {
            section_card(ui, "Position (Classic & Typewriter)", |ui| {
                changed |= self.position_editor.show(ui, &mut self.cfg);
            });
            ui.add_space(14.0);
        }

        section_card(ui, tr.edit_animations, |ui| {
            changed |= toggle_row(
                ui,
                &mut self.cfg.stack,
                "Stacked hero typography in Edit mode",
                Some("Emphasize the active line with layered vertical scale."),
            );
            ui.add_space(10.0);
            changed |= toggle_row(
                ui,
                &mut self.cfg.tilt,
                "Perspective tilt in Edit mode",
                Some("Apply 2D perspective skew to left and right lines (center stays flat)."),
            );
            ui.add_space(8.0);
            ui.add_enabled_ui(self.cfg.tilt, |ui| {
                form_row(ui, "Tilt strength", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            crate::theme::responsive_slider_width(ui, 76.0);
                        let mut pct = (self.cfg.tilt_strength * 100.0).round();
                        if ui
                            .add(
                                egui::Slider::new(&mut pct, 0.0..=200.0)
                                    .step_by(5.0)
                                    .show_value(false),
                            )
                            .changed()
                        {
                            self.cfg.tilt_strength = (pct / 100.0).clamp(0.0, 2.0);
                            changed = true;
                        }
                        slider_value_badge(ui, &format!("{:.0}%", self.cfg.tilt_strength * 100.0));
                    });
                });
            });
            ui.add_space(8.0);
            form_row(ui, "Tilt rotation", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width = crate::theme::responsive_slider_width(ui, 76.0);
                    let mut pct = (self.cfg.tilt_rotation * 100.0).round();
                    if ui
                        .add(
                            egui::Slider::new(&mut pct, 0.0..=250.0)
                                .step_by(5.0)
                                .show_value(false),
                        )
                        .changed()
                    {
                        self.cfg.tilt_rotation = (pct / 100.0).clamp(0.0, 2.5);
                        changed = true;
                    }
                    slider_value_badge(ui, &format!("{:.0}%", self.cfg.tilt_rotation * 100.0));
                });
            });
            ui.add_space(10.0);
            changed |= toggle_row(
                ui,
                &mut self.cfg.particles,
                "Glowing particles on held notes",
                Some("Emit soft ambient sparks during sustained vocals."),
            );
            ui.add_space(10.0);
            changed |= toggle_row(
                ui,
                &mut self.cfg.beat,
                "Audio beat detection",
                Some("React notch waveform and ambient dots to WASAPI beat energy."),
            );
            ui.add_space(10.0);
            ui.add_enabled_ui(self.cfg.beat, |ui| {
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.beat_text,
                    "Subtle text bounce on beat",
                    Some("Pulse lyric scale slightly on kick hits."),
                );
            });

            divider(ui);

            form_row(ui, "Held-note style", |ui| {
                changed |= segmented_bar(
                    ui,
                    &mut self.cfg.held_style,
                    &[
                        (HeldStyle::Kinetic, "Kinetic"),
                        (HeldStyle::Float, "Float"),
                        (HeldStyle::Glow, "Glow"),
                        (HeldStyle::Stretch, "Stretch"),
                        (HeldStyle::Shimmer, "Shimmer"),
                        (HeldStyle::Wave, "Wave"),
                        (HeldStyle::Off, "Off"),
                    ],
                );
            });
            ui.add_space(8.0);
            form_row(ui, "Interlude style", |ui| {
                changed |= segmented_bar(
                    ui,
                    &mut self.cfg.interlude_style,
                    &[
                        (InterludeStyle::Dots, "Dots"),
                        (InterludeStyle::CountdownRing, "Ring"),
                        (InterludeStyle::Waveform, "Wave"),
                        (InterludeStyle::Spectrum, "Spectrum"),
                        (InterludeStyle::Spark, "Spark"),
                    ],
                );
            });
            ui.add_space(8.0);
            form_row(ui, "Title drop flash", |ui| {
                changed |= segmented_bar(
                    ui,
                    &mut self.cfg.title_drop,
                    &[
                        (TitleDropMode::Always, "Always"),
                        (TitleDropMode::Desktop, "Desktop only"),
                        (TitleDropMode::Never, "Never"),
                    ],
                );
            });
        });

        ui.add_space(14.0);
        changed |= render_hotkeys_card(
            ui,
            &mut self.hotkeys_ui,
            &mut self.cfg.hotkeys,
            &self.data_dir,
        );

        if changed {
            self.mark_dirty();
        }
    }
}
