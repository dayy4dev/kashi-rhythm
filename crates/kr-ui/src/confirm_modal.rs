use kr_core::config::Config;

use crate::SettingsApp;
use crate::theme::{accent_button, apply_visuals, ghost_button, text_primary, text_secondary};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConfirmAction {
    ResetDefaults,
    ResetTextColor,
    ResetShadow,
    ResetGlow,
    ResetOutline,
    ResetDepth,
    ResetRomanization,
    ResetTranslation,
    ResetCoverCard,
    ApplyDiscordSmallIconUrl,
    ResetDiscordSmallIcon,
    ClearLogs,
    ClearLyricsCache,
    DeleteZoneProfile,
    ClearZones,
}

impl ConfirmAction {
    fn copy(self) -> (&'static str, &'static str, &'static str, bool) {
        match self {
            Self::ResetDefaults => (
                "Reset all defaults?",
                "This restores every setting to default values except your app language.",
                "Reset Defaults",
                true,
            ),
            Self::ResetTextColor => (
                "Reset text color?",
                "This restores lyric color mode to Album colors and custom color to white.",
                "Reset Color",
                false,
            ),
            Self::ResetShadow => (
                "Reset shadow settings?",
                "This restores shadow opacity, blur, offsets, and color to defaults.",
                "Reset Shadow",
                false,
            ),
            Self::ResetGlow => (
                "Reset glow settings?",
                "This restores soft glow intensity to default.",
                "Reset Glow",
                false,
            ),
            Self::ResetOutline => (
                "Reset outline settings?",
                "This restores outline width and color to defaults.",
                "Reset Outline",
                false,
            ),
            Self::ResetDepth => (
                "Reset text depth?",
                "This disables 3D text depth and restores layers, offsets, and color to defaults.",
                "Reset Depth",
                false,
            ),
            Self::ResetRomanization => (
                "Reset romanization settings?",
                "This restores Japanese/Korean romanization style and scale to defaults.",
                "Reset",
                false,
            ),
            Self::ResetTranslation => (
                "Reset translation settings?",
                "This restores lyrics translation options to defaults and clears any saved LLM endpoint, model, and API key.",
                "Reset",
                false,
            ),
            Self::ResetCoverCard => (
                "Reset cover card settings?",
                "This restores Dynamic Island notch blur, opacity, and duration to defaults.",
                "Reset",
                false,
            ),
            Self::ApplyDiscordSmallIconUrl => (
                "Use custom image URL?",
                "Do not use inappropriate, NSFW, illegal, or misleading images. You are solely responsible for any image shown on your Discord profile, and misuse may violate Discord Terms of Service.",
                "I Understand, Apply",
                false,
            ),
            Self::ResetDiscordSmallIcon => (
                "Reset Discord small icon?",
                "This clears your custom icon URL and restores the default Kashi Rhythm icon.",
                "Reset Icon",
                true,
            ),
            Self::ClearLogs => (
                "Clear diagnostic logs?",
                "This permanently deletes all saved log entries from kashi-rhythm.log.",
                "Clear Log",
                true,
            ),
            Self::ClearLyricsCache => (
                "Clear lyrics cache?",
                "This permanently deletes all cached lyrics and translations. Active and future tracks will be fetched fresh.",
                "Clear Cache",
                true,
            ),
            Self::DeleteZoneProfile => (
                "Delete game profile?",
                "This permanently removes the selected custom game profile and all of its HUD zones.",
                "Delete Profile",
                true,
            ),
            Self::ClearZones => (
                "Clear all zones?",
                "This removes every forbidden HUD zone from the selected profile. You can still undo during this session.",
                "Clear All",
                true,
            ),
        }
    }
}

