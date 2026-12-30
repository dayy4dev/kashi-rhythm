use kr_core::config::{LyricSource, source_label};
use kr_core::sites::SITES;

use crate::lyrics_tools::render_lyrics_tools;
use crate::theme::{
    card_row, card_row_sep, card_row_stack, card_toggle_row, chip_button_check, ghost_button_sm,
    group_card, group_card_pad, section_label, section_label_with, segmented_bar, text_muted,
    themed_checkbox,
};
use crate::{SettingsApp, fetch_media_sources};

impl SettingsApp {
    pub fn render_sources(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;

        group_card(ui, |ui| {
            card_row(ui, "Primary provider", None, |ui| {
                changed |= segmented_bar(
                    ui,
                    &mut self.cfg.lyrics_source,
                    &[
                        (LyricSource::Auto, "Auto"),
                        (LyricSource::NetEase, "NetEase"),
                        (LyricSource::LrcLib, "LRCLIB"),
                    ],
                );
            });
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut self.cfg.liriqo,
                "Word-sync upgrade",
                Some("Use LiriQo for word-synced lyrics"),
            );
        });

        ui.add_space(18.0);
        section_label(
            ui,
            tr.browser_sites,
            Some("Select which web players can trigger lyrics"),
        );
        group_card(ui, |ui| {
            card_row_stack(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for &(sid, label) in SITES {
                        let enabled = !self.cfg.sites_off.iter().any(|s| s == sid);
                        if chip_button_check(ui, label, enabled).clicked() {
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
            });
            card_row_sep(ui);
            changed |= card_toggle_row(
                ui,
                &mut self.cfg.sites_other,
                "Allow other unrecognized browser sites",
                None,
            );
        });

        ui.add_space(18.0);
        let mut refresh_sources = false;
        section_label_with(ui, tr.media_app_filter, |ui| {
            if ghost_button_sm(ui, "Refresh").clicked() {
                refresh_sources = true;
            }
        });
        if refresh_sources {
            self.detected_sources = fetch_media_sources();
        }
        group_card_pad(ui, |ui| {
            ui.label(
                egui::RichText::new("Checked apps are ignored by the overlay.")
                    .size(12.0)
                    .color(text_muted()),
            );
            ui.add_space(10.0);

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
                        .color(text_muted())
                        .italics()
                        .size(12.0),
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
                    if themed_checkbox(ui, &mut blocked_toggle, &display).changed() {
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
                    ui.add_space(4.0);
                }
            }

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                let input_w = (ui.available_width() - 96.0).clamp(160.0, 300.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_blocked_source)
                        .desired_width(input_w)
                        .margin(egui::Margin::symmetric(8, 5))
                        .hint_text("Add app ID (e.g. chrome.exe)"),
                );
                if ghost_button_sm(ui, "Block App").clicked() {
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

        ui.add_space(18.0);
        let (tools_changed, tools_feedback) = render_lyrics_tools(
            ui,
            &mut self.lyrics_tools,
            &self.data_dir,
            &mut self.cfg.offset,
            self.now_playing.title.as_deref(),
            self.now_playing.artist.as_deref(),
            self.now_playing.duration_secs,
            self.now_playing.live_position_secs(),
        );
        changed |= tools_changed;
        if let Some((msg, is_err)) = tools_feedback {
            self.status = msg;
            self.status_error = is_err;
        }

        if changed {
            self.mark_dirty();
        }
    }
}
