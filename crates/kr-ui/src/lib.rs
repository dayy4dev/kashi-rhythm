mod confirm_modal;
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
mod uninstall;
pub mod updates;
pub mod zone_editor;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use kr_core::config::Config;
use kr_core::ipc::{default_data_dir, send_preview_signal, take_settings_tab};
use kr_core::presets::PresetStore;

use crate::theme::{
    SIDEBAR_WIDTH, accent, accent_btn, accent_button, apply_theme, apply_visuals, bg_base,
    bold_text, border_focus, border_subtle, card_row, danger_ghost_button_sm, danger_text,
    draw_app_icon, draw_nav_icon, ghost_button, group_card, group_card_pad, hairline, is_dark,
    nav_active_bg, nav_hover, section_card, section_label, section_label_with, status_err_dot,
    status_ok_dot, status_warn_dot, surface_sidebar, text_muted, text_primary, text_secondary,
};

pub(crate) use confirm_modal::ConfirmAction;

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
    fn from_arg(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "general" => Some(Tab::General),
            "textfx" | "text-fx" => Some(Tab::TextFx),
            "language" => Some(Tab::Language),
            "notch" | "cover-card" => Some(Tab::CoverCard),
            "screensaver" | "screen-saver" => Some(Tab::ScreenSaver),
            "sources" => Some(Tab::Sources),
            "integrations" => Some(Tab::Integrations),
            "zones" | "game-zones" => Some(Tab::Zones),
            "updates" | "logs" | "updates-logs" => Some(Tab::CyberLogs),
            _ => None,
        }
    }

    fn group(self) -> &'static str {
        match self {
            Tab::General | Tab::TextFx | Tab::Language | Tab::CoverCard => "Appearance",
            Tab::ScreenSaver | Tab::Sources | Tab::Integrations => "Playback",
            Tab::Zones | Tab::CyberLogs => "System",
        }
    }

    fn icon_idx(self) -> u8 {
        match self {
            Tab::General => 0,
            Tab::TextFx => 1,
            Tab::Language => 2,
            Tab::CoverCard => 3,
            Tab::ScreenSaver => 4,
            Tab::Sources => 5,
            Tab::Integrations => 6,
            Tab::Zones => 7,
            Tab::CyberLogs => 8,
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Tab::General => "Presets, overlay layout, and animation behavior.",
            Tab::TextFx => "Tune shadow, soft glow halo, and outline readability.",
            Tab::Language => "App language, pronunciation guides, and lyric translation.",
            Tab::CoverCard => "Customize the notch appearance.",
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
    pub(crate) tr_llm_ui: tabs::language_llm::TranslationLlmUiState,
    pub(crate) discord_icon_draft: String,
    pub(crate) updates: updates::UpdatesState,
    uninstall: uninstall::UninstallState,
    now_playing: now_playing::NowPlayingCard,
    notch_preview: preview::LiveNotchPreview,
    text_fx_preview: preview::LiveTextFxPreview,
    pub(crate) fx_stage_bg: u8,
    pub(crate) confirm_action: Option<ConfirmAction>,
    pub(crate) tab: Tab,
    last_tab_poll: Instant,
    last_cfg_mtime: Option<SystemTime>,
    pub(crate) dirty_since: Option<Instant>,
    last_saved_cfg: Config,
    cfg_undo: Vec<Config>,
    cfg_redo: Vec<Config>,
    pub(crate) status: String,
    pub(crate) status_error: bool,
}

pub(crate) fn file_mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

pub(crate) fn fetch_media_sources() -> Vec<String> {
    kr_platform::current_platform()
        .create_media_session()
        .map(|mut s| s.sources())
        .unwrap_or_default()
}

impl SettingsApp {
    fn new(cc: &eframe::CreationContext<'_>, initial_tab: Option<&str>) -> Self {
        let data_dir = default_data_dir();
        let _ = take_settings_tab(&data_dir);
        let cfg_path = data_dir.join("config.json");
        let profiles_path = data_dir.join("profiles.json");
        let presets_path = data_dir.join("presets.json");
        let presets = PresetStore::load(&presets_path);
        let platform = kr_platform::current_platform();
        let has_saved_theme = std::fs::read_to_string(&cfg_path)
            .ok()
            .is_some_and(|text| text.contains("\"settings_dark\""));
        let mut cfg = Config::load_from_path(&cfg_path);
        if !cfg.translation.llm_api_key.trim().is_empty()
            && platform
                .set_secret(
                    kr_core::config::LLM_API_KEY_SECRET,
                    &cfg.translation.llm_api_key,
                )
                .is_ok()
        {
            cfg.translation.llm_api_key.clear();
            cfg.translation.llm_key_rev = cfg.translation.llm_key_rev.wrapping_add(1);
            let _ = cfg.save_atomic(&cfg_path);
        }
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
        let tr_llm_ui = tabs::language_llm::TranslationLlmUiState::from_settings(&cfg.translation);
        let last_cfg_mtime = file_mtime(&cfg_path);
        let last_saved_cfg = cfg.clone();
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
            tr_llm_ui,
            discord_icon_draft,
            updates,
            uninstall: uninstall::UninstallState::default(),
            now_playing,
            notch_preview: preview::LiveNotchPreview::new(),
            text_fx_preview: preview::LiveTextFxPreview::new(),
            fx_stage_bg: 0,
            confirm_action: None,
            tab: initial_tab.and_then(Tab::from_arg).unwrap_or(Tab::General),
            last_tab_poll: Instant::now(),
            last_cfg_mtime,
            dirty_since: None,
            last_saved_cfg,
            cfg_undo: Vec::new(),
            cfg_redo: Vec::new(),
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
                self.last_cfg_mtime = file_mtime(&self.cfg_path);
                if self.cfg != self.last_saved_cfg {
                    if self.cfg_undo.len() >= 25 {
                        self.cfg_undo.remove(0);
                    }
                    self.cfg_undo.push(self.last_saved_cfg.clone());
                    self.cfg_redo.clear();
                    self.last_saved_cfg = self.cfg.clone();
                }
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

    fn save_without_history(&mut self) {
        self.cfg.clamp();
        if let Err(err) = self.cfg.save_atomic(&self.cfg_path) {
            self.status = format!("Save failed: {err}");
            self.status_error = true;
        } else {
            self.last_cfg_mtime = file_mtime(&self.cfg_path);
            self.last_saved_cfg = self.cfg.clone();
            self.dirty_since = None;
        }
    }

    // Reload external config writes (e.g. Screen Saver right-click menu) so saving another tab does not clobber them.
    fn sync_external_config(&mut self, ctx: &egui::Context) {
        if self.dirty_since.is_some() {
            return;
        }
        let cur_mtime = file_mtime(&self.cfg_path);
        if cur_mtime == self.last_cfg_mtime {
            return;
        }
        self.last_cfg_mtime = cur_mtime;
        let reloaded = Config::load_from_path(&self.cfg_path);
        if reloaded != self.cfg {
            let dark_changed = reloaded.settings_dark != self.cfg.settings_dark;
            let tr_changed = reloaded.translation != self.cfg.translation;
            let discord_icon_changed =
                reloaded.discord.small_image_url != self.cfg.discord.small_image_url;
            self.cfg = reloaded;
            self.last_saved_cfg = self.cfg.clone();
            if tr_changed {
                self.tr_llm_ui.sync_from_settings(&self.cfg.translation);
            }
            if discord_icon_changed {
                self.discord_icon_draft = self.cfg.discord.small_image_url.clone();
            }
            if dark_changed {
                apply_visuals(ctx, self.cfg.settings_dark);
            }
            self.active_preset = self.presets.find_matching(&self.cfg);
        }
    }

    fn handle_undo_redo(&mut self, ui: &egui::Ui) {
        let focused = ui.input(|i| i.focused);
        if !focused || ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let undo_pressed =
            ui.input(|i| i.key_pressed(egui::Key::Z) && i.modifiers.command && !i.modifiers.shift);
        let redo_pressed = ui.input(|i| {
            (i.key_pressed(egui::Key::Y) && i.modifiers.command)
                || (i.key_pressed(egui::Key::Z) && i.modifiers.command && i.modifiers.shift)
        });
        if undo_pressed {
            if self.tab == Tab::Zones && self.zone_editor.can_undo() {
                if let Some(msg) = self.zone_editor.undo(&self.profiles_path) {
                    self.status = msg;
                    self.status_error = false;
                }
            } else if let Some(prev) = self.cfg_undo.pop() {
                let cur = self.cfg.clone();
                let dark_changed = cur.settings_dark != prev.settings_dark;
                self.cfg_redo.push(cur);
                self.cfg = prev;
                self.discord_icon_draft = self.cfg.discord.small_image_url.clone();
                self.tr_llm_ui.sync_from_settings(&self.cfg.translation);
                self.active_preset = self.presets.find_matching(&self.cfg);
                if dark_changed {
                    apply_visuals(ui.ctx(), self.cfg.settings_dark);
                }
                self.save_without_history();
                self.status = "Undone".to_owned();
                self.status_error = false;
            }
        } else if redo_pressed {
            if self.tab == Tab::Zones && self.zone_editor.can_redo() {
                if let Some(msg) = self.zone_editor.redo(&self.profiles_path) {
                    self.status = msg;
                    self.status_error = false;
                }
            } else if let Some(next) = self.cfg_redo.pop() {
                let cur = self.cfg.clone();
                let dark_changed = cur.settings_dark != next.settings_dark;
                self.cfg_undo.push(cur);
                self.cfg = next;
                self.discord_icon_draft = self.cfg.discord.small_image_url.clone();
                self.tr_llm_ui.sync_from_settings(&self.cfg.translation);
                self.active_preset = self.presets.find_matching(&self.cfg);
                if dark_changed {
                    apply_visuals(ui.ctx(), self.cfg.settings_dark);
                }
                self.save_without_history();
                self.status = "Redone".to_owned();
                self.status_error = false;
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
        let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let esc_blocked_before = self.hotkeys_ui.recording_id.is_some()
            || self.tr_llm_ui.has_active_overlay()
            || !matches!(self.preset_dialog, presets_ui::PresetDialog::None)
            || ui.ctx().egui_wants_keyboard_input();
        let mut esc_consumed = false;
        if esc_pressed {
            if self.confirm_action.is_some() {
                self.confirm_action = None;
                esc_consumed = true;
            } else if self.updates.handle_escape() || self.uninstall.handle_escape() {
                esc_consumed = true;
            } else if !matches!(self.preset_dialog, presets_ui::PresetDialog::None) {
                self.preset_dialog = presets_ui::PresetDialog::None;
                esc_consumed = true;
            } else if esc_blocked_before {
                esc_consumed = true;
            }
        }
        self.handle_undo_redo(ui);
        crate::theme::sync_keyboard_nav(ui.ctx());

        let regained_focus = ui.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(true)))
        });
        if regained_focus || self.last_tab_poll.elapsed() >= Duration::from_millis(350) {
            self.last_tab_poll = Instant::now();
            self.sync_external_config(ui.ctx());
            if let Some(name) = take_settings_tab(&self.data_dir)
                && let Some(target) = Tab::from_arg(&name)
            {
                self.tab = target;
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        if let Some((msg, err)) = self.updates.poll() {
            self.status = msg;
            self.status_error = err;
        }
        if self.now_playing.poll(ui.ctx(), &self.data_dir) {
            apply_visuals(ui.ctx(), self.cfg.settings_dark);
        }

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

        egui::Panel::left("kr_sidebar")
            .exact_size(SIDEBAR_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(surface_sidebar())
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ui, |ui| {
                let panel_rect = ui.max_rect();
                let side_right = panel_rect.right() - 0.5;
                ui.painter().line_segment(
                    [
                        egui::pos2(side_right, panel_rect.top()),
                        egui::pos2(side_right, panel_rect.bottom()),
                    ],
                    egui::Stroke::new(1.0, border_subtle()),
                );
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 12,
                        right: 12,
                        top: 14,
                        bottom: 12,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let brand_resp = ui.horizontal(|ui| {
                            ui.add_space(4.0);
                            draw_app_icon(ui, 28.0);
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.label(bold_text("Kashi Rhythm", 13.5, text_primary()));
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

                        ui.add_space(12.0);

                        let card_h_id = egui::Id::unique("kr_np_card_height");
                        let prev_h = ui
                            .ctx()
                            .data(|d| d.get_temp::<f32>(card_h_id))
                            .unwrap_or(114.0);
                        let nav_max_h = (ui.available_height() - prev_h - 10.0).max(120.0);

                        egui::ScrollArea::vertical()
                            .id_salt("kr_nav_scroll")
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                            )
                            .max_height(nav_max_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let groups: &[(&str, &[Tab])] = &[
                                    (
                                        "Appearance",
                                        &[Tab::General, Tab::TextFx, Tab::Language, Tab::CoverCard],
                                    ),
                                    (
                                        "Playback",
                                        &[Tab::ScreenSaver, Tab::Sources, Tab::Integrations],
                                    ),
                                    ("System", &[Tab::Zones, Tab::CyberLogs]),
                                ];
                                for &(group_name, group_tabs) in groups {
                                    ui.horizontal(|ui| {
                                        ui.add_space(10.0);
                                        ui.label(bold_text(group_name, 11.0, text_muted()));
                                    });
                                    ui.add_space(3.0);
                                    for &tab in group_tabs {
                                        let active = self.tab == tab;
                                        let label = self.tab_title(tab);
                                        let desired = egui::vec2(ui.available_width(), 32.0);
                                        let (rect, resp) =
                                            ui.allocate_exact_size(desired, egui::Sense::click());
                                        let activated = resp.clicked()
                                            || (resp.has_focus()
                                                && ui.input(|i| {
                                                    i.key_pressed(egui::Key::Enter)
                                                        || i.key_pressed(egui::Key::Space)
                                                }));
                                        let p = ui.painter();
                                        if active {
                                            p.rect_filled(rect, 9.0, nav_active_bg());
                                        } else if resp.hovered() {
                                            p.rect_filled(rect, 9.0, nav_hover());
                                        }
                                        if crate::theme::show_focus_ring(&resp) {
                                            p.rect_stroke(
                                                rect,
                                                9.0,
                                                egui::Stroke::new(1.5, border_focus()),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                        let icon_rect = egui::Rect::from_center_size(
                                            egui::pos2(rect.left() + 19.0, rect.center().y),
                                            egui::vec2(24.0, 24.0),
                                        );
                                        let (icon_bg, icon_fg) = if active {
                                            let a = if is_dark() { accent() } else { accent_btn() };
                                            let bg = egui::Color32::from_rgba_unmultiplied(
                                                a.r(),
                                                a.g(),
                                                a.b(),
                                                if is_dark() { 42 } else { 30 },
                                            );
                                            (bg, a)
                                        } else if resp.hovered() {
                                            (nav_active_bg(), text_primary())
                                        } else {
                                            (egui::Color32::TRANSPARENT, text_muted())
                                        };
                                        p.rect_filled(icon_rect, 7.0, icon_bg);
                                        draw_nav_icon(
                                            p,
                                            icon_rect.center(),
                                            tab.icon_idx(),
                                            icon_fg,
                                        );

                                        let fg = if active || resp.hovered() {
                                            text_primary()
                                        } else {
                                            text_secondary()
                                        };
                                        let font = if active {
                                            egui::FontId::new(
                                                13.0,
                                                egui::FontFamily::Name("bold".into()),
                                            )
                                        } else {
                                            egui::FontId::proportional(13.0)
                                        };
                                        p.text(
                                            egui::pos2(rect.left() + 39.0, rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            label,
                                            font,
                                            fg,
                                        );
                                        let _ =
                                            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                        if activated {
                                            self.tab = tab;
                                        }
                                        ui.add_space(2.0);
                                    }
                                    ui.add_space(8.0);
                                }
                            });

                        ui.add_space(10.0);
                        let (np_fb, measured_h) = self.now_playing.show(ui, &self.data_dir);
                        if let Some((msg, err)) = np_fb {
                            self.status = msg;
                            self.status_error = err;
                        }
                        let clamped_h = measured_h.clamp(80.0, 160.0);
                        if (clamped_h - prev_h).abs() > 0.5 {
                            ui.ctx().data_mut(|d| d.insert_temp(card_h_id, clamped_h));
                            ui.ctx().request_repaint();
                        }
                    });
            });

        egui::Panel::top("kr_window_strip")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(bg_base()))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let crumb = format!("{} / {}", self.tab.group(), self.tab_title(self.tab));
                if title_bar::show(ui, self.cfg.settings_dark, &crumb) {
                    self.cfg.settings_dark = !self.cfg.settings_dark;
                    apply_visuals(ui.ctx(), self.cfg.settings_dark);
                    self.mark_dirty();
                }
                hairline(ui);
            });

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
                                status_err_dot()
                            } else if self.dirty_since.is_some() {
                                status_warn_dot()
                            } else {
                                status_ok_dot()
                            };
                            let (dot_rect, _) =
                                ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 3.2, dot_color);
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(self.status.as_str())
                                        .color(if self.status_error {
                                            danger_text()
                                        } else {
                                            text_muted()
                                        })
                                        .size(12.0),
                                )
                                .truncate(),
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

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg_base()))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let full_w = ui.available_width();
                let full_h = ui.available_height().max(240.0);
                let outer_pad = if full_w < 640.0 { 16.0_f32 } else { 28.0_f32 };
                let max_w = 920.0_f32;
                let inner_avail = (full_w - outer_pad * 2.0).max(200.0);
                let content_w = inner_avail.min(max_w);
                let pad_x = ((full_w - content_w) * 0.5).max(outer_pad);
                let page_title = self.tab_title(self.tab);
                let page_subtitle = self.tab.subtitle();

                let content_rect = egui::Rect::from_min_size(
                    egui::pos2(ui.cursor().left() + pad_x, ui.cursor().top()),
                    egui::vec2(content_w, full_h),
                );
                let mut content_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(content_rect)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                content_ui.set_width(content_w);
                content_ui.set_height(full_h);
                let page_header = |ui: &mut egui::Ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(16.0);
                    ui.label(bold_text(page_title, 26.0, text_primary()));
                    ui.add_space(3.0);
                    ui.label(
                        egui::RichText::new(page_subtitle)
                            .size(13.0)
                            .color(text_muted()),
                    );
                    ui.add_space(16.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                };

                if self.tab == Tab::TextFx {
                    page_header(&mut content_ui);
                    self.render_text_fx(&mut content_ui);
                    ui.allocate_space(egui::vec2(full_w, full_h));
                    return;
                }

                let body_h = content_ui.available_height().max(200.0);
                egui::ScrollArea::vertical()
                    .id_salt(("kr_tab_scroll", self.tab as u8))
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .max_height(body_h)
                    .auto_shrink([false, true])
                    .show(&mut content_ui, |ui| {
                        ui.set_width(content_w);
                        page_header(ui);

                        match self.tab {
                                    Tab::General => self.render_general(ui),
                                    Tab::TextFx => self.render_text_fx(ui),
                                    Tab::Language => self.render_language(ui),
                                    Tab::CoverCard => self.render_cover_card(ui),
                                    Tab::ScreenSaver => self.render_screensaver(ui),
                                    Tab::Sources => self.render_sources(ui),
                                    Tab::Integrations => self.render_integrations(ui),
                                    Tab::Zones => {
                                        let mut z_out = zone_editor::ZoneEditorOutput::default();
                                        section_card(ui, tr.game_zones_title, |ui| {
                                            z_out = self.zone_editor.show(
                                                ui,
                                                &self.data_dir,
                                                &self.profiles_path,
                                                self.cfg.mode,
                                                self.cfg.edit_allow_bottom,
                                            );
                                        });
                                        if z_out.switch_to_edit {
                                            self.cfg.mode = kr_core::config::DisplayMode::Edit;
                                            self.mark_dirty();
                                        }
                                        if let Some(action) = z_out.request_confirm {
                                            self.confirm_action = Some(action);
                                        }
                                        if let Some(msg) = z_out.status {
                                            self.status_error = msg.contains("failed");
                                            self.status = msg;
                                        }
                                    }
                                    Tab::CyberLogs => {
                                        let mut changed = false;
                                        let mut feedback = None;
                                        section_label(ui, "Updates", None);
                                        group_card(ui, |ui| {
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
                                        ui.add_space(18.0);
                                        let mut log_refresh = false;
                                        let mut log_copy = false;
                                        let mut log_clear = false;
                                        section_label_with(ui, tr.logs_title, |ui| {
                                            if crate::theme::danger_ghost_button_sm(ui, "Clear Log")
                                                .clicked()
                                            {
                                                log_clear = true;
                                            }
                                            if crate::theme::ghost_button_sm(ui, "Copy Log Path")
                                                .clicked()
                                            {
                                                log_copy = true;
                                            }
                                            if crate::theme::ghost_button_sm(ui, "Refresh")
                                                .clicked()
                                            {
                                                log_refresh = true;
                                            }
                                        });
                                        if log_refresh {
                                            self.logs_panel.refresh_logs(&self.data_dir);
                                        }
                                        if log_copy {
                                            let p = kr_core::logs::log_path(&self.data_dir);
                                            ui.ctx().copy_text(p.display().to_string());
                                            self.status = "Log path copied".to_owned();
                                            self.status_error = false;
                                        }
                                        if log_clear {
                                            self.confirm_action = Some(ConfirmAction::ClearLogs);
                                        }
                                        group_card_pad(ui, |ui| {
                                            self.logs_panel.show_body(ui, &self.data_dir);
                                        });
                                        ui.add_space(18.0);
                                        let cache_dir = self.data_dir.join("cache");
                                        let cache_id = egui::Id::unique("kr_cache_stats");
                                        let (cached_count, cached_bytes) = ui
                                            .ctx()
                                            .data(|d| {
                                                d.get_temp::<(Instant, usize, u64)>(cache_id)
                                            })
                                            .filter(|(at, _, _)| {
                                                at.elapsed() < Duration::from_secs(3)
                                            })
                                            .map(|(_, c, b)| (c, b))
                                            .unwrap_or_else(|| {
                                                let (c, b) =
                                                    kr_core::lyrics::cache::cache_stats(&cache_dir);
                                                ui.ctx().data_mut(|d| {
                                                    d.insert_temp(cache_id, (Instant::now(), c, b));
                                                });
                                                (c, b)
                                            });
                                        section_label(ui, "Lyrics Cache", None);
                                        let size_kb = cached_bytes as f64 / 1024.0;
                                        let summary = if cached_count == 0 {
                                            "Tracks are fetched fresh next time they play. Cache is empty.".to_owned()
                                        } else {
                                            format!(
                                                "Tracks are fetched fresh next time they play. {cached_count} cached track(s) ({size_kb:.1} KB)"
                                            )
                                        };
                                        group_card(ui, |ui| {
                                            card_row(
                                                ui,
                                                "Delete all cached lyrics and translations",
                                                Some(&summary),
                                                |ui| {
                                                    if ui
                                                        .add_enabled_ui(cached_count > 0, |ui| {
                                                            danger_ghost_button_sm(
                                                                ui,
                                                                "Clear Lyrics Cache",
                                                            )
                                                        })
                                                        .inner
                                                        .clicked()
                                                    {
                                                        self.confirm_action =
                                                            Some(ConfirmAction::ClearLyricsCache);
                                                    }
                                                },
                                            );
                                        });
                                        ui.add_space(18.0);
                                        self.uninstall.show_card(ui);
                                    }
                                }
                                ui.add_space(24.0);
                    });
                ui.allocate_space(egui::vec2(full_w, full_h));
            });

        let has_confirm = self.confirm_action.is_some();
        self.render_confirm_modal(ui);
        if !has_confirm {
            if self.updates.show_modals(ui) {
                self.tab = Tab::CyberLogs;
            }
            if let Some(err) = self.uninstall.show_modal(ui, &self.data_dir) {
                self.status = err;
                self.status_error = true;
            }
        }
        if esc_pressed && !esc_consumed && !crate::theme::escape_consumed_this_frame(ui.ctx()) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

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
    run_settings_panel_tab(None)
}

pub fn run_settings_panel_tab(initial_tab: Option<&str>) -> i32 {
    let initial_tab = initial_tab.map(str::to_owned);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Kashi Rhythm Settings")
        .with_decorations(false)
        .with_inner_size([1100.0, 740.0])
        .with_min_inner_size([980.0, 700.0]);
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
        Box::new(move |cc| Ok(Box::new(SettingsApp::new(cc, initial_tab.as_deref())))),
    ) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("Failed to run settings panel: {err}");
            1
        }
    }
}
