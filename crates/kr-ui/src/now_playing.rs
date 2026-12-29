use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use egui::{Margin, Stroke, TextureHandle, Vec2};
use kr_core::ipc::{read_overlay_enabled, send_overlay_enabled};

use crate::theme::{
    CARD_RADIUS, StageGradKind, accent, accent_2, bold_text, border_hover, border_subtle,
    draw_app_icon, is_dark, mix_color, paint_hgrad_bar, paint_stage_gradient, set_album_accent,
    surface_strong, text_muted, text_primary, toggle_switch,
};

struct TrackSnapshot {
    title: String,
    artist: String,
    position_secs: f64,
    duration_secs: f64,
    playing: bool,
    cover_bytes: Option<Vec<u8>>,
    cover_rgba: Option<(u32, u32, Vec<u8>)>,
    accent_rgb: Option<[u8; 3]>,
    cover_changed: bool,
}

pub(crate) struct NowPlayingCard {
    rx: Receiver<Option<TrackSnapshot>>,
    pub(crate) title: Option<String>,
    pub(crate) artist: Option<String>,
    pub(crate) position_secs: f64,
    pub(crate) duration_secs: f64,
    pub(crate) playing: bool,
    observed_at: Instant,
    pub(crate) cover_bytes: Option<Vec<u8>>,
    pub(crate) cover_rev: u64,
    cover_tex: Option<TextureHandle>,
    overlay_enabled: bool,
    last_ipc_poll: Instant,
    card_height: f32,
}

