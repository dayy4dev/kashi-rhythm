use kr_core::config::TranslationTarget;

use crate::SettingsApp;
use crate::theme::{
    border_subtle, chip_button, color_row, form_row, section_card, section_card_toggle,
    slider_value_badge, text_muted,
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

        section_card(ui, tr.app_language, |ui| {
            form_row(ui, tr.default_language, |ui| {
                let lang_w = ui.available_width().clamp(140.0, 230.0);
                egui::ComboBox::from_id_salt("app_lang_combo")
                    .selected_text(app_lang_label(&self.cfg.lang))
                    .width(lang_w)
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

        ui.add_space(14.0);
        let mut rom_enabled = self.cfg.romaji.enabled;
        let (toggled, reset) = section_card_toggle(
            ui,
            tr.romanization_title,
            &mut rom_enabled,
            tr.reset,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    if chip_button(ui, tr.romaji_japanese, self.cfg.romaji.japanese).clicked() {
                        self.cfg.romaji.japanese = !self.cfg.romaji.japanese;
                        changed = true;
                    }
                    if chip_button(ui, tr.romaji_korean, self.cfg.romaji.korean).clicked() {
                        self.cfg.romaji.korean = !self.cfg.romaji.korean;
                        changed = true;
                    }
                });

                if !self.cfg.romaji.japanese && !self.cfg.romaji.korean {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(tr.romaji_hint)
                            .color(text_muted())
                            .size(12.0)
                            .italics(),
                    );
                }

                ui.add_space(12.0);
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
                let (stage_bg, main_fg) = if dark_text {
                    (
                        egui::Color32::from_rgb(0xE6, 0xE6, 0xE8),
                        egui::Color32::from_rgb(0x18, 0x18, 0x18),
                    )
                } else {
                    (
                        egui::Color32::from_rgb(0x1E, 0x1F, 0x24),
                        egui::Color32::from_rgb(0xED, 0xED, 0xED),
                    )
                };
                egui::Frame::new()
                    .fill(stage_bg)
                    .stroke(egui::Stroke::new(1.0, border_subtle()))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(18, 14))
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width() - 2.0).max(120.0));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(28.0, 10.0);
                            if rom.japanese {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new("君の名は")
                                            .size(19.0)
                                            .strong()
                                            .color(main_fg),
                                    );
                                    ui.add_space(rom.gap.max(0) as f32 * 0.5);
                                    let mut rt = egui::RichText::new("kimi no na wa")
                                        .size((19.0 * rom.scale).max(9.0))
                                        .color(preview_color);
                                    if rom.italic {
                                        rt = rt.italics();
                                    }
                                    ui.label(rt);
                                });
                            }
                            if rom.korean {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new("사랑해요")
                                            .size(19.0)
                                            .strong()
                                            .color(main_fg),
                                    );
                                    ui.add_space(rom.gap.max(0) as f32 * 0.5);
                                    let mut rt = egui::RichText::new("saranghaeyo")
                                        .size((19.0 * rom.scale).max(9.0))
                                        .color(preview_color);
                                    if rom.italic {
                                        rt = rt.italics();
                                    }
                                    ui.label(rt);
                                });
                            }
                            if !rom.japanese && !rom.korean {
                                ui.label(egui::RichText::new("-").size(12.5).color(text_muted()));
                            }
                        });
                    });

                ui.add_space(14.0);
                form_row(ui, tr.scale, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            crate::theme::responsive_slider_width(ui, 76.0);
                        let mut pct = self.cfg.romaji.scale * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 20.0..=60.0).show_value(false))
                            .changed()
                        {
                            self.cfg.romaji.scale = pct / 100.0;
                            changed = true;
                        }
                        slider_value_badge(ui, &format!("{pct:.0}%"));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, tr.vertical_gap, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            crate::theme::responsive_slider_width(ui, 76.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.romaji.gap, -6..=16)
                                    .show_value(false),
                            )
                            .changed();
                        slider_value_badge(ui, &format!("{} px", self.cfg.romaji.gap));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, tr.opacity, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            crate::theme::responsive_slider_width(ui, 76.0);
                        let mut pct = self.cfg.romaji.opacity * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 20.0..=100.0).show_value(false))
                            .changed()
                        {
                            self.cfg.romaji.opacity = pct / 100.0;
                            changed = true;
                        }
                        slider_value_badge(ui, &format!("{pct:.0}%"));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, tr.style, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if chip_button(ui, tr.italic, self.cfg.romaji.italic).clicked() {
                            self.cfg.romaji.italic = !self.cfg.romaji.italic;
                            changed = true;
                        }
                        if chip_button(ui, tr.shadow, self.cfg.romaji.shadow).clicked() {
                            self.cfg.romaji.shadow = !self.cfg.romaji.shadow;
                            changed = true;
                        }
                    });
                });
                ui.add_space(8.0);
                form_row(ui, tr.color, |ui| {
                    changed |= color_row(ui, &mut self.cfg.romaji.color);
                });
            },
        );
        self.cfg.romaji.enabled = rom_enabled;
        changed |= toggled;
        if reset {
            self.confirm_action = Some(crate::ConfirmAction::ResetRomanization);
        }

        ui.add_space(14.0);
        let mut tr_enabled = self.cfg.translation.enabled;
        let (toggled, reset) =
            section_card_toggle(ui, tr.translation_title, &mut tr_enabled, tr.reset, |ui| {
                form_row(ui, tr.target_language, |ui| {
                    let current_label = translation_label(self.cfg.translation.target);
                    let tr_w = ui.available_width().clamp(140.0, 230.0);
                    egui::ComboBox::from_id_salt("tr_lang_combo")
                        .selected_text(current_label)
                        .width(tr_w)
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
                ui.add_space(8.0);
                form_row(ui, tr.scale, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            crate::theme::responsive_slider_width(ui, 76.0);
                        let mut pct = self.cfg.translation.scale * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 15.0..=80.0).show_value(false))
                            .changed()
                        {
                            self.cfg.translation.scale = pct / 100.0;
                            changed = true;
                        }
                        slider_value_badge(ui, &format!("{pct:.0}%"));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, tr.vertical_gap, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            crate::theme::responsive_slider_width(ui, 76.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.translation.gap, -4..=24)
                                    .show_value(false),
                            )
                            .changed();
                        slider_value_badge(ui, &format!("{} px", self.cfg.translation.gap));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, tr.opacity, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width =
                            crate::theme::responsive_slider_width(ui, 76.0);
                        let mut pct = self.cfg.translation.opacity * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 20.0..=100.0).show_value(false))
                            .changed()
                        {
                            self.cfg.translation.opacity = pct / 100.0;
                            changed = true;
                        }
                        slider_value_badge(ui, &format!("{pct:.0}%"));
                    });
                });
                ui.add_space(8.0);
                form_row(ui, tr.style, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if chip_button(ui, tr.italic, self.cfg.translation.italic).clicked() {
                            self.cfg.translation.italic = !self.cfg.translation.italic;
                            changed = true;
                        }
                        if chip_button(ui, tr.shadow, self.cfg.translation.shadow).clicked() {
                            self.cfg.translation.shadow = !self.cfg.translation.shadow;
                            changed = true;
                        }
                    });
                });
                ui.add_space(8.0);
                form_row(ui, tr.color, |ui| {
                    changed |= color_row(ui, &mut self.cfg.translation.color);
                });
                let resolved_target = self
                    .cfg
                    .translation
                    .target
                    .resolve(&self.cfg.lang)
                    .to_owned();
                changed |= self
                    .tr_llm_ui
                    .render(ui, &mut self.cfg.translation, &resolved_target);
            });
        self.cfg.translation.enabled = tr_enabled;
        changed |= toggled;
        if reset {
            self.confirm_action = Some(crate::ConfirmAction::ResetTranslation);
        }

        if changed {
            self.mark_dirty();
        }
    }
}
