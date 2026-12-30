mod canvas;

use std::path::Path;
use std::time::SystemTime;

use kr_core::config::{Config, DisplayMode};
use kr_core::profiles::{ForbiddenZone, GameProfile, ProfileStore, capture_path};

use self::canvas::{CanvasState, DragMode, MIN_ZONE_SIZE, draw_canvas, round3};
use crate::ConfirmAction;
use crate::theme::{
    accent_button_sm, border_subtle, danger_text, ghost_button_sm, kbd_badge, surface_elevated,
    text_muted, text_primary, text_secondary, warn,
};

const MAX_UNDO: usize = 20;

#[derive(Default)]
pub struct ZoneEditorOutput {
    pub status: Option<String>,
    pub switch_to_edit: bool,
    pub(crate) request_confirm: Option<ConfirmAction>,
}

const HUD_PRESETS: &[(&str, &str, f32, f32, f32, f32)] = &[
    ("Top-Left", "Top-Left HUD", 0.02, 0.03, 0.22, 0.20),
    ("Top-Right", "Minimap", 0.76, 0.03, 0.22, 0.24),
    ("Bottom-Left", "Chat / Party", 0.02, 0.68, 0.26, 0.28),
    ("Bottom-Center", "Hotbar", 0.30, 0.80, 0.40, 0.17),
    ("Bottom-Right", "Bottom-Right HUD", 0.76, 0.72, 0.22, 0.25),
];

pub struct ZoneEditorState {
    pub profiles: ProfileStore,
    pub selected_key: String,
    pub selected_zone: Option<usize>,
    pub new_exe: String,
    running_apps: Vec<(String, String)>,
    undo_stack: Vec<Vec<ForbiddenZone>>,
    redo_stack: Vec<Vec<ForbiddenZone>>,
    drag: Option<DragMode>,
    drag_offset: egui::Vec2,
    create_origin: egui::Pos2,
    create_current: egui::Pos2,
    bg_texture: Option<egui::TextureHandle>,
    bg_loaded_key: String,
    bg_loaded_mtime: Option<SystemTime>,
    advanced_open: bool,
}

impl ZoneEditorState {
    pub fn load(path: &Path) -> Self {
        let profiles = ProfileStore::load_or_create(path);
        Self {
            profiles,
            selected_key: "jeu_inconnu".to_owned(),
            selected_zone: None,
            new_exe: String::new(),
            running_apps: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            drag: None,
            drag_offset: egui::Vec2::ZERO,
            create_origin: egui::Pos2::ZERO,
            create_current: egui::Pos2::ZERO,
            bg_texture: None,
            bg_loaded_key: String::new(),
            bg_loaded_mtime: None,
            advanced_open: false,
        }
    }

    fn current_profile_mut(&mut self) -> &mut GameProfile {
        match self.selected_key.as_str() {
            "jeu_inconnu" => &mut self.profiles.jeu_inconnu,
            "bureau" => &mut self.profiles.bureau,
            key => self.profiles.jeux.entry(key.to_owned()).or_default(),
        }
    }

    fn is_custom_profile(&self) -> bool {
        self.selected_key != "jeu_inconnu" && self.selected_key != "bureau"
    }

    pub(crate) fn delete_selected_profile(&mut self, profiles_path: &Path) -> Option<String> {
        if !self.is_custom_profile() {
            return None;
        }
        let removed = self.selected_key.clone();
        self.profiles.jeux.remove(&removed);
        self.selected_key = "jeu_inconnu".to_owned();
        self.selected_zone = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.drag = None;
        match self.profiles.save_atomic(profiles_path) {
            Ok(()) => Some(format!("Deleted profile {removed}")),
            Err(err) => Some(format!("Save zones failed: {err}")),
        }
    }

    pub(crate) fn clear_zones(&mut self, profiles_path: &Path) -> Option<String> {
        let snap = self.current_profile_mut().zones_interdites.clone();
        if snap.is_empty() {
            return None;
        }
        self.push_undo(snap);
        self.current_profile_mut().zones_interdites.clear();
        self.selected_zone = None;
        self.save_profiles(profiles_path)
    }