impl NowPlayingCard {
    pub(crate) fn new(data_dir: &Path) -> Self {
        let (tx, rx) = mpsc::channel();
        let _ = thread::Builder::new()
            .name("kr-ui-now-playing".to_owned())
            .spawn(move || {
                let mut session = kr_platform::current_platform().create_media_session().ok();
                let mut last_key = String::new();
                loop {
                    let snap = session.as_mut().and_then(|s| {
                        let np = s.now_playing(&[])?;
                        if np.title.trim().is_empty() {
                            return None;
                        }
                        let key = format!("{}|{}", np.title, np.artist);
                        let cover_changed = key != last_key;
                        let (cover_bytes, cover_rgba, accent_rgb) = if cover_changed {
                            last_key = key;
                            let bytes = s.cover_bytes(&[]);
                            let thumb = bytes.as_deref().and_then(|raw| {
                                let img = image::load_from_memory(raw).ok()?;
                                let t = img.resize_to_fill(
                                    64,
                                    64,
                                    image::imageops::FilterType::Triangle,
                                );
                                let rgba = t.to_rgba8();
                                Some((rgba.width(), rgba.height(), rgba.into_raw()))
                            });
                            let acc = thumb.as_ref().map(|(_, _, raw)| {
                                let pal = kr_render::colors::palette_from_rgba(raw);
                                pal[0]
                            });
                            (bytes, thumb, acc)
                        } else {
                            (None, None, None)
                        };
                        Some(TrackSnapshot {
                            title: np.title,
                            artist: np.artist,
                            position_secs: np.position_secs,
                            duration_secs: np.duration_secs,
                            playing: np.playing,
                            cover_bytes,
                            cover_rgba,
                            accent_rgb,
                            cover_changed,
                        })
                    });
                    if snap.is_none() {
                        last_key.clear();
                    }
                    if tx.send(snap).is_err() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(1200));
                }
            });
        let overlay_enabled = read_overlay_enabled(data_dir).unwrap_or(true);
        Self {
            rx,
            title: None,
            artist: None,
            position_secs: 0.0,
            duration_secs: 0.0,
            playing: false,
            observed_at: Instant::now(),
            cover_bytes: None,
            cover_rev: 0,
            cover_tex: None,
            overlay_enabled,
            last_ipc_poll: Instant::now(),
            card_height: 109.0,
        }
    }

    pub(crate) fn live_position_secs(&self) -> f64 {
        if self.playing {
            (self.position_secs + self.observed_at.elapsed().as_secs_f64()).max(0.0)
        } else {
            self.position_secs.max(0.0)
        }
    }

    pub(crate) fn poll(&mut self, ctx: &egui::Context, data_dir: &Path) -> bool {
        let mut accent_changed = false;
        let mut latest = None;
        while let Ok(msg) = self.rx.try_recv() {
            latest = Some(msg);
        }
        if let Some(opt) = latest {
            match opt {
                Some(snap) => {
                    self.title = Some(snap.title);
                    self.artist = Some(snap.artist);
                    self.position_secs = snap.position_secs;
                    self.duration_secs = snap.duration_secs;
                    self.playing = snap.playing;
                    self.observed_at = Instant::now();
                    if snap.cover_changed {
                        self.cover_bytes = snap.cover_bytes;
                        self.cover_rev = self.cover_rev.wrapping_add(1);
                        set_album_accent(snap.accent_rgb);
                        accent_changed = true;
                        if let Some((w, h, raw)) = snap.cover_rgba {
                            let img = egui::ColorImage::from_rgba_unmultiplied(
                                [w as usize, h as usize],
                                &raw,
                            );
                            self.cover_tex = Some(ctx.load_texture(
                                "kr_sidebar_cover",
                                img,
                                egui::TextureOptions::LINEAR,
                            ));
                        } else {
                            self.cover_tex = None;
                        }
                    }
                }
                None => {
                    let had_track = self.title.is_some();
                    self.title = None;
                    self.artist = None;
                    self.position_secs = 0.0;
                    self.duration_secs = 0.0;
                    self.playing = false;
                    self.cover_bytes = None;
                    self.cover_tex = None;
                    if had_track {
                        self.cover_rev = self.cover_rev.wrapping_add(1);
                        set_album_accent(None);
                        accent_changed = true;
                    }
                }
            }
        }
        if self.last_ipc_poll.elapsed() >= Duration::from_secs(1) {
            self.last_ipc_poll = Instant::now();
            if let Some(on) = read_overlay_enabled(data_dir) {
                self.overlay_enabled = on;
            }
        }
        accent_changed
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        data_dir: &Path,
    ) -> (Option<(String, bool)>, f32) {
        let mut feedback = None;
        let frame_resp = egui::Frame::new()
            .corner_radius(CARD_RADIUS)
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                let inner_w = ui.available_width();
                ui.set_width(inner_w);
                let full_rect = egui::Rect::from_min_size(
                    ui.cursor().min - Vec2::splat(12.0),
                    Vec2::new(inner_w + 24.0, self.card_height),
                );
                let grad_kind = if is_dark() {
                    StageGradKind::HeroDark
                } else {
                    StageGradKind::HeroLight
                };
                paint_stage_gradient(ui, full_rect, CARD_RADIUS, grad_kind);
                ui.painter().rect_stroke(
                    full_rect,
                    CARD_RADIUS,
                    Stroke::new(1.0, border_hover()),
                    egui::StrokeKind::Inside,
                );
                ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (cover_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(42.0), egui::Sense::hover());
                        if let Some(tex) = &self.cover_tex {
                            let img = egui::Image::from_texture((tex.id(), Vec2::splat(42.0)))
                                .corner_radius(8.0);
                            img.paint_at(ui, cover_rect);
                        } else {
                            let icon_ui_rect = cover_rect;
                            ui.scope_builder(egui::UiBuilder::new().max_rect(icon_ui_rect), |ui| {
                                draw_app_icon(ui, 42.0);
                            });
                        }
                        ui.painter().rect_stroke(
                            cover_rect,
                            8.0,
                            Stroke::new(1.0, border_subtle()),
                            egui::StrokeKind::Inside,
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            let title = self.title.as_deref().unwrap_or("Nothing playing");
                            let artist = self
                                .artist
                                .as_deref()
                                .filter(|s| !s.is_empty())
                                .unwrap_or("Idle");
                            ui.add(
                                egui::Label::new(bold_text(
                                    title,
                                    12.5,
                                    if self.title.is_some() {
                                        text_primary()
                                    } else {
                                        text_muted()
                                    },
                                ))
                                .truncate(),
                            );
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(artist).size(11.0).color(text_muted()),
                                )
                                .truncate(),
                            );
                        });
                    });

                    ui.add_space(10.0);
                    let prog_rect = ui.allocate_space(Vec2::new(ui.available_width(), 3.0)).1;
                    ui.painter().rect_filled(prog_rect, 1.5, surface_strong());
                    if self.duration_secs > 0.5 && self.title.is_some() {
                        let frac =
                            (self.live_position_secs() / self.duration_secs).clamp(0.0, 1.0) as f32;
                        let fw = (prog_rect.width() * frac).max(if frac > 0.0 { 3.0 } else { 0.0 });
                        let fill = egui::Rect::from_min_size(
                            prog_rect.min,
                            Vec2::new(fw, prog_rect.height()),
                        );
                        paint_hgrad_bar(
                            ui.painter(),
                            fill,
                            mix_color(accent_2(), accent(), 0.38),
                            accent(),
                        );
                    }
                    ui.add_space(10.0);

                    ui.horizontal(|ui| {
                        let status_label = if self.overlay_enabled {
                            "Overlay active"
                        } else {
                            "Overlay hidden"
                        };
                        ui.label(
                            egui::RichText::new(status_label)
                                .size(11.5)
                                .color(text_muted()),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let resp = toggle_switch(ui, &mut self.overlay_enabled, true);
                            if resp.changed() {
                                match send_overlay_enabled(data_dir, self.overlay_enabled) {
                                    Ok(()) => {
                                        let msg = if self.overlay_enabled {
                                            "Overlay shown"
                                        } else {
                                            "Overlay hidden"
                                        };
                                        feedback = Some((msg.to_owned(), false));
                                    }
                                    Err(err) => {
                                        feedback =
                                            Some((format!("Overlay toggle failed: {err}"), true));
                                    }
                                }
                            }
                        });
                    });
                });
            });
        let h = frame_resp.response.rect.height();
        if (h - self.card_height).abs() > 0.5 {
            self.card_height = h;
            ui.ctx().request_repaint();
        }
        (feedback, h)
    }
}
