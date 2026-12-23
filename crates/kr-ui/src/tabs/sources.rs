use kr_core::config::{LyricSource, source_label};
use kr_core::sites::SITES;

use crate::theme::{
    ASH, PILL_RADIUS, bg_color, hairline_color, ink_color, muted_color, outline_pill_button,
    section_card,
};
use crate::{SettingsApp, fetch_media_sources};

impl SettingsApp {
    pub fn render_sources(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;

        section_card(ui, tr.lyrics_providers, |ui| {
            egui::Grid::new("grid_sources")
                .num_columns(2)
                .spacing([18.0, 10.0])
                .show(ui, |ui| {
                    ui.label("Primary provider");
                    ui.horizontal(|ui| {
                        for (src, label) in [
                            (LyricSource::Auto, "Auto"),
                            (LyricSource::NetEase, "NetEase"),
                            (LyricSource::LrcLib, "LRCLIB"),
                        ] {
                            if ui
                                .selectable_label(self.cfg.lyrics_source == src, label)
                                .clicked()
                            {
                                self.cfg.lyrics_source = src;
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Word-sync upgrade");
                    changed |= ui
                        .checkbox(&mut self.cfg.liriqo, "Use LiriQo for word-synced lyrics")
                        .changed();
                    ui.end_row();
                });
        });

        ui.add_space(10.0);
        section_card(ui, tr.browser_sites, |ui| {
            ui.label(
                egui::RichText::new("Select which web players can trigger lyrics.")
                    .color(muted_color())
                    .size(12.5),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                for &(sid, label) in SITES {
                    let enabled = !self.cfg.sites_off.iter().any(|s| s == sid);
                    let bg = bg_color();
                    let ink = ink_color();
                    let muted = muted_color();
                    let line = hairline_color();
                    let btn = egui::Button::new(
                        egui::RichText::new(label).size(12.5).color(if enabled {
                            bg
                        } else {
                            muted
                        }),
                    )
                    .fill(if enabled {
                        ink
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .stroke(egui::Stroke::new(1.0, if enabled { ink } else { line }))
                    .min_size(egui::vec2(0.0, 26.0))
                    .corner_radius(PILL_RADIUS);
                    if ui.add(btn).clicked() {
                        if enabled {
                            self.cfg.sites_off.push(sid.to_owned());
                            self.cfg.sites_off.sort();
                        } else {
                            self.cfg.sites_off.retain(|s| s != sid);
                        }
                        changed = true;
                    }
                }
            });
            ui.add_space(8.0);
            changed |= ui
                .checkbox(
                    &mut self.cfg.sites_other,
                    "Allow other unrecognized browser sites",
                )
                .changed();
        });

        ui.add_space(10.0);
        section_card(ui, tr.media_app_filter, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Checked apps are ignored by the overlay.")
                        .color(muted_color())
                        .size(12.5),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if outline_pill_button(ui, "Refresh").clicked() {
                        self.detected_sources = fetch_media_sources();
                    }
                });
            });
            ui.add_space(8.0);

            let mut all_sources = self.detected_sources.clone();
            for blocked in &self.cfg.sources_blocked {
                if !all_sources.iter().any(|s| s.eq_ignore_ascii_case(blocked)) {
                    all_sources.push(blocked.clone());
                }
            }
            all_sources.sort_by_key(|s| s.to_ascii_lowercase());

            if all_sources.is_empty() {
                ui.label(
                    egui::RichText::new("No active media apps detected right now.")
                        .color(ASH)
                        .italics(),
                );
            } else {
                for src in &all_sources {
                    let is_blocked = self
                        .cfg
                        .sources_blocked
                        .iter()
                        .any(|b| b.eq_ignore_ascii_case(src));
                    let mut blocked_toggle = is_blocked;
                    let label = source_label(src);
                    let display = if label.eq_ignore_ascii_case(src) {
                        format!("Block {src}")
                    } else {
                        format!("Block {label} ({src})")
                    };
                    if ui.checkbox(&mut blocked_toggle, display).changed() {
                        if blocked_toggle {
                            if !is_blocked {
                                self.cfg.sources_blocked.push(src.clone());
                                self.cfg
                                    .sources_blocked
                                    .sort_by_key(|s| s.to_ascii_lowercase());
                            }
                        } else {
                            self.cfg
                                .sources_blocked
                                .retain(|b| !b.eq_ignore_ascii_case(src));
                        }
                        changed = true;
                    }
                }
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_blocked_source)
                        .desired_width(240.0)
                        .hint_text("Add app ID (e.g. chrome.exe)"),
                );
                if outline_pill_button(ui, "Block App").clicked() {
                    let trimmed = self.new_blocked_source.trim().to_owned();
                    if !trimmed.is_empty()
                        && !self
                            .cfg
                            .sources_blocked
                            .iter()
                            .any(|b| b.eq_ignore_ascii_case(&trimmed))
                    {
                        self.cfg.sources_blocked.push(trimmed);
                        self.cfg
                            .sources_blocked
                            .sort_by_key(|s| s.to_ascii_lowercase());
                        self.new_blocked_source.clear();
                        changed = true;
                    }
                }
            });
        });

        if changed {
            self.mark_dirty();
        }
    }
}
