use kr_core::config::DEFAULT_DISCORD_APP_ID;
use kr_core::discord::is_valid_client_id;
use kr_core::ipc::read_discord_state;

use crate::SettingsApp;
use crate::theme::{
    INNER_RADIUS, PREVIEW_INK, border_subtle, danger_text, divider, form_row, ghost_button_sm,
    preview_stage_frame, section_card, section_card_with_desc, success, surface_elevated,
    text_muted, text_secondary, toggle_row, warn,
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

            divider(ui);

            ui.label(
                egui::RichText::new("Preview")
                    .size(11.5)
                    .color(text_muted()),
            );
            ui.add_space(6.0);
            preview_stage_frame(ui, 118.0, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let (art_rect, _) =
                        ui.allocate_exact_size(egui::vec2(58.0, 58.0), egui::Sense::hover());
                    let art_fill = if self.cfg.discord.show_cover {
                        egui::Color32::from_rgb(0x2F, 0x33, 0x42)
                    } else {
                        egui::Color32::from_rgb(0x26, 0x26, 0x2A)
                    };
                    ui.painter().rect_filled(art_rect, 8.0, art_fill);
                    ui.painter().rect_stroke(
                        art_rect,
                        8.0,
                        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(28)),
                        egui::StrokeKind::Inside,
                    );
                    let bar_color = egui::Color32::from_white_alpha(if self.cfg.discord.enabled {
                        215
                    } else {
                        100
                    });
                    for (dx, h) in [(-12.0, 14.0), (-4.0, 24.0), (4.0, 18.0), (12.0, 10.0)] {
                        let bar = egui::Rect::from_center_size(
                            egui::pos2(art_rect.center().x + dx, art_rect.center().y),
                            egui::vec2(4.0, h),
                        );
                        ui.painter().rect_filled(bar, 2.0, bar_color);
                    }

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let title_col = if self.cfg.discord.enabled {
                            PREVIEW_INK
                        } else {
                            egui::Color32::from_rgb(0x88, 0x88, 0x90)
                        };
                        ui.label(
                            egui::RichText::new("Listening to Kashi Rhythm")
                                .size(11.0)
                                .strong()
                                .color(egui::Color32::from_rgb(0xA6, 0xAD, 0xBB)),
                        );
                        ui.label(
                            egui::RichText::new("Sample Track Title")
                                .size(13.5)
                                .strong()
                                .color(title_col),
                        );
                        ui.label(
                            egui::RichText::new("Artist Name")
                                .size(12.0)
                                .color(egui::Color32::from_rgb(0xB8, 0xBE, 0xC8)),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let time_col = egui::Color32::from_rgb(0x9E, 0xA4, 0xB2);
                            ui.label(egui::RichText::new("0:42").size(10.5).color(time_col));
                            let bar_w = (ui.available_width() - 40.0).clamp(80.0, 220.0);
                            let (bar_rect, _) = ui
                                .allocate_exact_size(egui::vec2(bar_w, 4.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                bar_rect,
                                2.0,
                                egui::Color32::from_white_alpha(38),
                            );
                            let fill_rect = egui::Rect::from_min_size(
                                bar_rect.min,
                                egui::vec2(bar_rect.width() * 0.34, bar_rect.height()),
                            );
                            ui.painter().rect_filled(fill_rect, 2.0, title_col);
                            ui.label(egui::RichText::new("3:35").size(10.5).color(time_col));
                        });
                        if !self.cfg.discord.clear_on_pause {
                            ui.add_space(2.0);
                            ui.label(
                                egui::RichText::new("Stays visible while paused")
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(0x8B, 0x92, 0xA0)),
                            );
                        }
                    });
                });

                if self.cfg.discord.show_song_button || self.cfg.discord.show_button {
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let draw_btn = |ui: &mut egui::Ui, label: &str| {
                            egui::Frame::new()
                                .fill(egui::Color32::from_rgb(0x2B, 0x2D, 0x31))
                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_white_alpha(24)))
                                .corner_radius(INNER_RADIUS)
                                .inner_margin(egui::Margin::symmetric(12, 6))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(label).size(11.5).color(PREVIEW_INK),
                                    );
                                });
                        };
                        if self.cfg.discord.show_song_button {
                            draw_btn(ui, "Listen on Spotify");
                        }
                        if self.cfg.discord.show_button {
                            draw_btn(ui, "Kashi Rhythm");
                        }
                    });
                }
            });
        });

        ui.add_space(14.0);

        section_card(ui, "Discord Application", |ui| {
            let trimmed = self.cfg.discord.client_id.trim();
            let has_custom = !trimmed.is_empty();
            let invalid_custom = has_custom && !is_valid_client_id(trimmed);

            form_row(ui, "Application ID", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let edit = egui::TextEdit::singleline(&mut self.cfg.discord.client_id)
                        .hint_text(DEFAULT_DISCORD_APP_ID)
                        .desired_width(210.0)
                        .font(egui::TextStyle::Monospace);
                    if ui.add(edit).changed() {
                        changed = true;
                    }
                    if has_custom && ghost_button_sm(ui, "Use Default").clicked() {
                        self.cfg.discord.client_id.clear();
                        changed = true;
                    }
                });
                ui.add_space(4.0);
                if invalid_custom {
                    ui.label(
                        egui::RichText::new(
                            "Enter 16 to 22 digits. Falling back to the built-in Kashi Rhythm ID.",
                        )
                        .size(11.5)
                        .color(warn()),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(format!(
                            "Leave empty to use Kashi Rhythm ({DEFAULT_DISCORD_APP_ID})."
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
