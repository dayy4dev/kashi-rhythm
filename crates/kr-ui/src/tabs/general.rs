use kr_core::config::{
    AnimationStyle, ColorMode, DisplayMode, HeldStyle, Position, RECOMMENDED_FONTS, TitleDropMode,
};

use crate::SettingsApp;
use crate::hotkeys_ui::render_hotkeys_card;
use crate::tabs::edit_template_card::render_edit_template_card;
use crate::tabs::visual_tiles::{display_mode_tiles, edit_template_tiles, interlude_style_tiles};
use crate::theme::{
    card_row, card_row_sep, card_row_stack, card_slider_row_f32, card_toggle_row, chip_button,
    color_row, group_card, group_card_pad, offset_value_editor, pill_tag, section_label,
    segmented_bar, text_muted, themed_slider_f32,
};

impl SettingsApp {
    pub fn render_general(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;
        self.render_presets_card(ui);

        ui.add_space(18.0);
        section_label(ui, "Display Mode", Some("Choose how lyrics flow on screen"));
        changed |= display_mode_tiles(ui, &mut self.cfg.mode);

        if self.cfg.mode == DisplayMode::Edit {
            ui.add_space(14.0);
            section_label(
                ui,
                "Edit Template",
                Some("Each template keeps its own text scale and options"),
            );
            changed |= edit_template_tiles(ui, &mut self.cfg.edit_template, self.cfg.paper_dark);
        }

        let is_tpl = self.cfg.active_edit_template().is_templated();

        if is_tpl {
            ui.add_space(14.0);
            section_label(
                ui,
                "Position (Edit Templates)",
                Some("Drag anchor to move, Shift disables snap"),
            );
            group_card(ui, |ui| {
                card_row_stack(ui, |ui| {
                    changed |= self.position_editor.show_point_only(ui, &mut self.cfg);
                });
                card_row_sep(ui);
                let bottom_hint = if self.cfg.edit_custom_pos {
                    "Reset anchor to enable automatic placement in the lower half."
                } else {
                    "Let automatic template placement use the lower half of the screen."
                };
                ui.add_enabled_ui(!self.cfg.edit_custom_pos, |ui| {
                    changed |= card_toggle_row(
                        ui,
                        &mut self.cfg.edit_allow_bottom,
                        "Allow bottom area",
                        Some(bottom_hint),
                    );
                });
            });
            changed |= render_edit_template_card(ui, &mut self.cfg);
        }

        ui.add_space(18.0);
        section_label(ui, tr.overlay_layout, None);
        group_card(ui, |ui| {
            if !is_tpl {
                card_row(ui, "Position", None, |ui| {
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
                if self.cfg.mode == DisplayMode::Edit {
                    card_row_sep(ui);
                    changed |= card_toggle_row(
                        ui,
                        &mut self.cfg.edit_allow_bottom,
                        "Allow bottom area",
                        Some("Let automatic Edit mode placement use the lower half of the screen."),
                    );
                }
                card_row_sep(ui);
            }

            let color_hint = is_tpl.then_some("Used by template accents, washi tape, and sublines");
            card_row(ui, "Color palette", color_hint, |ui| {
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
                    changed |= color_row(ui, &mut self.cfg.text_color);
                }
            });
            card_row_sep(ui);

            if !is_tpl {
                card_row(ui, "Animation style", None, |ui| {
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
                card_row_sep(ui);
            }

            let font_label = if is_tpl {
                "Subline font"
            } else {
                "Font family"
            };
            let font_hint = if is_tpl {
                "Used for romaji and translation in template mode"
            } else {
                "Recommended bold system faces"
            };
            card_row(ui, font_label, Some(font_hint), |ui| {
                let current_font = if self.cfg.font.trim().is_empty() {
                    "Segoe UI Variable Display"
                } else {
                    self.cfg.font.as_str()
                };
                egui::ComboBox::from_id_salt("installed_fonts_combo")
                    .selected_text(current_font)
                    .width(240.0)
                    .height(300.0)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show_ui(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.font_search)
                                .desired_width(ui.available_width())
                                .hint_text("Search installed fonts..."),
                        );
                        ui.add_space(4.0);
                        let query = self.font_search.trim().to_ascii_lowercase();
                        let mut picked: Option<String> = None;
                        egui::ScrollArea::vertical()
                            .max_height(240.0)
                            .show(ui, |ui| {
                                if query.is_empty() {
                                    ui.label(
                                        egui::RichText::new("Recommended")
                                            .size(11.0)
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
                                                picked = Some(font.to_owned());
                                            }
                                        }
                                    }
                                    ui.separator();
                                    ui.label(
                                        egui::RichText::new("All installed fonts")
                                            .size(11.0)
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
                                        picked = Some(font.clone());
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
                        if let Some(font) = picked {
                            self.cfg.font = font;
                            changed = true;
                            ui.close();
                        }
                    });
            });
            if !is_tpl {
                card_row_sep(ui);
                card_row(ui, "Font weight", None, |ui| {
                    changed |= segmented_bar(
                        ui,
                        &mut self.cfg.font_bold,
                        &[(false, "Regular"), (true, "Bold")],
                    );
                });
                card_row_sep(ui);
                changed |= card_slider_row_f32(
                    ui,
                    "gen_scale",
                    "Text scale",
                    None,
                    &mut self.cfg.scale,
                    0.4..=1.6,
                    None,
                    0.7,
                    |v| format!("{v:.2}x"),
                );
            }
            card_row_sep(ui);

            card_row(
                ui,
                "Timing offset",
                Some("+ shifts lyrics earlier, - delays lyrics"),
                |ui| {
                    ui.spacing_mut().slider_width = 138.0;
                    changed |= themed_slider_f32(ui, &mut self.cfg.offset, -5.0..=5.0, Some(0.05))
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
                },
            );

            if !self.monitors.is_empty() {
                card_row_sep(ui);
                card_row(ui, "Display monitor", None, |ui| {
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
                        let mut found_screen = self.cfg.screen.is_empty();
                        for m in &self.monitors {
                            let selected = self.cfg.screen == m.key;
                            if selected {
                                found_screen = true;
                            }
                            if chip_button(ui, &m.label, selected).clicked() {
                                self.cfg.screen = m.key.clone();
                                changed = true;
                            }
                        }
                        if !found_screen {
                            pill_tag(ui, "Disconnected");
                        }
                    }
                });
            }
        });

        if matches!(
            self.cfg.mode,
            DisplayMode::Classic | DisplayMode::Typewriter
        ) {
            ui.add_space(18.0);
            section_label(
                ui,
                "Position (Classic & Typewriter)",
                Some("Drag box to move, Shift disables snap"),
            );
            group_card_pad(ui, |ui| {
                changed |= self.position_editor.show(ui, &mut self.cfg);
            });
        }

        ui.add_space(18.0);
        let anim_section = if is_tpl {
            "Beat & Interlude"
        } else {
            tr.edit_animations
        };
        section_label(ui, anim_section, None);
        group_card(ui, |ui| {
            if !is_tpl {
                changed |= card_toggle_row(
                    ui,
                    &mut self.cfg.stack,
                    "Stacked hero typography in Edit mode",
                    Some("Emphasize the active line with layered vertical scale."),
                );
                card_row_sep(ui);
                changed |= card_toggle_row(
                    ui,
                    &mut self.cfg.tilt,
                    "Perspective tilt in Edit mode",
                    Some("Apply 2D perspective skew to left and right lines (center stays flat)."),
                );
                card_row_sep(ui);
                ui.add_enabled_ui(self.cfg.tilt, |ui| {
                    let mut pct = (self.cfg.tilt_strength * 100.0).round();
                    if card_slider_row_f32(
                        ui,
                        "gen_tilt_str",
                        "Tilt strength",
                        None,
                        &mut pct,
                        0.0..=200.0,
                        Some(5.0),
                        100.0,
                        |v| format!("{v:.0}%"),
                    ) {
                        self.cfg.tilt_strength = (pct / 100.0).clamp(0.0, 2.0);
                        changed = true;
                    }
                    card_row_sep(ui);
                    let mut rot_pct = (self.cfg.tilt_rotation * 100.0).round();
                    if card_slider_row_f32(
                        ui,
                        "gen_tilt_rot",
                        "Tilt rotation",
                        None,
                        &mut rot_pct,
                        0.0..=250.0,
                        Some(5.0),
                        100.0,
                        |v| format!("{v:.0}%"),
                    ) {
                        self.cfg.tilt_rotation = (rot_pct / 100.0).clamp(0.0, 2.5);
                        changed = true;
                    }
                });
                card_row_sep(ui);
                changed |= card_toggle_row(
                    ui,
                    &mut self.cfg.particles,
                    "Glowing particles on held notes",
                    Some("Emit soft ambient sparks during sustained vocals."),
                );
                card_row_sep(ui);
            }
            changed |= card_toggle_row(
                ui,
                &mut self.cfg.beat,
                "Audio beat detection",
                Some("React notch waveform and ambient dots to WASAPI beat energy."),
            );
            card_row_sep(ui);
            ui.add_enabled_ui(self.cfg.beat, |ui| {
                changed |= card_toggle_row(
                    ui,
                    &mut self.cfg.beat_text,
                    "Subtle text bounce on beat",
                    Some("Pulse lyric scale slightly on kick hits."),
                );
            });
            card_row_sep(ui);

            if !is_tpl {
                card_row(ui, "Held-note style", None, |ui| {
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
                card_row_sep(ui);
            }

            card_row_stack(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Interlude style")
                            .size(13.5)
                            .color(crate::theme::text_primary()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("Visual preview matches overlay renderer")
                                .size(11.5)
                                .color(text_muted()),
                        );
                    });
                });
                ui.add_space(10.0);
                changed |= interlude_style_tiles(ui, &mut self.cfg.interlude_style);
            });

            if !is_tpl {
                card_row_sep(ui);
                card_row(ui, "Title drop flash", None, |ui| {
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
            }
        });

        ui.add_space(18.0);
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
