mod i18n;
pub mod logs_panel;
pub mod position_editor;
mod presets_ui;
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
    EMBER_ORANGE, PILL_RADIUS, apply_theme, apply_visuals, bg_color, filled_pill_button, hairline,
    hairline_color, ink_color, muted_color, outline_pill_button, section_card,
};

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
    Zones,
    CyberLogs,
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
    pub(crate) updates: updates::UpdatesState,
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
        let cfg = Config::load_from_path(&cfg_path);
        let active_preset = presets.find_matching(&cfg);
        apply_theme(&cc.egui_ctx, cfg.settings_dark);
        let platform = kr_platform::current_platform();
        let monitors = platform.monitors();
        let installed_fonts = platform.list_fonts();
        let detected_sources = fetch_media_sources();
        let zone_editor = zone_editor::ZoneEditorState::load(&profiles_path);
        let mut updates = updates::UpdatesState::default();
        updates.maybe_auto_check(cfg.auto_update_check);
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
            updates,
            tab: Tab::General,
            dirty_since: None,
            status: "Ready".to_owned(),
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
}

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if let Some((msg, err)) = self.updates.poll() {
            self.status = msg;
            self.status_error = err;
        }
        if let Some(since) = self.dirty_since
            && since.elapsed() >= Duration::from_millis(120)
        {
            self.save_now();
        } else if self.dirty_since.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }

        let tr = self.tr();
        title_bar::edge_resize(ui.ctx());

        let bg = bg_color();
        let ink = ink_color();
        let muted = muted_color();
        let line = hairline_color();

        egui::Panel::top("kr_header")
            .frame(egui::Frame::new().fill(bg))
            .show(ui, |ui| {
                if title_bar::show(ui, self.cfg.settings_dark) {
                    self.cfg.settings_dark = !self.cfg.settings_dark;
                    apply_visuals(ui.ctx(), self.cfg.settings_dark);
                    self.mark_dirty();
                }
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 24,
                        right: 24,
                        top: 12,
                        bottom: 12,
                    })
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                            for (tab, label) in [
                                (Tab::General, tr.tab_general),
                                (Tab::TextFx, tr.tab_text_fx),
                                (Tab::Language, tr.tab_language),
                                (Tab::CoverCard, tr.tab_cover_card),
                                (Tab::ScreenSaver, "Screen Saver"),
                                (Tab::Sources, tr.tab_sources),
                                (Tab::Zones, tr.tab_zones),
                                (Tab::CyberLogs, tr.tab_cyber_logs),
                            ] {
                                let active = self.tab == tab;
                                let btn = egui::Button::new(
                                    egui::RichText::new(label).size(13.0).color(if active {
                                        bg
                                    } else {
                                        muted
                                    }),
                                )
                                .fill(if active {
                                    ink
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .stroke(egui::Stroke::new(1.0, if active { ink } else { line }))
                                .min_size(egui::vec2(0.0, 30.0))
                                .corner_radius(PILL_RADIUS);
                                if ui.add(btn).clicked() {
                                    self.tab = tab;
                                }
                            }
                        });
                    });
                hairline(ui);
            });

        egui::Panel::bottom("kr_footer")
            .frame(
                egui::Frame::new()
                    .fill(bg)
                    .inner_margin(egui::Margin::symmetric(24, 14)),
            )
            .show(ui, |ui| {
                hairline(ui);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let status_color = if self.status_error {
                        EMBER_ORANGE
                    } else {
                        muted
                    };
                    let display_status = if self.status == "Ready" {
                        tr.ready
                    } else {
                        self.status.as_str()
                    };
                    ui.label(
                        egui::RichText::new(display_status)
                            .color(status_color)
                            .size(12.5),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if filled_pill_button(ui, tr.save_apply).clicked() {
                            self.save_now();
                        }
                        if outline_pill_button(ui, tr.reset_defaults).clicked() {
                            let keep_lang = self.cfg.lang.clone();
                            self.cfg = Config::default();
                            self.cfg.lang = keep_lang;
                            self.save_now();
                            self.status = self.tr().saved.to_owned();
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(bg)
                    .inner_margin(egui::Margin::symmetric(24, 16)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::General => self.render_general(ui),
                    Tab::TextFx => self.render_text_fx(ui),
                    Tab::Language => self.render_language(ui),
                    Tab::CoverCard => self.render_cover_card(ui),
                    Tab::ScreenSaver => self.render_screensaver(ui),
                    Tab::Sources => self.render_sources(ui),
                    Tab::Zones => {
                        let mut saved = None;
                        section_card(ui, tr.game_zones_title, |ui| {
                            saved = self
                                .zone_editor
                                .show(ui, &self.data_dir, &self.profiles_path);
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
                            let res = self.updates.show(ui, &mut self.cfg.auto_update_check);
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
                        ui.add_space(12.0);
                        section_card(ui, tr.logs_title, |ui| {
                            if let Some((msg, err)) = self.logs_panel.show(ui, &self.data_dir) {
                                self.status = msg;
                                self.status_error = err;
                            }
                        });
                    }
                });
            });

        let border = ui.ctx().content_rect();
        ui.ctx()
            .layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("kr_window_border"),
            ))
            .rect_stroke(
                border,
                0.0,
                egui::Stroke::new(1.0, crate::theme::border_color()),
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
        .with_inner_size([780.0, 640.0])
        .with_min_inner_size([620.0, 480.0]);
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