    fn all_keys(&self) -> Vec<(String, String)> {
        let mut out = vec![
            (
                "jeu_inconnu".to_owned(),
                "Unknown game (fullscreen)".to_owned(),
            ),
            ("bureau".to_owned(), "Desktop".to_owned()),
        ];
        for (exe, prof) in &self.profiles.jeux {
            let label = if prof.name.is_empty() {
                exe.clone()
            } else {
                format!("{} ({exe})", prof.name)
            };
            out.push((exe.clone(), label));
        }
        out
    }

    fn push_undo(&mut self, snapshot: Vec<ForbiddenZone>) {
        if self.undo_stack.len() >= MAX_UNDO {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo(&mut self, profiles_path: &Path) -> Option<String> {
        let prev = self.undo_stack.pop()?;
        let cur = self.current_profile_mut().zones_interdites.clone();
        self.redo_stack.push(cur);
        self.current_profile_mut().zones_interdites = prev;
        self.selected_zone = None;
        self.save_profiles(profiles_path)
            .map(|_| "Undid zone change".to_owned())
    }

    pub fn redo(&mut self, profiles_path: &Path) -> Option<String> {
        let next = self.redo_stack.pop()?;
        let cur = self.current_profile_mut().zones_interdites.clone();
        self.undo_stack.push(cur);
        self.current_profile_mut().zones_interdites = next;
        self.selected_zone = None;
        self.save_profiles(profiles_path)
            .map(|_| "Redid zone change".to_owned())
    }

    fn save_profiles(&self, profiles_path: &Path) -> Option<String> {
        match self.profiles.save_atomic(profiles_path) {
            Ok(()) => Some("Saved zones automatically".to_owned()),
            Err(err) => Some(format!("Save zones failed: {err}")),
        }
    }

    fn select_or_create_exe(&mut self, raw: &str, profiles_path: &Path) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let exe = if trimmed.to_ascii_lowercase().ends_with(".exe") {
            trimmed.to_owned()
        } else {
            format!("{trimmed}.exe")
        };
        let display = exe
            .strip_suffix(".exe")
            .or_else(|| exe.strip_suffix(".EXE"))
            .unwrap_or(&exe)
            .to_owned();
        self.profiles
            .jeux
            .entry(exe.clone())
            .or_insert_with(|| GameProfile {
                name: display,
                zones_interdites: Vec::new(),
                ..Default::default()
            });
        self.selected_key = exe;
        self.selected_zone = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.drag = None;
        self.save_profiles(profiles_path)
    }

    fn ensure_preview_texture(&mut self, ctx: &egui::Context, data_dir: &Path) {
        let path = capture_path(data_dir, &self.selected_key);
        let mtime = std::fs::metadata(&path)
            .ok()
            .and_then(|m| m.modified().ok());
        if self.bg_loaded_key == self.selected_key && self.bg_loaded_mtime == mtime {
            return;
        }
        self.bg_loaded_key = self.selected_key.clone();
        self.bg_loaded_mtime = mtime;
        self.bg_texture = None;
        if mtime.is_none() {
            return;
        }
        if let Ok(img) = image::open(&path) {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            self.bg_texture = Some(ctx.load_texture(
                "kr_zone_preview_bg",
                color_img,
                egui::TextureOptions::LINEAR,
            ));
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        data_dir: &Path,
        profiles_path: &Path,
        cfg: &Config,
    ) -> ZoneEditorOutput {
        let display_mode = cfg.mode;
        let edit_allow_bottom = cfg.edit_allow_bottom;
        let screen_key = cfg.screen.as_str();
        let hotkeys = &cfg.hotkeys;
        self.ensure_preview_texture(ui.ctx(), data_dir);

        let mut out = ZoneEditorOutput::default();
        let mut need_save = false;

        ui.label(
            egui::RichText::new(
                "1. Choose app   ->   2. Capture screen   ->   3. Drag on preview to block HUD",
            )
            .size(11.5)
            .color(text_muted()),
        );
        if display_mode != DisplayMode::Edit {
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(surface_elevated())
                .stroke(egui::Stroke::new(1.0, border_subtle()))
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "Game Zones only apply in Edit mode (currently {display_mode:?})."
                            ))
                            .size(11.5)
                            .color(warn()),
                        );
                        if accent_button_sm(ui, "Switch to Edit").clicked() {
                            out.switch_to_edit = true;
                        }
                    });
                });
        }
        ui.add_space(12.0);
        let keys = self.all_keys();
        let current_label = keys
            .iter()
            .find(|(k, _)| k == &self.selected_key)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| self.selected_key.clone());

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            ui.label("App:");
            let sel_w = ui.available_width().clamp(130.0, 220.0);
            egui::ComboBox::from_id_salt("zone_profile_select")
                .selected_text(current_label)
                .width(sel_w)
                .show_ui(ui, |ui| {
                    for (key, label) in &keys {
                        if ui
                            .selectable_value(&mut self.selected_key, key.clone(), label)
                            .changed()
                        {
                            self.selected_zone = None;
                            self.undo_stack.clear();
                            self.redo_stack.clear();
                            self.drag = None;
                        }
                    }
                });
            let apps_resp = egui::ComboBox::from_id_salt("zone_pick_running")
                .selected_text("Pick Running App")
                .width(145.0)
                .show_ui(ui, |ui| {
                    if self.running_apps.is_empty() {
                        ui.label(
                            egui::RichText::new("No apps detected")
                                .size(11.5)
                                .color(text_muted()),
                        );
                    }
                    let apps = self.running_apps.clone();
                    for (exe, title) in apps {
                        let short = if title.chars().count() > 28 {
                            let s: String = title.chars().take(27).collect();
                            format!("{s}...")
                        } else {
                            title
                        };
                        if ui
                            .selectable_label(false, format!("{short} ({exe})"))
                            .clicked()
                            && let Some(msg) = self.select_or_create_exe(&exe, profiles_path)
                        {
                            out.status = Some(msg);
                        }
                    }
                });
            if apps_resp.response.clicked() {
                self.running_apps = kr_platform::current_platform().running_apps();
            }
            if self.is_custom_profile() && ghost_button_sm(ui, "Delete Profile").clicked() {
                out.request_confirm = Some(ConfirmAction::DeleteZoneProfile);
            }
        });

        if self.is_custom_profile() {
            let exe_key = self.selected_key.clone();
            if let Some(prof) = self.profiles.jeux.get_mut(&exe_key) {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                    ui.label(
                        egui::RichText::new("Profile name:")
                            .size(11.5)
                            .color(text_muted()),
                    );
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut prof.name)
                                .desired_width(180.0)
                                .margin(egui::Margin::symmetric(8, 4)),
                        )
                        .lost_focus()
                    {
                        need_save = true;
                    }
                    ui.label(
                        egui::RichText::new(format!("({exe_key})"))
                            .size(11.5)
                            .color(text_muted()),
                    );
                });
            }
        }

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            if ghost_button_sm(ui, "Capture Screen").clicked() {
                out.status = Some(self.capture_preview(ui.ctx(), data_dir, screen_key));
            }
            if ui
                .add_enabled_ui(self.can_undo(), |ui| ghost_button_sm(ui, "Undo"))
                .inner
                .clicked()
                && let Some(msg) = self.undo(profiles_path)
            {
                out.status = Some(msg);
            }
            if ui
                .add_enabled_ui(self.can_redo(), |ui| ghost_button_sm(ui, "Redo"))
                .inner
                .clicked()
                && let Some(msg) = self.redo(profiles_path)
            {
                out.status = Some(msg);
            }
            if ghost_button_sm(ui, "Reload").clicked() {
                self.profiles = ProfileStore::load_or_create(profiles_path);
                if self.selected_key != "jeu_inconnu"
                    && self.selected_key != "bureau"
                    && !self.profiles.jeux.contains_key(&self.selected_key)
                {
                    self.selected_key = "jeu_inconnu".to_owned();
                }
                self.bg_loaded_mtime = None;
                self.selected_zone = None;
                self.undo_stack.clear();
                self.redo_stack.clear();
                out.status = Some("Reloaded profiles.json".to_owned());
            }
            let has_zones = !self.current_profile_mut().zones_interdites.is_empty();
            if ui
                .add_enabled_ui(has_zones, |ui| ghost_button_sm(ui, "Clear All"))
                .inner
                .clicked()
            {
                out.request_confirm = Some(ConfirmAction::ClearZones);
            }
            ui.add_space(8.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.new_exe)
                    .desired_width(130.0)
                    .margin(egui::Margin::symmetric(8, 5))
                    .hint_text("MyGame.exe"),
            );
            if ghost_button_sm(ui, "+ Add .exe").clicked() {
                let raw = self.new_exe.clone();
                if let Some(msg) = self.select_or_create_exe(&raw, profiles_path) {
                    self.new_exe.clear();
                    out.status = Some(msg);
                }
            }
        });

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
            ui.label(
                egui::RichText::new("Quick presets:")
                    .size(11.5)
                    .color(text_muted()),
            );
            for &(label, name, x, y, l, h) in HUD_PRESETS {
                if ghost_button_sm(ui, label).clicked() {
                    let snap = self.current_profile_mut().zones_interdites.clone();
                    self.push_undo(snap);
                    let prof = self.current_profile_mut();
                    prof.zones_interdites.push(ForbiddenZone {
                        name: name.to_owned(),
                        x,
                        y,
                        l,
                        h,
                    });
                    self.selected_zone = Some(prof.zones_interdites.len() - 1);
                    need_save = true;
                }
            }
        });

        ui.add_space(8.0);
        let bg_ref = self.bg_texture.as_ref();
        let prof = match self.selected_key.as_str() {
            "jeu_inconnu" => &mut self.profiles.jeu_inconnu,
            "bureau" => &mut self.profiles.bureau,
            key => self.profiles.jeux.entry(key.to_owned()).or_default(),
        };
        let canvas_res = draw_canvas(
            ui,
            CanvasState {
                zones: &mut prof.zones_interdites,
                selected_zone: &mut self.selected_zone,
                drag: &mut self.drag,
                drag_offset: &mut self.drag_offset,
                create_origin: &mut self.create_origin,
                create_current: &mut self.create_current,
                bg_texture: bg_ref,
                edit_allow_bottom,
            },
        );
        if let Some(snap) = canvas_res.push_undo_snapshot {
            self.push_undo(snap);
        }
        if canvas_res.committed {
            need_save = true;
        }
        let _ = canvas_res.changed_now;

        if !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
            && let Some(idx) = self.selected_zone
            && idx < self.current_profile_mut().zones_interdites.len()
        {
            let snap = self.current_profile_mut().zones_interdites.clone();
            self.push_undo(snap);
            self.current_profile_mut().zones_interdites.remove(idx);
            self.selected_zone = None;
            need_save = true;
        }

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            ui.label(
                egui::RichText::new("In-game:")
                    .size(11.5)
                    .color(text_muted()),
            );
            let shortcut_for = |id: &str, fallback: &str| -> String {
                hotkeys
                    .get(id)
                    .filter(|s| !s.trim().is_empty())
                    .cloned()
                    .or_else(|| {
                        kr_platform::traits::default_hotkeys()
                            .into_iter()
                            .find(|b| b.id == id)
                            .map(|b| b.shortcut)
                    })
                    .unwrap_or_else(|| fallback.to_owned())
            };
            let capture_key = shortcut_for("capture", "Ctrl+Alt+E");
            let zones_key = shortcut_for("zones", "Ctrl+Alt+Z");
            kbd_badge(ui, &capture_key);
            ui.label(
                egui::RichText::new("capture HUD,")
                    .size(11.5)
                    .color(text_muted()),
            );
            kbd_badge(ui, &zones_key);
            ui.label(
                egui::RichText::new("preview. Auto-saves on every change.")
                    .size(11.5)
                    .color(text_muted()),
            );
        });

        let mut delete_idx = None;
        let mut sel = self.selected_zone;
        let zones_snapshot: Vec<String> = self
            .current_profile_mut()
            .zones_interdites
            .iter()
            .map(|z| z.name.clone())
            .collect();
        if !zones_snapshot.is_empty() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                for (i, name) in zones_snapshot.iter().enumerate() {
                    let is_sel = sel == Some(i);
                    let (clicked, deleted) = draw_zone_chip(ui, name, is_sel);
                    if deleted {
                        delete_idx = Some(i);
                    } else if clicked {
                        sel = Some(i);
                    }
                }
            });
        }
        self.selected_zone = sel;

        let mut adv_open = self.advanced_open;
        if let Some(idx) = self.selected_zone
            && let Some(z) = self.current_profile_mut().zones_interdites.get_mut(idx)
        {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
                ui.label("Selected:");
                if ui
                    .add(egui::TextEdit::singleline(&mut z.name).desired_width(150.0))
                    .lost_focus()
                {
                    need_save = true;
                }
                if ghost_button_sm(ui, "Delete Zone").clicked() {
                    delete_idx = Some(idx);
                }
            });
            ui.add_space(6.0);
            if advanced_toggle_header(ui, adv_open) {
                adv_open = !adv_open;
            }
            if adv_open {
                ui.add_space(4.0);
                let mut x_pct = z.x * 100.0;
                let mut y_pct = z.y * 100.0;
                let mut w_pct = z.l * 100.0;
                let mut h_pct = z.h * 100.0;
                let min_pct = MIN_ZONE_SIZE * 100.0;
                let mut changed = false;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut x_pct)
                                .range(0.0..=100.0)
                                .speed(0.5)
                                .prefix("X: ")
                                .suffix("%"),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut y_pct)
                                .range(0.0..=100.0)
                                .speed(0.5)
                                .prefix("Y: ")
                                .suffix("%"),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut w_pct)
                                .range(min_pct..=100.0)
                                .speed(0.5)
                                .prefix("W: ")
                                .suffix("%"),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut h_pct)
                                .range(min_pct..=100.0)
                                .speed(0.5)
                                .prefix("H: ")
                                .suffix("%"),
                        )
                        .changed();
                });
                if changed {
                    let nl = round3((w_pct / 100.0).clamp(MIN_ZONE_SIZE, 1.0));
                    let nh = round3((h_pct / 100.0).clamp(MIN_ZONE_SIZE, 1.0));
                    z.l = nl;
                    z.h = nh;
                    z.x = round3((x_pct / 100.0).clamp(0.0, (1.0 - nl).max(0.0)));
                    z.y = round3((y_pct / 100.0).clamp(0.0, (1.0 - nh).max(0.0)));
                    need_save = true;
                }
            }
        }
        self.advanced_open = adv_open;

        if let Some(idx) = delete_idx
            && idx < self.current_profile_mut().zones_interdites.len()
        {
            let snap = self.current_profile_mut().zones_interdites.clone();
            self.push_undo(snap);
            self.current_profile_mut().zones_interdites.remove(idx);
            self.selected_zone = None;
            need_save = true;
        }

        if need_save && let Some(msg) = self.save_profiles(profiles_path) {
            out.status = Some(msg);
        }

        out
    }

    fn capture_preview(
        &mut self,
        ctx: &egui::Context,
        data_dir: &Path,
        screen_key: &str,
    ) -> String {
        let platform = kr_platform::current_platform();
        let mons = platform.monitors();
        let rect = mons
            .iter()
            .find(|m| !screen_key.is_empty() && m.key == screen_key)
            .or_else(|| mons.iter().find(|m| m.primary))
            .or_else(|| mons.first())
            .map(|m| m.rect)
            .unwrap_or(kr_platform::WindowRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            });
        match platform.capture_screen(rect).and_then(|(w, h, rgba)| {
            let img = image::RgbaImage::from_raw(w, h, rgba)
                .ok_or_else(|| "Invalid capture buffer".to_owned())?;
            let dyn_img = image::DynamicImage::ImageRgba8(img);
            let scaled = if w > 1280 {
                let nh = ((h as f64) * 1280.0 / (w as f64)).round().max(1.0) as u32;
                dyn_img.resize_exact(1280, nh, image::imageops::FilterType::Triangle)
            } else {
                dyn_img
            };
            let dest = capture_path(data_dir, &self.selected_key);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("create captures dir failed: {e}"))?;
            }
            scaled
                .to_rgb8()
                .save_with_format(&dest, image::ImageFormat::Jpeg)
                .map_err(|e| format!("save capture failed: {e}"))
        }) {
            Ok(()) => {
                self.bg_loaded_mtime = None;
                self.ensure_preview_texture(ctx, data_dir);
                format!("Captured preview for {}", self.selected_key)
            }
            Err(err) => format!("Capture failed: {err}"),
        }
    }
}

