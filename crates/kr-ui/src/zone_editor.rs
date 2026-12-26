use std::path::Path;
use std::time::SystemTime;

use kr_core::profiles::{ForbiddenZone, GameProfile, ProfileStore, capture_path};

use crate::theme::{
    accent_button_sm, border_subtle, ghost_button_sm, kbd_badge, stage_dark, text_muted,
};

const MIN_ZONE_SIZE: f32 = 0.04;
const EDGE_HIT_PX: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ResizeMask {
    left: bool,
    right: bool,
    top: bool,
    bottom: bool,
}

impl ResizeMask {
    fn any(self) -> bool {
        self.left || self.right || self.top || self.bottom
    }

    fn cursor(self) -> egui::CursorIcon {
        match (self.left, self.right, self.top, self.bottom) {
            (true, false, true, false) | (false, true, false, true) => egui::CursorIcon::ResizeNwSe,
            (false, true, true, false) | (true, false, false, true) => egui::CursorIcon::ResizeNeSw,
            (true, false, false, false) | (false, true, false, false) => {
                egui::CursorIcon::ResizeHorizontal
            }
            (false, false, true, false) | (false, false, false, true) => {
                egui::CursorIcon::ResizeVertical
            }
            _ => egui::CursorIcon::Grab,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragMode {
    Move(usize),
    Resize(usize, ResizeMask),
    CreateNew,
}

pub struct ZoneEditorState {
    pub profiles: ProfileStore,
    pub selected_key: String,
    pub selected_zone: Option<usize>,
    pub new_exe: String,
    drag: Option<DragMode>,
    drag_offset: egui::Vec2,
    create_origin: egui::Pos2,
    create_current: egui::Pos2,
    pub dirty: bool,
    bg_texture: Option<egui::TextureHandle>,
    bg_loaded_key: String,
    bg_loaded_mtime: Option<SystemTime>,
}

impl ZoneEditorState {
    pub fn load(path: &Path) -> Self {
        let profiles = ProfileStore::load_or_create(path);
        Self {
            profiles,
            selected_key: "jeu_inconnu".to_owned(),
            selected_zone: None,
            new_exe: String::new(),
            drag: None,
            drag_offset: egui::Vec2::ZERO,
            create_origin: egui::Pos2::ZERO,
            create_current: egui::Pos2::ZERO,
            dirty: false,
            bg_texture: None,
            bg_loaded_key: String::new(),
            bg_loaded_mtime: None,
        }
    }

    fn current_profile_mut(&mut self) -> &mut GameProfile {
        match self.selected_key.as_str() {
            "jeu_inconnu" => &mut self.profiles.jeu_inconnu,
            "bureau" => &mut self.profiles.bureau,
            key => self.profiles.jeux.entry(key.to_owned()).or_default(),
        }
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

    /// Renders the interactive Zone Editor UI. Returns `Some(status_msg)` on action.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        data_dir: &Path,
        profiles_path: &Path,
    ) -> Option<String> {
        self.ensure_preview_texture(ui.ctx(), data_dir);

        let mut status_msg = None;
        let keys = self.all_keys();
        let current_label = keys
            .iter()
            .find(|(k, _)| k == &self.selected_key)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| self.selected_key.clone());

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label("Profile:");
            egui::ComboBox::from_id_salt("zone_profile_select")
                .selected_text(current_label)
                .width(260.0)
                .show_ui(ui, |ui| {
                    for (key, label) in &keys {
                        if ui
                            .selectable_value(&mut self.selected_key, key.clone(), label)
                            .changed()
                        {
                            self.selected_zone = None;
                            self.drag = None;
                        }
                    }
                });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);

            if ghost_button_sm(ui, "Capture Screen").clicked() {
                let platform = kr_platform::current_platform();
                let mons = platform.monitors();
                let rect = mons
                    .iter()
                    .find(|m| m.primary)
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
                        self.ensure_preview_texture(ui.ctx(), data_dir);
                        status_msg = Some(format!("Captured preview for {}", self.selected_key));
                    }
                    Err(err) => {
                        status_msg = Some(format!("Capture failed: {err}"));
                    }
                }
            }

            if ghost_button_sm(ui, "Reload Profiles").clicked() {
                self.profiles = ProfileStore::load_or_create(profiles_path);
                self.bg_loaded_mtime = None;
                self.selected_zone = None;
                self.dirty = false;
                status_msg = Some("Reloaded profiles.json".to_owned());
            }

            if accent_button_sm(ui, "+ Add Zone").clicked() {
                let prof = self.current_profile_mut();
                let idx = prof.zones_interdites.len() + 1;
                prof.zones_interdites.push(ForbiddenZone {
                    name: format!("Zone {idx}"),
                    x: 0.08,
                    y: 0.08,
                    l: 0.20,
                    h: 0.16,
                });
                self.selected_zone = Some(prof.zones_interdites.len() - 1);
                self.dirty = true;
            }

