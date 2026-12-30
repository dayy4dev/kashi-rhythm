use kr_core::config::TranslationTarget;

use crate::SettingsApp;
use crate::theme::{
    StageGradKind, bold_text, border_hover, card_row, card_row_sep, card_row_stack,
    card_slider_row_f32, card_slider_row_i32, card_toggle_header, chip_button, color_row,
    ghost_button_sm, group_card, paint_stage_gradient, section_label, text_muted, toggle_switch,
};

const APP_LANGS: &[(&str, &str)] = &[
    ("en", "English (en)"),
    ("id", "Bahasa Indonesia (id)"),
    ("fr", "Français (fr)"),
    ("es", "Español (es)"),
    ("zh", "中文 (zh)"),
    ("ru", "Русский (ru)"),
    ("ja", "日本語 (ja)"),
];

fn app_lang_label(code: &str) -> &'static str {
    APP_LANGS
        .iter()
        .find(|&&(c, _)| c == code)
        .map(|&(_, label)| label)
        .unwrap_or("English (en)")
}

fn translation_label(target: TranslationTarget) -> &'static str {
    match target {
        TranslationTarget::Auto => "Follow app language (auto)",
        TranslationTarget::Indonesian => "Bahasa Indonesia (id)",
        TranslationTarget::English => "English (en)",
        TranslationTarget::Korean => "한국어 (ko)",
        TranslationTarget::Japanese => "日本語 (ja)",
        TranslationTarget::SimplifiedChinese => "中文 (zh-CN)",
        TranslationTarget::French => "Français (fr)",
        TranslationTarget::Spanish => "Español (es)",
        TranslationTarget::Russian => "Русский (ru)",
    }
}