impl SettingsApp {
    fn execute_confirm_action(&mut self, action: ConfirmAction, ctx: &egui::Context) {
        match action {
            ConfirmAction::ResetDefaults => {
                let keep_lang = self.cfg.lang.clone();
                self.cfg = Config::default();
                self.tr_llm_ui.sync_from_settings(&self.cfg.translation);
                self.cfg.lang = keep_lang;
                self.cfg.settings_dark = kr_platform::current_platform()
                    .system_prefers_dark()
                    .unwrap_or(true);
                apply_visuals(ctx, self.cfg.settings_dark);
                self.active_preset = None;
                self.save_now();
                self.status = "Defaults restored".to_owned();
                self.status_error = false;
            }
            ConfirmAction::ResetTextColor => {
                self.cfg.color = kr_core::config::ColorMode::default();
                self.cfg.text_color = kr_core::config::RgbColor::WHITE;
                self.mark_dirty();
            }
            ConfirmAction::ResetShadow => {
                self.cfg.shadow = Default::default();
                self.mark_dirty();
            }
            ConfirmAction::ResetGlow => {
                self.cfg.glow = Default::default();
                self.mark_dirty();
            }
            ConfirmAction::ResetOutline => {
                self.cfg.outline = Default::default();
                self.mark_dirty();
            }
            ConfirmAction::ResetDepth => {
                self.cfg.depth = Default::default();
                self.mark_dirty();
            }
            ConfirmAction::ResetRomanization => {
                self.cfg.romaji = Default::default();
                self.mark_dirty();
            }
            ConfirmAction::ResetTranslation => {
                let _ = kr_platform::current_platform()
                    .delete_secret(kr_core::config::LLM_API_KEY_SECRET);
                let next_rev = self.cfg.translation.llm_key_rev.wrapping_add(1);
                self.cfg.translation = Default::default();
                self.cfg.translation.llm_key_rev = next_rev;
                self.tr_llm_ui.sync_from_settings(&self.cfg.translation);
                self.mark_dirty();
            }
            ConfirmAction::ResetCoverCard => {
                self.cfg.card = Default::default();
                self.mark_dirty();
            }
            ConfirmAction::ApplyDiscordSmallIconUrl => {
                let url = self.discord_icon_draft.trim().to_owned();
                self.cfg.discord.small_image_url = url.clone();
                self.discord_icon_draft = url;
                self.save_now();
                self.status = "Custom small icon URL applied".to_owned();
                self.status_error = false;
            }
            ConfirmAction::ResetDiscordSmallIcon => {
                self.cfg.discord.small_image_url.clear();
                self.discord_icon_draft.clear();
                self.save_now();
                self.status = "Discord small icon reset to default".to_owned();
                self.status_error = false;
            }
            ConfirmAction::ClearLogs => {
                self.logs_panel.clear_and_refresh(&self.data_dir);
                self.status = "Logs cleared".to_owned();
                self.status_error = false;
            }
            ConfirmAction::ClearLyricsCache => {
                match kr_core::lyrics::cache::cache_clear(&self.data_dir.join("cache")) {
                    Ok(removed) => {
                        ctx.data_mut(|d| {
                            d.remove::<(std::time::Instant, usize, u64)>(egui::Id::unique(
                                "kr_cache_stats",
                            ));
                        });
                        let _ = kr_core::ipc::send_reload_signal(&self.data_dir);
                        self.status = format!("Cleared {removed} cached track(s)");
                        self.status_error = false;
                    }
                    Err(err) => {
                        self.status = format!("Failed to clear cache: {err}");
                        self.status_error = true;
                    }
                }
            }
            ConfirmAction::DeleteZoneProfile => {
                if let Some(msg) = self
                    .zone_editor
                    .delete_selected_profile(&self.profiles_path)
                {
                    self.status_error = msg.contains("failed");
                    self.status = msg;
                }
            }
            ConfirmAction::ClearZones => {
                if let Some(msg) = self.zone_editor.clear_zones(&self.profiles_path) {
                    self.status_error = msg.contains("failed");
                    self.status = msg;
                }
            }
        }
    }

    pub(super) fn render_confirm_modal(&mut self, ui: &mut egui::Ui) {
        let Some(action) = self.confirm_action else {
            return;
        };
        let (title, body, confirm_label, is_danger) = action.copy();
        let screen = ui.ctx().content_rect();
        egui::Area::new(egui::Id::unique("kr_confirm_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ui.ctx(), |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(0, 0, 0, 125),
                );
                if resp.clicked() {
                    self.confirm_action = None;
                }
            });

        let mut close = false;
        let mut confirmed = ui.input(|i| i.key_pressed(egui::Key::Enter));
        egui::Area::new(egui::Id::unique("kr_confirm_dialog"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(crate::theme::surface_card())
                    .stroke(egui::Stroke::new(1.0, crate::theme::border_hover()))
                    .corner_radius(12.0)
                    .inner_margin(egui::Margin::symmetric(22, 18))
                    .show(ui, |ui| {
                        ui.set_width(360.0);
                        ui.label(
                            egui::RichText::new(title)
                                .size(15.0)
                                .strong()
                                .color(text_primary()),
                        );
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(body).size(12.5).color(text_secondary()));
                        ui.add_space(16.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let confirm_resp = if is_danger {
                                crate::theme::danger_ghost_button(ui, confirm_label)
                            } else {
                                accent_button(ui, confirm_label)
                            };
                            if ui.ctx().memory(|m| m.focused().is_none()) {
                                confirm_resp.request_focus();
                            }
                            if confirm_resp.clicked() {
                                confirmed = true;
                            }
                            if ghost_button(ui, "Cancel").clicked() {
                                close = true;
                            }
                        });
                    });
            });
        if confirmed {
            self.confirm_action = None;
            self.execute_confirm_action(action, ui.ctx());
        } else if close {
            self.confirm_action = None;
        }
    }
}