fn draw_zone_chip(ui: &mut egui::Ui, name: &str, selected: bool) -> (bool, bool) {
    let font = egui::FontId::proportional(11.5);
    let galley = ui.painter().layout_no_wrap(
        name.to_owned(),
        font,
        if selected {
            crate::theme::bg_base()
        } else {
            text_secondary()
        },
    );
    let pad_l = 11.0;
    let pad_r = 6.0;
    let gap = 5.0;
    let del_size = 16.0;
    let h = 24.0;
    let w = pad_l + galley.size().x + gap + del_size + pad_r;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let del_rect = egui::Rect::from_center_size(
        egui::pos2(rect.right() - pad_r - del_size * 0.5, rect.center().y),
        egui::vec2(del_size, del_size),
    );
    let ptr = resp.hover_pos();
    let hover_del = ptr.is_some_and(|p| del_rect.expand(2.0).contains(p));
    let hover_chip = resp.hovered();
    if hover_chip {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let fill = if selected {
        text_primary()
    } else if hover_chip && !hover_del {
        crate::theme::nav_hover()
    } else {
        surface_elevated()
    };
    let fg = if selected {
        crate::theme::bg_base()
    } else {
        text_secondary()
    };
    let painter = ui.painter();
    painter.rect_filled(rect, h * 0.5, fill);
    painter.rect_stroke(
        rect,
        h * 0.5,
        egui::Stroke::new(1.0, border_subtle()),
        egui::StrokeKind::Inside,
    );
    let text_pos = egui::pos2(rect.left() + pad_l, rect.center().y - galley.size().y * 0.5);
    painter.galley(text_pos, galley, fg);

    let x_color = if hover_del {
        painter.circle_filled(
            del_rect.center(),
            del_size * 0.48,
            egui::Color32::from_rgba_unmultiplied(235, 80, 80, if selected { 45 } else { 55 }),
        );
        danger_text()
    } else if selected {
        fg.linear_multiply(0.75)
    } else {
        text_muted()
    };
    let c = del_rect.center();
    let r = 3.2;
    let stroke = egui::Stroke::new(1.4, x_color);
    painter.line_segment(
        [egui::pos2(c.x - r, c.y - r), egui::pos2(c.x + r, c.y + r)],
        stroke,
    );
    painter.line_segment(
        [egui::pos2(c.x + r, c.y - r), egui::pos2(c.x - r, c.y + r)],
        stroke,
    );

    if resp.clicked() {
        let on_del = resp
            .interact_pointer_pos()
            .is_some_and(|p| del_rect.expand(3.0).contains(p));
        if on_del {
            return (false, true);
        }
        return (true, false);
    }
    (false, false)
}

fn advanced_toggle_header(ui: &mut egui::Ui, open: bool) -> bool {
    let label = "Advanced (% position & size)";
    let font = egui::FontId::proportional(11.5);
    let color = text_muted();
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let arrow_w = 12.0;
    let h = galley.size().y.max(18.0);
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(arrow_w + 4.0 + galley.size().x, h),
        egui::Sense::click(),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fg = if resp.hovered() {
        text_primary()
    } else {
        color
    };
    let ac = egui::pos2(rect.left() + 5.0, rect.center().y);
    let pts = if open {
        vec![
            egui::pos2(ac.x - 4.0, ac.y - 2.0),
            egui::pos2(ac.x + 4.0, ac.y - 2.0),
            egui::pos2(ac.x, ac.y + 3.0),
        ]
    } else {
        vec![
            egui::pos2(ac.x - 2.0, ac.y - 4.0),
            egui::pos2(ac.x + 3.0, ac.y),
            egui::pos2(ac.x - 2.0, ac.y + 4.0),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(pts, fg, egui::Stroke::NONE));
    ui.painter().galley(
        egui::pos2(
            rect.left() + arrow_w + 4.0,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    resp.clicked()
}
