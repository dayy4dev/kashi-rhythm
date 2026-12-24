use kr_core::discord::is_valid_image_url;
use kr_core::ipc::read_discord_state;
use kr_core::sites::SITES;

use crate::SettingsApp;
use crate::theme::{
    INNER_RADIUS, accent_button_sm, bg_base, border_subtle, chip_button, danger_ghost_button_sm,
    danger_text, divider, form_row, section_card, section_card_with_desc, success,
    surface_elevated, text_muted, text_secondary, toggle_row, warn,
};

fn status_badge_view(enabled: bool, raw_state: Option<&str>) -> (&'static str, egui::Color32) {
    if !enabled {
        return ("Off", text_muted());
    }
    match raw_state {
        Some("connected") => ("Connected", success()),
        Some("waiting") => ("Waiting for Discord", warn()),
        Some("error") => ("Connection error", danger_text()),
        Some("off") | None => ("Starting", warn()),
        _ => ("Active", success()),
    }
}

impl SettingsApp {
    pub fn render_integrations(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        let discord_state = self
            .cfg
            .discord
            .enabled
            .then(|| read_discord_state(&self.data_dir))
            .flatten();
        let (status_label, status_color) =
            status_badge_view(self.cfg.discord.enabled, discord_state.as_deref());

        section_card_with_desc(
            ui,
            "Discord Rich Presence",
            Some(
                "Shows your current song as Listening status on Discord using native local IPC. Uses zero background threads when disabled.",
            ),
            |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    egui::Frame::new()
                        .fill(surface_elevated())
                        .stroke(egui::Stroke::new(1.0, border_subtle()))
                        .corner_radius(INNER_RADIUS)
                        .inner_margin(egui::Margin::symmetric(9, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let (dot_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(7.0, 7.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .circle_filled(dot_rect.center(), 3.2, status_color);
                                ui.label(
                                    egui::RichText::new(status_label)
                                        .size(11.5)
                                        .strong()
                                        .color(text_secondary()),
                                );
                            });
                        });
                    if self.cfg.discord.enabled && discord_state.as_deref() == Some("waiting") {
                        ui.label(
                            egui::RichText::new("Open Discord desktop to connect automatically.")
                                .size(11.5)
                                .color(text_muted()),
                        );
                    }
                });

                divider(ui);

                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.enabled,
                    "Enable Discord Rich Presence",
                    Some("Broadcasts title, artist, album, and playback progress."),
                );
            },
        );

        ui.add_space(14.0);

        section_card(ui, "Presence Display", |ui| {
            ui.add_enabled_ui(self.cfg.discord.enabled, |ui| {
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.show_cover,
                    "Show album cover art",
                    Some("Looks up HTTPS artwork on Deezer and iTunes and caches it in memory."),
                );
                ui.add_space(10.0);
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.show_small_image,
                    "Show small app icon",
                    Some("Displays a small badge icon in the corner of the cover art."),
                );
                ui.add_space(8.0);

                ui.add_enabled_ui(self.cfg.discord.show_small_image, |ui| {
                    let has_saved_custom = !self.cfg.discord.small_image_url.trim().is_empty();

                    form_row(ui, "Custom small icon URL", |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let input_w = (ui.available_width() - 150.0).clamp(160.0, 360.0);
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

                        ui.add_space(8.0);
                        egui::Frame::new()
                            .fill(bg_base())
                            .stroke(egui::Stroke::new(1.0, border_subtle()))
                            .corner_radius(INNER_RADIUS)
                            .inner_margin(egui::Margin::symmetric(12, 9))
                            .show(ui, |ui| {
                                ui.set_width((ui.available_width()).max(160.0));
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(
                                    egui::RichText::new("Image guidelines for Discord")
                                        .size(11.5)
                                        .strong()
                                        .color(text_secondary()),
                                );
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

                ui.add_space(10.0);
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.show_song_button,
                    "Show song link button",
                    Some(
                        "Uses direct Deezer/Apple Music links when available, or search links for Spotify and YouTube.",
                    ),
                );
                ui.add_space(10.0);
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.show_button,
                    "Show Kashi Rhythm link button",
                    Some("Adds a profile button opening the GitHub repository."),
                );
                ui.add_space(10.0);
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.clear_on_pause,
                    "Clear status when paused",
                    Some("Removes your Discord activity while playback is paused."),
                );
            });
        });

        ui.add_space(14.0);

        section_card_with_desc(
            ui,
            "Hide Presence on Sites",
            Some(
                "Keep Discord status hidden when playing music or video from selected browser sites.",
            ),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for &(id, label) in SITES {
                        let hidden = self
                            .cfg
                            .discord
                            .hidden_sites
                            .iter()
                            .any(|s| s.eq_ignore_ascii_case(id));
                        if chip_button(ui, label, hidden).clicked() {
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
            },
        );

        if changed {
            self.mark_dirty();
        }
    }
}
