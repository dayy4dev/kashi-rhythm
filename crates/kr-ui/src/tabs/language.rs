use kr_core::config::TranslationTarget;

use crate::SettingsApp;
use crate::theme::{
    EGGSHELL, GRAPHITE, SMOKE, STONE, color_row, outline_pill_button, section_card,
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
            egui::Grid::new("grid_app_lang")
                .num_columns(2)
                .spacing([18.0, 8.0])
                .show(ui, |ui| {
                    ui.label(tr.default_language);
                    egui::ComboBox::from_id_salt("app_lang_combo")
                        .selected_text(app_lang_label(&self.cfg.lang))
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for &(code, label) in APP_LANGS {
                                if ui.selectable_label(self.cfg.lang == code, label).clicked() {
                                    self.cfg.lang = code.to_owned();
                                    changed = true;
                                }
                            }
                        });
                    ui.end_row();
                });
        });

        ui.add_space(10.0);
        section_card(ui, tr.romanization_title, |ui| {
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(&mut self.cfg.romaji.enabled, tr.romanization_toggle)
                    .changed();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if outline_pill_button(ui, tr.reset).clicked() {
                        self.cfg.romaji = Default::default();
                        changed = true;
                    }
                });
            });

            ui.add_enabled_ui(self.cfg.romaji.enabled, |ui| {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(16.0, 6.0);
                    changed |= ui
                        .checkbox(&mut self.cfg.romaji.japanese, tr.romaji_japanese)
                        .changed();
                    changed |= ui
                        .checkbox(&mut self.cfg.romaji.korean, tr.romaji_korean)
                        .changed();
                });

                if !self.cfg.romaji.japanese && !self.cfg.romaji.korean {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(tr.romaji_hint)
                            .color(SMOKE)
                            .size(12.0)
                            .italics(),
                    );
                }

                ui.add_space(8.0);
                let rom = &self.cfg.romaji;
                let preview_alpha = (rom.opacity * 255.0).round().clamp(0.0, 255.0) as u8;
                let preview_color = egui::Color32::from_rgba_unmultiplied(
                    rom.color.r,
                    rom.color.g,
                    rom.color.b,
                    preview_alpha,
                );
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(0x1C, 0x1A, 0x18))
                    .stroke(egui::Stroke::new(1.0, STONE))
                    .corner_radius(12.0)
                    .inner_margin(egui::Margin::symmetric(18, 12))
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width() - 2.0).max(120.0));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(28.0, 10.0);
                            if rom.japanese {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new("君の名は")
                                            .size(18.0)
                                            .strong()
                                            .color(EGGSHELL),
                                    );
                                    ui.add_space(rom.gap.max(0) as f32 * 0.5);
                                    let mut rt = egui::RichText::new("kimi no na wa")
                                        .size((18.0 * rom.scale).max(9.0))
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
                                            .size(18.0)
                                            .strong()
                                            .color(EGGSHELL),
                                    );
                                    ui.add_space(rom.gap.max(0) as f32 * 0.5);
                                    let mut rt = egui::RichText::new("saranghaeyo")
                                        .size((18.0 * rom.scale).max(9.0))
                                        .color(preview_color);
                                    if rom.italic {
                                        rt = rt.italics();
                                    }
                                    ui.label(rt);
                                });
                            }
                            if !rom.japanese && !rom.korean {
                                ui.label(egui::RichText::new("—").size(12.5).color(GRAPHITE));
                            }
                        });
                    });

                ui.add_space(10.0);
                egui::Grid::new("grid_romaji")
                    .num_columns(2)
                    .spacing([18.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(tr.scale);
                        let mut pct = self.cfg.romaji.scale * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 20.0..=60.0).suffix("%"))
                            .changed()
                        {
                            self.cfg.romaji.scale = pct / 100.0;
                            changed = true;
                        }
                        ui.end_row();

                        ui.label(tr.vertical_gap);
                        changed |= ui
                            .add(egui::Slider::new(&mut self.cfg.romaji.gap, -6..=16).suffix(" px"))
                            .changed();
                        ui.end_row();

                        ui.label(tr.opacity);
                        let mut pct = self.cfg.romaji.opacity * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 20.0..=100.0).suffix("%"))
                            .changed()
                        {
                            self.cfg.romaji.opacity = pct / 100.0;
                            changed = true;
                        }
                        ui.end_row();

                        ui.label(tr.style);
                        ui.horizontal(|ui| {
                            changed |= ui
                                .checkbox(&mut self.cfg.romaji.italic, tr.italic)
                                .changed();
                            changed |= ui
                                .checkbox(&mut self.cfg.romaji.shadow, tr.shadow)
                                .changed();
                        });
                        ui.end_row();

                        ui.label(tr.color);
                        changed |= color_row(ui, &mut self.cfg.romaji.color);
                        ui.end_row();
                    });
            });
        });

        ui.add_space(10.0);
        section_card(ui, tr.translation_title, |ui| {
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(&mut self.cfg.translation.enabled, tr.translation_toggle)
                    .changed();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if outline_pill_button(ui, tr.reset).clicked() {
                        self.cfg.translation = Default::default();
                        changed = true;
                    }
                });
            });
            ui.add_enabled_ui(self.cfg.translation.enabled, |ui| {
                egui::Grid::new("grid_translation")
                    .num_columns(2)
                    .spacing([18.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(tr.target_language);
                        let current_label = translation_label(self.cfg.translation.target);
                        egui::ComboBox::from_id_salt("tr_lang_combo")
                            .selected_text(current_label)
                            .width(220.0)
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
                        ui.end_row();

                        ui.label(tr.scale);
                        let mut pct = self.cfg.translation.scale * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 30.0..=80.0).suffix("%"))
                            .changed()
                        {
                            self.cfg.translation.scale = pct / 100.0;
                            changed = true;
                        }
                        ui.end_row();

                        ui.label(tr.vertical_gap);
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut self.cfg.translation.gap, -4..=24)
                                    .suffix(" px"),
                            )
                            .changed();
                        ui.end_row();

                        ui.label(tr.opacity);
                        let mut pct = self.cfg.translation.opacity * 100.0;
                        if ui
                            .add(egui::Slider::new(&mut pct, 20.0..=100.0).suffix("%"))
                            .changed()
                        {
                            self.cfg.translation.opacity = pct / 100.0;
                            changed = true;
                        }
                        ui.end_row();

                        ui.label(tr.style);
                        ui.horizontal(|ui| {
                            changed |= ui
                                .checkbox(&mut self.cfg.translation.italic, tr.italic)
                                .changed();
                            changed |= ui
                                .checkbox(&mut self.cfg.translation.shadow, tr.shadow)
                                .changed();
                        });
                        ui.end_row();

                        ui.label(tr.color);
                        changed |= color_row(ui, &mut self.cfg.translation.color);
                        ui.end_row();
                    });
            });
        });

        if changed {
            self.mark_dirty();
        }
    }
}
