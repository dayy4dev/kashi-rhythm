mod hotkeys_ui;
mod i18n;
pub mod logs_panel;
mod lyrics_tools;
mod now_playing;
pub mod position_editor;
mod presets_ui;
mod preview;
mod tabs;
mod theme;
mod title_bar;
pub mod updates;
pub mod zone_editor;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use kr_core::config::Config;
use kr_core::ipc::{default_data_dir, send_preview_signal};
use kr_core::presets::PresetStore;

use crate::theme::{
    CONTROL_RADIUS, SIDEBAR_WIDTH, accent_button, apply_theme, apply_visuals, bg_base,
    border_focus, border_subtle, danger_text, draw_app_icon, ghost_button, hairline, nav_hover,
    section_card, success, surface_elevated, surface_sidebar, text_muted, text_primary,
    text_secondary, warn,
};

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
                "This restores lyrics translation options to defaults.",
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
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiCommand {
    ReloadConfig,
    PreviewNotch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    General,
    TextFx,
    Language,
    CoverCard,
    ScreenSaver,
    Sources,
    Integrations,
    Zones,
    CyberLogs,
}

impl Tab {
    fn subtitle(self) -> &'static str {
        match self {
            Tab::General => "Presets, overlay layout, and animation behavior.",
            Tab::TextFx => "Tune shadow, soft glow halo, and outline readability.",
            Tab::Language => "App language, pronunciation guides, and lyric translation.",
            Tab::CoverCard => "Customize the Dynamic Island notch card appearance.",
            Tab::ScreenSaver => "Dedicated fullscreen lyric stage and OLED burn-in protection.",
            Tab::Sources => "Lyrics providers, browser site filters, and blocked media apps.",
            Tab::Integrations => "Connect external apps like Discord Rich Presence.",
            Tab::Zones => "Define forbidden HUD regions so lyrics avoid covering game UI.",
            Tab::CyberLogs => "Check for releases and inspect runtime diagnostics.",
        }
    }
}

pub(crate) struct SettingsApp {
    pub(crate) cfg: Config,
    pub(crate) data_dir: PathBuf,
    pub(crate) cfg_path: PathBuf,
    pub(crate) profiles_path: PathBuf,
    pub(crate) presets_path: PathBuf,
    pub(crate) presets: PresetStore,
    pub(crate) active_preset: Option<String>,
    pub(crate) preset_dialog: presets_ui::PresetDialog,
    pub(crate) monitors: Vec<kr_platform::MonitorInfo>,
    pub(crate) installed_fonts: Vec<String>,
    pub(crate) font_search: String,
    pub(crate) detected_sources: Vec<String>,
    pub(crate) new_blocked_source: String,
    pub(crate) position_editor: position_editor::PositionEditorState,
    pub(crate) zone_editor: zone_editor::ZoneEditorState,
    pub(crate) logs_panel: logs_panel::LogsPanelState,
    pub(crate) lyrics_tools: lyrics_tools::LyricsToolsState,
    pub(crate) hotkeys_ui: hotkeys_ui::HotkeysUiState,
    pub(crate) discord_icon_draft: String,
    pub(crate) updates: updates::UpdatesState,
    now_playing: now_playing::NowPlayingCard,
    notch_preview: preview::LiveNotchPreview,
    text_fx_preview: preview::LiveTextFxPreview,
    pub(crate) confirm_action: Option<ConfirmAction>,
    pub(crate) tab: Tab,
    pub(crate) dirty_since: Option<Instant>,
    pub(crate) status: String,
    pub(crate) status_error: bool,
}

pub(crate) fn fetch_media_sources() -> Vec<String> {
    kr_platform::current_platform()
        .create_media_session()
        .map(|mut s| s.sources())
        .unwrap_or_default()
}

