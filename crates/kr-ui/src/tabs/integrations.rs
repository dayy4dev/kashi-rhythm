use kr_core::discord::is_valid_image_url;
use kr_core::ipc::read_discord_state;
use kr_core::sites::SITES;

use crate::SettingsApp;
use crate::theme::{
    INNER_RADIUS, accent_button_sm, bold_text, border_subtle, card_row, card_row_sep,
    card_row_stack, card_toggle_row, chip_button_hide, danger_ghost_button_sm, danger_text,
    group_card, group_card_pad, note_bg, section_label, status_badge_dot, status_err_dot,
    status_ok_dot, status_warn_dot, text_muted, text_secondary, toggle_switch,
};

fn status_badge_view(enabled: bool, raw_state: Option<&str>) -> (&'static str, egui::Color32) {
    if !enabled {
        return ("Off", text_muted());
    }
    match raw_state {
        Some("connected") => ("Connected", status_ok_dot()),
        Some("waiting") => ("Waiting for Discord", status_warn_dot()),
        Some("error") => ("Connection error", status_err_dot()),
        Some("off") | None => ("Starting", status_warn_dot()),
        _ => ("Active", status_ok_dot()),
    }
}

impl SettingsApp {
    pub fn render_integrations(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        let discord_state = if self.cfg.discord.enabled {
            let cache_id = egui::Id::unique("kr_discord_state_poll");
            let cached = ui
                .ctx()
                .data(|d| d.get_temp::<(std::time::Instant, Option<String>)>(cache_id))
                .filter(|(at, _)| at.elapsed() < std::time::Duration::from_secs(1));
            match cached {
                Some((_, s)) => s,
                None => {
                    let s = read_discord_state(&self.data_dir);
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(cache_id, (std::time::Instant::now(), s.clone()))
                    });
                    s
                }
            }
        } else {
            None
        };
        let (status_label, status_color) =
            status_badge_view(self.cfg.discord.enabled, discord_state.as_deref());

        let desc = if self.cfg.discord.enabled && discord_state.as_deref() == Some("waiting") {
            "Native local IPC. Uses zero background threads when disabled. Open Discord desktop to connect automatically."
        } else {
            "Native local IPC. Uses zero background threads when disabled."
        };
        group_card(ui, |ui| {
            card_row(ui, "Discord Rich Presence", Some(desc), |ui| {
                status_badge_dot(ui, status_label, status_color);
                if toggle_switch(ui, &mut self.cfg.discord.enabled, false).changed() {
                    changed = true;
                }
            });
        });

        ui.add_space(18.0);
        section_label(ui, "Presence Display", None);
        group_card(ui, |ui| {
            ui.add_enabled_ui(self.cfg.discord.enabled, |ui| {
                changed |= card_toggle_row(
                    ui,
                    &mut self.cfg.discord.show_cover,
                    "Show album cover art",
                    Some("Looks up HTTPS artwork on Deezer and iTunes and caches it in memory."),
                );
                card_row_sep(ui);
                changed |= card_toggle_row(
                    ui,
                    &mut self.cfg.discord.show_small_image,
                    "Show small app icon",
                    Some("Displays a small badge icon in the corner of the cover art."),
                );
                card_row_sep(ui);

                ui.add_enabled_ui(self.cfg.discord.show_small_image, |ui| {
                    let has_saved_custom = !self.cfg.discord.small_image_url.trim().is_empty();
                    card_row_stack(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Custom small icon URL")
                                .size(13.0)
                                .color(if ui.is_enabled() {
                                    crate::theme::text_primary()
                                } else {
                                    text_muted()
                                }),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let input_w = (ui.available_width() - 140.0).clamp(140.0, 420.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.discord_icon_draft)
                                    .hint_text("https://example.com/icon.png")
                                    .desired_width(input_w)
                                    .margin(egui::Margin::symmetric(8, 5)),
                            );
                            let draft = self.discord_icon_draft.trim();
                            let draft_valid = is_valid_image_url(draft);
                            let draft_differs = draft != self.cfg.discord.small_image_url.trim();
                            let can_apply = !draft.is_empty() && draft_valid && draft_differs;
                            if ui
                                .add_enabled_ui(can_apply, |ui| accent_button_sm(ui, "Apply"))
                                .inner
                                .clicked()
                            {
                                self.confirm_action =
                                    Some(crate::ConfirmAction::ApplyDiscordSmallIconUrl);
                            }
                            if has_saved_custom && danger_ghost_button_sm(ui, "Reset").clicked() {
                                self.confirm_action =
                                    Some(crate::ConfirmAction::ResetDiscordSmallIcon);
                            }
                        });

                        let draft = self.discord_icon_draft.trim();
                        if !draft.is_empty() && !is_valid_image_url(draft) {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(
                                    "Invalid URL. Use a direct https:// link without spaces (max 512 characters).",
                                )
                                .size(11.0)
                                .color(danger_text()),
                            );
                        }

                        ui.add_space(10.0);
                        egui::Frame::new()
                            .fill(note_bg())
                            .stroke(egui::Stroke::new(1.0, border_subtle()))
                            .corner_radius(INNER_RADIUS)
                            .inner_margin(egui::Margin::symmetric(12, 9))
                            .show(ui, |ui| {
                                ui.set_width((ui.available_width()).max(160.0));
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(bold_text(
                                    "Image guidelines for Discord",
                                    11.5,
                                    text_secondary(),
                                ));
                                for note in [
                                    "Use a direct public https:// image link (not a webpage URL).",
                                    "Supported formats: PNG, JPG, JPEG, WebP, or GIF.",
                                    "Recommended: square 1:1 ratio (128x128 to 512x512 px), under 2 MB.",
                                    "Do not use inappropriate or copyrighted images; you are responsible for what you display.",
                                ] {
                                    ui.label(
                                        egui::RichText::new(note)
                                            .size(11.0)
                                            .color(text_muted()),
                                    );
                                }
                            });
                    });
                });
                card_row_sep(ui);

                changed |= card_toggle_row(
                    ui,
                    &mut self.cfg.discord.show_song_button,
                    "Show song link button",
                    Some(
                        "Resolves direct Spotify, YouTube Music, YouTube, Deezer, and Apple Music links via Odesli when available.",
                    ),
                );
                card_row_sep(ui);
                changed |= card_toggle_row(
                    ui,
                    &mut self.cfg.discord.show_button,
                    "Show Kashi Rhythm link button",
                    Some("Adds a profile button opening the GitHub repository."),
                );
                card_row_sep(ui);
                changed |= card_toggle_row(
                    ui,
                    &mut self.cfg.discord.clear_on_pause,
                    "Clear status when paused",
                    Some("Removes your Discord activity while playback is paused."),
                );
            });
        });

        ui.add_space(18.0);
        section_label(
            ui,
            "Hide Presence on Sites",
            Some("Keep Discord status hidden on selected players"),
        );
        group_card_pad(ui, |ui| {
            ui.add_enabled_ui(self.cfg.discord.enabled, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for &(id, label) in SITES {
                        let hidden = self
                            .cfg
                            .discord
                            .hidden_sites
                            .iter()
                            .any(|s| s.eq_ignore_ascii_case(id));
                        if chip_button_hide(ui, label, hidden).clicked() {
                            if hidden {
                                self.cfg
                                    .discord
                                    .hidden_sites
                                    .retain(|s| !s.eq_ignore_ascii_case(id));
                            } else {
                                self.cfg.discord.hidden_sites.push(id.to_owned());
                            }
                            changed = true;
                        }
                    }
                });
                if !self.cfg.discord.hidden_sites.is_empty() {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Hidden on {} site(s).",
                            self.cfg.discord.hidden_sites.len()
                        ))
                        .size(11.5)
                        .color(text_muted()),
                    );
                }
            });
        });

        if changed {
            self.mark_dirty();
        }
    }
}