            if ghost_button_sm(
                ui,
                if self.dirty {
                    "Save Zones *"
                } else {
                    "Save Zones"
                },
            )
            .clicked()
            {
                match self.profiles.save_atomic(profiles_path) {
                    Ok(()) => {
                        self.dirty = false;
                        status_msg = Some("Saved zones to profiles.json".to_owned());
                    }
                    Err(err) => {
                        status_msg = Some(format!("Save zones failed: {err}"));
                    }
                }
            }
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            ui.label("Custom game .exe:");
            ui.add(
                egui::TextEdit::singleline(&mut self.new_exe)
                    .desired_width(180.0)
                    .margin(egui::Margin::symmetric(8, 5))
                    .hint_text("MyGame.exe"),
            );
            ui.add_space(4.0);
            if ghost_button_sm(ui, "+ Add Profile").clicked() {
                let trimmed = self.new_exe.trim();
                if !trimmed.is_empty() {
                    let exe = if trimmed.to_lowercase().ends_with(".exe") {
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
                    self.new_exe.clear();
                    self.dirty = true;
                }
            }
        });

        ui.add_space(8.0);

        // 16:9 interactive canvas showing real screen capture when available.
        let avail_w = ui.available_width().clamp(320.0, 680.0);
        let canvas_h = (avail_w * 9.0 / 16.0).round();
        let (canvas_rect, resp) =
            ui.allocate_exact_size(egui::vec2(avail_w, canvas_h), egui::Sense::drag());

        let painter = ui.painter_at(canvas_rect);
        painter.rect_filled(canvas_rect, 8.0, stage_dark());
        if let Some(ref tex) = self.bg_texture {
            painter.image(
                tex.id(),
                canvas_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            // Subtle dim scrim so red zone overlays remain readable on bright games.
            painter.rect_filled(
                canvas_rect,
                4.0,
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 60),
            );
        } else {
            painter.text(
                canvas_rect.center(),
                egui::Align2::CENTER_CENTER,
                "No screenshot yet. Press Ctrl+Alt+E in-game or click Capture Screen.",
                egui::FontId::proportional(12.5),
                egui::Color32::from_rgba_unmultiplied(200, 210, 225, 130),
            );
        }
        painter.rect_stroke(
            canvas_rect,
            8.0,
            egui::Stroke::new(1.0, border_subtle()),
            egui::StrokeKind::Inside,
        );

        // Dashed horizontal guide at 50% screen height (UPPER_FRAC).
        let mid_y = canvas_rect.top() + canvas_rect.height() * 0.5;
        let mut gx = canvas_rect.left();
        while gx < canvas_rect.right() {
            let x2 = (gx + 10.0).min(canvas_rect.right());
            painter.line_segment(
                [egui::pos2(gx, mid_y), egui::pos2(x2, mid_y)],
                egui::Stroke::new(
                    1.2,
                    egui::Color32::from_rgba_unmultiplied(120, 200, 255, 190),
                ),
            );
            gx += 16.0;
        }

        let ptr_pos = resp.interact_pointer_pos();
        let hover_pos = resp.hover_pos();
        let to_screen = |z: &ForbiddenZone| -> egui::Rect {
            egui::Rect::from_min_size(
                egui::pos2(
                    canvas_rect.left() + z.x * canvas_rect.width(),
                    canvas_rect.top() + z.y * canvas_rect.height(),
                ),
                egui::vec2(z.l * canvas_rect.width(), z.h * canvas_rect.height()),
            )
        };

        let mut zones_dirty = false;
        let mut sel = self.selected_zone;
        let mut drag = self.drag;
        let mut drag_offset = self.drag_offset;
        let mut create_origin = self.create_origin;
        let mut create_current = self.create_current;

        {
            let zones = &mut self.current_profile_mut().zones_interdites;

            // Update hover cursor for 8-direction resize handles.
            if drag.is_none()
                && let Some(hp) = hover_pos
            {
                let mut icon = egui::CursorIcon::Crosshair;
                for z in zones.iter().rev() {
                    let zr = to_screen(z);
                    let mask = hit_resize_mask(zr, hp);
                    if mask.any() {
                        icon = mask.cursor();
                        break;
                    } else if zr.contains(hp) {
                        icon = egui::CursorIcon::Grab;
                        break;
                    }
                }
                ui.ctx().set_cursor_icon(icon);
            }

            if resp.drag_started()
                && let Some(pos) = ptr_pos
            {
                drag = None;
                for i in (0..zones.len()).rev() {
                    let zr = to_screen(&zones[i]);
                    let mask = hit_resize_mask(zr, pos);
                    if mask.any() {
                        sel = Some(i);
                        drag = Some(DragMode::Resize(i, mask));
                        break;
                    } else if zr.contains(pos) {
                        sel = Some(i);
                        drag = Some(DragMode::Move(i));
                        drag_offset = pos - zr.min;
                        break;
                    }
                }
                if drag.is_none() && canvas_rect.contains(pos) {
                    drag = Some(DragMode::CreateNew);
                    create_origin = pos;
                    create_current = pos;
                }
            }

            if resp.dragged()
                && let Some(pos) = ptr_pos
            {
                match drag {
                    Some(DragMode::Move(i)) if i < zones.len() => {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        let nx = ((pos.x - drag_offset.x - canvas_rect.left())
                            / canvas_rect.width())
                        .clamp(0.0, (1.0 - zones[i].l).max(0.0));
                        let ny = ((pos.y - drag_offset.y - canvas_rect.top())
                            / canvas_rect.height())
                        .clamp(0.0, (1.0 - zones[i].h).max(0.0));
                        zones[i].x = round3(nx);
                        zones[i].y = round3(ny);
                        zones_dirty = true;
                    }
                    Some(DragMode::Resize(i, mask)) if i < zones.len() => {
                        ui.ctx().set_cursor_icon(mask.cursor());
                        let nx =
                            ((pos.x - canvas_rect.left()) / canvas_rect.width()).clamp(0.0, 1.0);
                        let ny =
                            ((pos.y - canvas_rect.top()) / canvas_rect.height()).clamp(0.0, 1.0);
                        let mut left = zones[i].x;
                        let mut top = zones[i].y;
                        let mut right = zones[i].x + zones[i].l;
                        let mut bottom = zones[i].y + zones[i].h;
                        if mask.left {
                            left = nx.min(right - MIN_ZONE_SIZE).max(0.0);
                        }
                        if mask.right {
                            right = nx.max(left + MIN_ZONE_SIZE).min(1.0);
                        }
                        if mask.top {
                            top = ny.min(bottom - MIN_ZONE_SIZE).max(0.0);
                        }
                        if mask.bottom {
                            bottom = ny.max(top + MIN_ZONE_SIZE).min(1.0);
                        }
                        zones[i].x = round3(left);
                        zones[i].y = round3(top);
                        zones[i].l = round3((right - left).max(MIN_ZONE_SIZE));
                        zones[i].h = round3((bottom - top).max(MIN_ZONE_SIZE));
                        zones_dirty = true;
                    }
                    Some(DragMode::CreateNew) => {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                        create_current = egui::pos2(
                            pos.x.clamp(canvas_rect.left(), canvas_rect.right()),
                            pos.y.clamp(canvas_rect.top(), canvas_rect.bottom()),
                        );
                    }
                    _ => {}
                }
            }

            if resp.drag_stopped() {
                if drag == Some(DragMode::CreateNew) {
                    let x0 = ((create_origin.x.min(create_current.x) - canvas_rect.left())
                        / canvas_rect.width())
                    .clamp(0.0, 1.0);
                    let y0 = ((create_origin.y.min(create_current.y) - canvas_rect.top())
                        / canvas_rect.height())
                    .clamp(0.0, 1.0);
                    let x1 = ((create_origin.x.max(create_current.x) - canvas_rect.left())
                        / canvas_rect.width())
                    .clamp(0.0, 1.0);
                    let y1 = ((create_origin.y.max(create_current.y) - canvas_rect.top())
                        / canvas_rect.height())
                    .clamp(0.0, 1.0);
                    if (x1 - x0) >= MIN_ZONE_SIZE && (y1 - y0) >= MIN_ZONE_SIZE {
                        let idx = zones.len() + 1;
                        zones.push(ForbiddenZone {
                            name: format!("Zone {idx}"),
                            x: round3(x0),
                            y: round3(y0),
                            l: round3(x1 - x0),
                            h: round3(y1 - y0),
                        });
                        sel = Some(zones.len() - 1);
                        zones_dirty = true;
                    }
                }
                drag = None;
            }

            for (i, z) in zones.iter().enumerate() {
                let zr = to_screen(z);
                let is_sel = sel == Some(i);
                let fill = if is_sel {
                    egui::Color32::from_rgba_unmultiplied(255, 70, 70, 92)
                } else {
                    egui::Color32::from_rgba_unmultiplied(255, 45, 45, 52)
                };
                let stroke = if is_sel {
                    egui::Stroke::new(2.0, egui::Color32::from_rgb(255, 195, 95))
                } else {
                    egui::Stroke::new(1.2, egui::Color32::from_rgb(255, 85, 85))
                };
                painter.rect_filled(zr, 2.0, fill);
                painter.rect_stroke(zr, 2.0, stroke, egui::StrokeKind::Inside);
                painter.text(
                    egui::pos2(zr.left() + 5.0, zr.top() + 4.0),
                    egui::Align2::LEFT_TOP,
                    &z.name,
                    egui::FontId::proportional(11.5),
                    egui::Color32::WHITE,
                );
                // Draw 8 small square handles on the selected box so every edge/corner is obvious.
                if is_sel {
                    let hcol = egui::Color32::from_rgb(255, 200, 95);
                    let pts = [
                        zr.left_top(),
                        egui::pos2(zr.center().x, zr.top()),
                        zr.right_top(),
                        egui::pos2(zr.left(), zr.center().y),
                        egui::pos2(zr.right(), zr.center().y),
                        zr.left_bottom(),
                        egui::pos2(zr.center().x, zr.bottom()),
                        zr.right_bottom(),
                    ];
                    for p in pts {
                        let hr = egui::Rect::from_center_size(p, egui::vec2(6.5, 6.5));
                        painter.rect_filled(hr, 1.0, hcol);
                    }
                }
            }

            if drag == Some(DragMode::CreateNew) {
                let preview = egui::Rect::from_two_pos(create_origin, create_current);
                painter.rect_filled(
                    preview,
                    2.0,
                    egui::Color32::from_rgba_unmultiplied(100, 200, 255, 50),
                );
                painter.rect_stroke(
                    preview,
                    2.0,
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(120, 210, 255)),
                    egui::StrokeKind::Inside,
                );
            }
        }

        self.selected_zone = sel;
        self.drag = drag;
        self.drag_offset = drag_offset;
        self.create_origin = create_origin;
        self.create_current = create_current;
        if zones_dirty {
            self.dirty = true;
        }

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            ui.label(
                egui::RichText::new("Applies in Edit mode only. Press")
                    .size(11.5)
                    .color(text_muted()),
            );
            kbd_badge(ui, "Ctrl+Alt+E");
            ui.label(
                egui::RichText::new("in-game to capture its HUD,")
                    .size(11.5)
                    .color(text_muted()),
            );
            kbd_badge(ui, "Ctrl+Alt+Z");
            ui.label(
                egui::RichText::new("to preview.")
                    .size(11.5)
                    .color(text_muted()),
            );
        });

        let mut delete_idx = None;
        let mut inspector_dirty = false;
        if let Some(idx) = self.selected_zone {
            let zones = &mut self.current_profile_mut().zones_interdites;
            if let Some(z) = zones.get_mut(idx) {
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Name:");
                    if ui
                        .add(egui::TextEdit::singleline(&mut z.name).desired_width(140.0))
                        .changed()
                    {
                        inspector_dirty = true;
                    }
                    if ui
                        .add(
                            egui::DragValue::new(&mut z.x)
                                .range(0.0..=1.0)
                                .speed(0.005)
                                .prefix("x: "),
                        )
                        .changed()
                    {
                        inspector_dirty = true;
                    }
                    if ui
                        .add(
                            egui::DragValue::new(&mut z.y)
                                .range(0.0..=1.0)
                                .speed(0.005)
                                .prefix("y: "),
                        )
                        .changed()
                    {
                        inspector_dirty = true;
                    }
                    if ui
                        .add(
                            egui::DragValue::new(&mut z.l)
                                .range(MIN_ZONE_SIZE..=1.0)
                                .speed(0.005)
                                .prefix("w: "),
                        )
                        .changed()
                    {
                        inspector_dirty = true;
                    }
                    if ui
                        .add(
                            egui::DragValue::new(&mut z.h)
                                .range(MIN_ZONE_SIZE..=1.0)
                                .speed(0.005)
                                .prefix("h: "),
                        )
                        .changed()
                    {
                        inspector_dirty = true;
                    }
                    if ui.button("Delete").clicked() {
                        delete_idx = Some(idx);
                    }
                });
            }
        }
        if inspector_dirty {
            self.dirty = true;
        }
        if let Some(idx) = delete_idx {
            let zones = &mut self.current_profile_mut().zones_interdites;
            if idx < zones.len() {
                zones.remove(idx);
                self.selected_zone = None;
                self.dirty = true;
            }
        }

        status_msg
    }
}

fn hit_resize_mask(rect: egui::Rect, pos: egui::Pos2) -> ResizeMask {
    let expanded = rect.expand(EDGE_HIT_PX);
    if !expanded.contains(pos) {
        return ResizeMask {
            left: false,
            right: false,
            top: false,
            bottom: false,
        };
    }
    ResizeMask {
        left: (pos.x - rect.left()).abs() <= EDGE_HIT_PX,
        right: (pos.x - rect.right()).abs() <= EDGE_HIT_PX,
        top: (pos.y - rect.top()).abs() <= EDGE_HIT_PX,
        bottom: (pos.y - rect.bottom()).abs() <= EDGE_HIT_PX,
    }
}

fn round3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}