impl SettingsApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let data_dir = default_data_dir();
        let cfg_path = data_dir.join("config.json");
        let profiles_path = data_dir.join("profiles.json");
        let presets_path = data_dir.join("presets.json");
        let presets = PresetStore::load(&presets_path);
        let platform = kr_platform::current_platform();
        let has_saved_theme = std::fs::read_to_string(&cfg_path)
            .ok()
            .is_some_and(|text| text.contains("\"settings_dark\""));
        let mut cfg = Config::load_from_path(&cfg_path);
        if !has_saved_theme {
            cfg.settings_dark = platform.system_prefers_dark().unwrap_or(true);
        }
        let active_preset = presets.find_matching(&cfg);
        apply_theme(&cc.egui_ctx, cfg.settings_dark);
        let monitors = platform.monitors();
        let installed_fonts = platform.list_fonts();
        let detected_sources = fetch_media_sources();
        let zone_editor = zone_editor::ZoneEditorState::load(&profiles_path);
        let now_playing = now_playing::NowPlayingCard::new(&data_dir);
        let mut updates = updates::UpdatesState::default();
        updates.maybe_auto_check(cfg.auto_update_check);
        let discord_icon_draft = cfg.discord.small_image_url.clone();
        Self {
            cfg,
            data_dir,
            cfg_path,
            profiles_path,
            presets_path,
            presets,
            active_preset,
            preset_dialog: presets_ui::PresetDialog::None,
            monitors,
            installed_fonts,
            font_search: String::new(),
            detected_sources,
            new_blocked_source: String::new(),
            position_editor: position_editor::PositionEditorState::default(),
            zone_editor,
            logs_panel: logs_panel::LogsPanelState::default(),
            lyrics_tools: lyrics_tools::LyricsToolsState::default(),
            hotkeys_ui: hotkeys_ui::HotkeysUiState::default(),
            discord_icon_draft,
            updates,
            now_playing,
            notch_preview: preview::LiveNotchPreview::new(),
            text_fx_preview: preview::LiveTextFxPreview::new(),
            confirm_action: None,
            tab: Tab::General,
            dirty_since: None,
            status: "Saved to config.json".to_owned(),
            status_error: false,
        }
    }

    pub(crate) fn tr(&self) -> i18n::Strings {
        i18n::strings(&self.cfg.lang)
    }

    pub(crate) fn mark_dirty(&mut self) {
        self.cfg.clamp();
        self.dirty_since = Some(Instant::now());
        self.status = self.tr().pending_save.to_owned();
        self.status_error = false;
    }

    pub(crate) fn save_now(&mut self) {
        self.cfg.clamp();
        match self.cfg.save_atomic(&self.cfg_path) {
            Ok(()) => {
                self.dirty_since = None;
                self.status = self.tr().saved.to_owned();
                self.status_error = false;
            }
            Err(err) => {
                self.status = format!("Save failed: {err}");
                self.status_error = true;
            }
        }
    }

    pub(crate) fn trigger_preview(&mut self) {
        self.save_now();
        match send_preview_signal(&self.data_dir) {
            Ok(()) => {
                self.status = "Notch preview triggered".to_owned();
                self.status_error = false;
            }
            Err(err) => {
                self.status = format!("Preview signal failed: {err}");
                self.status_error = true;
            }
        }
    }

    fn execute_confirm_action(&mut self, action: ConfirmAction, ctx: &egui::Context) {
        match action {
            ConfirmAction::ResetDefaults => {
                let keep_lang = self.cfg.lang.clone();
                self.cfg = Config::default();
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
                self.cfg.translation = Default::default();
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
        }
    }

    fn render_confirm_modal(&mut self, ui: &mut egui::Ui) {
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

    fn tab_title(&self, tab: Tab) -> &'static str {
        let tr = self.tr();
        match tab {
            Tab::General => tr.tab_general,
            Tab::TextFx => tr.tab_text_fx,
            Tab::Language => tr.tab_language,
            Tab::CoverCard => tr.tab_cover_card,
            Tab::ScreenSaver => "Screen Saver",
            Tab::Sources => tr.tab_sources,
            Tab::Integrations => tr.tab_integrations,
            Tab::Zones => tr.tab_zones,
            Tab::CyberLogs => tr.tab_cyber_logs,
        }
    }
}

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.confirm_action.is_some() {
                self.confirm_action = None;
            } else {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }

        if let Some((msg, err)) = self.updates.poll() {
            self.status = msg;
            self.status_error = err;
        }
        self.now_playing.poll(ui.ctx(), &self.data_dir);

        if let Some(since) = self.dirty_since
            && since.elapsed() >= Duration::from_millis(120)
        {
            self.save_now();
        } else if self.dirty_since.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
        ui.ctx().request_repaint_after(Duration::from_millis(1000));

        title_bar::edge_resize(ui.ctx());
        let tr = self.tr();

        // Fixed left sidebar (220px).
        egui::Panel::left("kr_sidebar")
            .exact_size(SIDEBAR_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(surface_sidebar())
                    .inner_margin(egui::Margin {
                        left: 12,
                        right: 12,
                        top: 18,
                        bottom: 12,
                    }),
            )
            .show(ui, |ui| {
                // Single soft right divider line.
                let panel_rect = ui.max_rect().expand2(egui::vec2(12.0, 18.0));
                ui.painter().line_segment(
                    [
                        egui::pos2(panel_rect.right() - 0.5, panel_rect.top()),
                        egui::pos2(panel_rect.right() - 0.5, panel_rect.bottom()),
                    ],
                    egui::Stroke::new(1.0, border_subtle()),
                );

                // Brand header (also acts as window drag handle).
                let brand_resp = ui.horizontal(|ui| {
                    draw_app_icon(ui, 26.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            egui::RichText::new("Kashi Rhythm")
                                .size(13.0)
                                .strong()
                                .color(text_primary()),
                        );
                        ui.label(
                            egui::RichText::new("Settings")
                                .size(11.0)
                                .color(text_muted()),
                        );
                    });
                });
                let drag = ui.interact(
                    brand_resp.response.rect,
                    egui::Id::unique("kr_sidebar_drag"),
                    egui::Sense::drag(),
                );
                if drag.drag_started_by(egui::PointerButton::Primary) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                ui.add_space(18.0);

                // 9 navigation tabs.
                let tabs = [
                    Tab::General,
                    Tab::TextFx,
                    Tab::Language,
                    Tab::CoverCard,
                    Tab::ScreenSaver,
                    Tab::Sources,
                    Tab::Integrations,
                    Tab::Zones,
                    Tab::CyberLogs,
                ];
                for tab in tabs {
                    let active = self.tab == tab;
                    let label = self.tab_title(tab);
                    let desired = egui::vec2(ui.available_width(), 31.0);
                    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
                    let activated = resp.clicked()
                        || (resp.has_focus()
                            && ui.input(|i| {
                                i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)
                            }));
                    let p = ui.painter();
                    if active {
                        p.rect_filled(rect, CONTROL_RADIUS, surface_elevated());
                    } else if resp.hovered() {
                        p.rect_filled(rect, CONTROL_RADIUS, nav_hover());
                    }
                    if resp.has_focus() {
                        p.rect_stroke(
                            rect,
                            CONTROL_RADIUS,
                            egui::Stroke::new(1.5, border_focus()),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let fg = if active || resp.hovered() {
                        text_primary()
                    } else {
                        text_secondary()
                    };
                    let font = egui::FontId::proportional(13.0);
                    p.text(
                        egui::pos2(rect.left() + 10.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        font,
                        fg,
                    );
                    if active {
                        // Subtle left indicator bar paired with bold text weight for non-color active state.
                        p.rect_filled(
                            egui::Rect::from_center_size(
                                egui::pos2(rect.left() + 2.5, rect.center().y),
                                egui::vec2(2.5, 14.0),
                            ),
                            1.5,
                            text_primary(),
                        );
                    }
                    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if activated {
                        self.tab = tab;
                    }
                    ui.add_space(2.0);
                }

                // Pin compact Now Playing card with symmetric 12px left, right, and bottom padding.
                let card_h_id = egui::Id::unique("kr_np_card_height");
                let prev_h = ui
                    .ctx()
                    .data(|d| d.get_temp::<f32>(card_h_id))
                    .unwrap_or(92.0);
                let prev_spacing = ui.spacing().item_spacing.y;
                ui.spacing_mut().item_spacing.y = 0.0;
                let remaining = (ui.available_height() - prev_h).max(12.0);
                ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), remaining),
                    egui::Sense::hover(),
                );
                let np_start_y = ui.cursor().min.y;
                if let Some((msg, err)) = self.now_playing.show(ui, &self.data_dir) {
                    self.status = msg;
                    self.status_error = err;
                }
                let measured_h = (ui.cursor().min.y - np_start_y).clamp(60.0, 140.0);
                ui.spacing_mut().item_spacing.y = prev_spacing;
                if (measured_h - prev_h).abs() > 0.5 {
                    ui.ctx().data_mut(|d| d.insert_temp(card_h_id, measured_h));
                    ui.ctx().request_repaint();
                }
            });

        // Main workspace top window strip (seamless, no hard separator line).
        egui::Panel::top("kr_window_strip")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(bg_base()))
            .show(ui, |ui| {
                if title_bar::show(ui, self.cfg.settings_dark) {
                    self.cfg.settings_dark = !self.cfg.settings_dark;
                    apply_visuals(ui.ctx(), self.cfg.settings_dark);
                    self.mark_dirty();
                }
            });

        // Sticky bottom action bar.
        egui::Panel::bottom("kr_footer")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(bg_base()))
            .show(ui, |ui| {
                hairline(ui);
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(28, 12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let dot_color = if self.status_error {
                                danger_text()
                            } else if self.dirty_since.is_some() {
                                warn()
                            } else {
                                success()
                            };
                            let (dot_rect, _) =
                                ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 3.2, dot_color);
                            ui.add_space(2.0);
                            ui.label(
                                egui::RichText::new(self.status.as_str())
                                    .color(if self.status_error {
                                        danger_text()
                                    } else {
                                        text_muted()
                                    })
                                    .size(12.0),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    if accent_button(ui, tr.save_apply).clicked() {
                                        self.save_now();
                                    }
                                    if ghost_button(ui, tr.reset_defaults).clicked() {
                                        self.confirm_action = Some(ConfirmAction::ResetDefaults);
                                    }
                                },
                            );
                        });
                    });
            });

        // Centered scrollable workspace content (zero outer panel margin so scrollbar hugs the far right edge).
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg_base()))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let outer_pad = 28.0_f32;
                    let max_w = 1040.0_f32;
                    let full_w = ui.available_width();
                    ui.set_min_width(full_w);
                    let inner_avail = (full_w - outer_pad * 2.0).max(200.0);
                    let content_w = inner_avail.min(max_w);
                    let pad_x = ((full_w - content_w) * 0.5).max(outer_pad);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(pad_x);
                        ui.allocate_ui_with_layout(
                            egui::vec2(content_w, 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.set_width(content_w);
                                ui.add_space(22.0);
                                ui.label(
                                    egui::RichText::new(self.tab_title(self.tab))
                                        .size(22.0)
                                        .strong()
                                        .color(text_primary()),
                                );
                                ui.add_space(3.0);
                                ui.label(
                                    egui::RichText::new(self.tab.subtitle())
                                        .size(12.5)
                                        .color(text_muted()),
                                );
                                ui.add_space(18.0);

                                match self.tab {
                                    Tab::General => self.render_general(ui),
                                    Tab::TextFx => self.render_text_fx(ui),
                                    Tab::Language => self.render_language(ui),
                                    Tab::CoverCard => self.render_cover_card(ui),
                                    Tab::ScreenSaver => self.render_screensaver(ui),
                                    Tab::Sources => self.render_sources(ui),
                                    Tab::Integrations => self.render_integrations(ui),
                                    Tab::Zones => {
                                        let mut saved = None;
                                        section_card(ui, tr.game_zones_title, |ui| {
                                            saved = self.zone_editor.show(
                                                ui,
                                                &self.data_dir,
                                                &self.profiles_path,
                                            );
                                        });
                                        if let Some(msg) = saved {
                                            self.status_error = msg.contains("failed");
                                            self.status = msg;
                                        }
                                    }
                                    Tab::CyberLogs => {
                                        let mut changed = false;
                                        let mut feedback = None;
                                        section_card(ui, "Updates", |ui| {
                                            let res = self
                                                .updates
                                                .show(ui, &mut self.cfg.auto_update_check);
                                            changed = res.0;
                                            feedback = res.1;
                                        });
                                        if changed {
                                            self.mark_dirty();
                                        }
                                        if let Some((msg, err)) = feedback {
                                            self.status = msg;
                                            self.status_error = err;
                                        }
                                        ui.add_space(14.0);
                                        section_card(ui, tr.logs_title, |ui| {
                                            let (msg, clear_req) =
                                                self.logs_panel.show(ui, &self.data_dir);
                                            if let Some((text, err)) = msg {
                                                self.status = text;
                                                self.status_error = err;
                                            }
                                            if clear_req {
                                                self.confirm_action =
                                                    Some(ConfirmAction::ClearLogs);
                                            }
                                        });
                                    }
                                }
                                ui.add_space(24.0);
                            },
                        );
                        ui.add_space(pad_x);
                    });
                });
            });

        self.render_confirm_modal(ui);

        // Subtle outer window border.
        let border = ui.ctx().content_rect();
        ui.ctx()
            .layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("kr_window_border"),
            ))
            .rect_stroke(
                border,
                0.0,
                egui::Stroke::new(1.0, border_subtle()),
                egui::StrokeKind::Inside,
            );
    }
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../../assets/icon_64.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

pub fn run_settings_panel() -> i32 {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Kashi Rhythm Settings")
        .with_decorations(false)
        .with_inner_size([1020.0, 680.0])
        .with_min_inner_size([760.0, 520.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    match eframe::run_native(
        "Kashi Rhythm Settings",
        options,
        Box::new(|cc| Ok(Box::new(SettingsApp::new(cc)))),
    ) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("Failed to run settings panel: {err}");
            1
        }
    }
}