impl SettingsApp {
    pub fn render_language(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;

        group_card(ui, |ui| {
            card_row(ui, tr.app_language, None, |ui| {
                egui::ComboBox::from_id_salt("app_lang_combo")
                    .selected_text(app_lang_label(&self.cfg.lang))
                    .width(210.0)
                    .show_ui(ui, |ui| {
                        for &(code, label) in APP_LANGS {
                            if ui.selectable_label(self.cfg.lang == code, label).clicked() {
                                self.cfg.lang = code.to_owned();
                                changed = true;
                            }
                        }
                    });
            });
        });

        ui.add_space(18.0);
        section_label(ui, tr.romanization_title, None);
        group_card(ui, |ui| {
            let mut reset_rom = false;
            card_row(
                ui,
                tr.romanization_toggle,
                Some("IPADIC (Japanese) and ko-dic (Korean)"),
                |ui| {
                    if chip_button(ui, tr.romaji_japanese, self.cfg.romaji.japanese).clicked() {
                        self.cfg.romaji.japanese = !self.cfg.romaji.japanese;
                        changed = true;
                    }
                    if chip_button(ui, tr.romaji_korean, self.cfg.romaji.korean).clicked() {
                        self.cfg.romaji.korean = !self.cfg.romaji.korean;
                        changed = true;
                    }
                    if ghost_button_sm(ui, tr.reset).clicked() {
                        reset_rom = true;
                    }
                    if toggle_switch(ui, &mut self.cfg.romaji.enabled, false).changed() {
                        changed = true;
                    }
                },
            );
            if reset_rom {
                self.confirm_action = Some(crate::ConfirmAction::ResetRomanization);
            }
            card_row_sep(ui);

            ui.add_enabled_ui(self.cfg.romaji.enabled, |ui| {
                card_row_stack(ui, |ui| {
                    if !self.cfg.romaji.japanese && !self.cfg.romaji.korean {
                        ui.label(
                            egui::RichText::new(tr.romaji_hint)
                                .color(text_muted())
                                .size(11.5)
                                .italics(),
                        );
                        ui.add_space(6.0);
                    }
                    let rom = &self.cfg.romaji;
                    let preview_alpha = (rom.opacity * 255.0).round().clamp(0.0, 255.0) as u8;
                    let preview_color = egui::Color32::from_rgba_unmultiplied(
                        rom.color.r,
                        rom.color.g,
                        rom.color.b,
                        preview_alpha,
                    );
                    let lum = 0.2126 * (rom.color.r as f32 / 255.0)
                        + 0.7152 * (rom.color.g as f32 / 255.0)
                        + 0.0722 * (rom.color.b as f32 / 255.0);
                    let dark_text = lum < 0.32;
                    let (grad_kind, main_fg) = if dark_text {
                        (
                            StageGradKind::HeroLight,
                            egui::Color32::from_rgb(0x16, 0x16, 0x1A),
                        )
                    } else {
                        (
                            StageGradKind::HeroDark,
                            egui::Color32::from_rgb(0xF5, 0xF5, 0xF8),
                        )
                    };
                    let grad_h_id = egui::Id::unique("kr_romaji_grad_h");
                    let prev_grad_h = ui
                        .ctx()
                        .data(|d| d.get_temp::<f32>(grad_h_id))
                        .unwrap_or(76.0);
                    egui::Frame::new()
                        .corner_radius(10.0)
                        .inner_margin(egui::Margin::symmetric(20, 15))
                        .show(ui, |ui| {
                            let inner_w = ui.available_width().max(120.0);
                            ui.set_width(inner_w);
                            let full_rect = egui::Rect::from_min_size(
                                ui.cursor().min - egui::vec2(20.0, 15.0),
                                egui::vec2(inner_w + 40.0, prev_grad_h),
                            );
                            paint_stage_gradient(ui, full_rect, 10.0, grad_kind);
                            ui.painter().rect_stroke(
                                full_rect,
                                10.0,
                                egui::Stroke::new(1.0, border_hover()),
                                egui::StrokeKind::Inside,
                            );
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(34.0, 10.0);
                                if rom.japanese {
                                    ui.vertical(|ui| {
                                        ui.label(bold_text("君の名は", 20.0, main_fg));
                                        ui.add_space(rom.gap.max(0) as f32 * 0.5);
                                        let mut rt = egui::RichText::new("kimi no na wa")
                                            .size((20.0 * rom.scale).max(9.0))
                                            .color(preview_color);
                                        if rom.italic {
                                            rt = rt.italics();
                                        }
                                        ui.label(rt);
                                    });
                                }
                                if rom.korean {
                                    ui.vertical(|ui| {
                                        ui.label(bold_text("사랑해요", 20.0, main_fg));
                                        ui.add_space(rom.gap.max(0) as f32 * 0.5);
                                        let mut rt = egui::RichText::new("saranghaeyo")
                                            .size((20.0 * rom.scale).max(9.0))
                                            .color(preview_color);
                                        if rom.italic {
                                            rt = rt.italics();
                                        }
                                        ui.label(rt);
                                    });
                                }
                                if !rom.japanese && !rom.korean {
                                    ui.label(
                                        egui::RichText::new("-").size(12.5).color(text_muted()),
                                    );
                                }
                            });
                            let actual_h = ui.min_rect().height() + 30.0;
                            if (actual_h - prev_grad_h).abs() > 1.0 {
                                ui.ctx().data_mut(|d| d.insert_temp(grad_h_id, actual_h));
                                ui.ctx().request_repaint();
                            }
                        });
                });
                card_row_sep(ui);

                let mut pct = self.cfg.romaji.scale * 100.0;
                if card_slider_row_f32(
                    ui,
                    "romaji_scale",
                    tr.scale,
                    None,
                    &mut pct,
                    20.0..=60.0,
                    None,
                    32.0,
                    |v| format!("{v:.0}%"),
                ) {
                    self.cfg.romaji.scale = pct / 100.0;
                    changed = true;
                }
                card_row_sep(ui);
                changed |= card_slider_row_i32(
                    ui,
                    "romaji_gap",
                    tr.vertical_gap,
                    None,
                    &mut self.cfg.romaji.gap,
                    -6..=16,
                    1,
                    |v| format!("{v} px"),
                );
                card_row_sep(ui);
                let mut op_pct = self.cfg.romaji.opacity * 100.0;
                if card_slider_row_f32(
                    ui,
                    "romaji_opacity",
                    tr.opacity,
                    None,
                    &mut op_pct,
                    20.0..=100.0,
                    None,
                    80.0,
                    |v| format!("{v:.0}%"),
                ) {
                    self.cfg.romaji.opacity = op_pct / 100.0;
                    changed = true;
                }
                card_row_sep(ui);
                card_row(ui, tr.style, None, |ui| {
                    if chip_button(ui, tr.bold, self.cfg.romaji.bold).clicked() {
                        self.cfg.romaji.bold = !self.cfg.romaji.bold;
                        changed = true;
                    }
                    if chip_button(ui, tr.italic, self.cfg.romaji.italic).clicked() {
                        self.cfg.romaji.italic = !self.cfg.romaji.italic;
                        changed = true;
                    }
                    if chip_button(ui, tr.shadow, self.cfg.romaji.shadow).clicked() {
                        self.cfg.romaji.shadow = !self.cfg.romaji.shadow;
                        changed = true;
                    }
                    if chip_button(ui, tr.outline_title, self.cfg.romaji.outline).clicked() {
                        self.cfg.romaji.outline = !self.cfg.romaji.outline;
                        changed = true;
                    }
                });
                if self.cfg.romaji.outline {
                    card_row_sep(ui);
                    changed |= card_slider_row_f32(
                        ui,
                        "romaji_outline_w",
                        "Outline width",
                        None,
                        &mut self.cfg.romaji.outline_width,
                        0.5..=4.0,
                        Some(0.25),
                        1.5,
                        |v| format!("{v:.2} px"),
                    );
                    card_row_sep(ui);
                    card_row(ui, "Outline color", None, |ui| {
                        changed |= color_row(ui, &mut self.cfg.romaji.outline_color);
                    });
                }
                card_row_sep(ui);
                card_row(ui, tr.color, None, |ui| {
                    changed |= color_row(ui, &mut self.cfg.romaji.color);
                });
            });
        });

        ui.add_space(18.0);
        section_label(ui, tr.translation_title, None);
        group_card(ui, |ui| {
            let (tog, rst) = card_toggle_header(
                ui,
                tr.translation_toggle,
                Some("Target language, styling, and rendering engine"),
                &mut self.cfg.translation.enabled,
                tr.reset,
            );
            changed |= tog;
            if rst {
                self.confirm_action = Some(crate::ConfirmAction::ResetTranslation);
            }
            card_row_sep(ui);

            ui.add_enabled_ui(self.cfg.translation.enabled, |ui| {
                card_row(ui, tr.target_language, None, |ui| {
                    let current_label = translation_label(self.cfg.translation.target);
                    egui::ComboBox::from_id_salt("tr_lang_combo")
                        .selected_text(current_label)
                        .width(210.0)
                        .show_ui(ui, |ui| {
                            for target in [
                                TranslationTarget::Auto,
                                TranslationTarget::Indonesian,
                                TranslationTarget::English,
                                TranslationTarget::Korean,
                                TranslationTarget::Japanese,
                                TranslationTarget::SimplifiedChinese,
                                TranslationTarget::French,
                                TranslationTarget::Spanish,
                                TranslationTarget::Russian,
                            ] {
                                if ui
                                    .selectable_value(
                                        &mut self.cfg.translation.target,
                                        target,
                                        translation_label(target),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                });
                card_row_sep(ui);

                let mut pct = self.cfg.translation.scale * 100.0;
                if card_slider_row_f32(
                    ui,
                    "tr_scale",
                    tr.scale,
                    None,
                    &mut pct,
                    15.0..=80.0,
                    None,
                    50.0,
                    |v| format!("{v:.0}%"),
                ) {
                    self.cfg.translation.scale = pct / 100.0;
                    changed = true;
                }
                card_row_sep(ui);
                changed |= card_slider_row_i32(
                    ui,
                    "tr_gap",
                    tr.vertical_gap,
                    None,
                    &mut self.cfg.translation.gap,
                    -4..=24,
                    2,
                    |v| format!("{v} px"),
                );
                card_row_sep(ui);
                let mut op_pct = self.cfg.translation.opacity * 100.0;
                if card_slider_row_f32(
                    ui,
                    "tr_opacity",
                    tr.opacity,
                    None,
                    &mut op_pct,
                    20.0..=100.0,
                    None,
                    82.0,
                    |v| format!("{v:.0}%"),
                ) {
                    self.cfg.translation.opacity = op_pct / 100.0;
                    changed = true;
                }
                card_row_sep(ui);
                card_row(ui, tr.style, None, |ui| {
                    if chip_button(ui, tr.bold, self.cfg.translation.bold).clicked() {
                        self.cfg.translation.bold = !self.cfg.translation.bold;
                        changed = true;
                    }
                    if chip_button(ui, tr.italic, self.cfg.translation.italic).clicked() {
                        self.cfg.translation.italic = !self.cfg.translation.italic;
                        changed = true;
                    }
                    if chip_button(ui, tr.shadow, self.cfg.translation.shadow).clicked() {
                        self.cfg.translation.shadow = !self.cfg.translation.shadow;
                        changed = true;
                    }
                    if chip_button(ui, tr.outline_title, self.cfg.translation.outline).clicked() {
                        self.cfg.translation.outline = !self.cfg.translation.outline;
                        changed = true;
                    }
                });
                if self.cfg.translation.outline {
                    card_row_sep(ui);
                    changed |= card_slider_row_f32(
                        ui,
                        "tr_outline_w",
                        "Outline width",
                        None,
                        &mut self.cfg.translation.outline_width,
                        0.5..=4.0,
                        Some(0.25),
                        1.5,
                        |v| format!("{v:.2} px"),
                    );
                    card_row_sep(ui);
                    card_row(ui, "Outline color", None, |ui| {
                        changed |= color_row(ui, &mut self.cfg.translation.outline_color);
                    });
                }
                card_row_sep(ui);
                card_row(ui, tr.color, None, |ui| {
                    changed |= color_row(ui, &mut self.cfg.translation.color);
                });
                let resolved_target = self
                    .cfg
                    .translation
                    .target
                    .resolve(&self.cfg.lang)
                    .to_owned();
                card_row_sep(ui);
                card_row_stack(ui, |ui| {
                    changed |=
                        self.tr_llm_ui
                            .render(ui, &mut self.cfg.translation, &resolved_target);
                });
            });
        });

        if changed {
            self.mark_dirty();
        }
    }
}
