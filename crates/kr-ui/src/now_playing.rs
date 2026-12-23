use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use egui::{Color32, Margin, Stroke, TextureHandle, Vec2};
use kr_core::ipc::{read_overlay_enabled, send_overlay_enabled};

use crate::theme::{
    BORDER_SUBTLE, CARD_RADIUS, SURFACE_CARD, SURFACE_ELEVATED, TEXT_MUTED, TEXT_PRIMARY,
    toggle_switch,
};

struct TrackSnapshot {
    title: String,
    artist: String,
    cover_rgba: Option<(u32, u32, Vec<u8>)>,
}

pub(crate) struct NowPlayingCard {
    rx: Receiver<Option<TrackSnapshot>>,
    title: Option<String>,
    artist: Option<String>,
    cover_tex: Option<TextureHandle>,
    overlay_enabled: bool,
    last_ipc_poll: std::time::Instant,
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
                        let cover_rgba = if key != last_key {
                            last_key = key;
                            s.cover_bytes(&[]).and_then(|bytes| {
                                let img = image::load_from_memory(&bytes).ok()?;
                                let thumb = img.resize_to_fill(
                                    64,
                                    64,
                                    image::imageops::FilterType::Triangle,
                                );
                                let rgba = thumb.to_rgba8();
                                Some((rgba.width(), rgba.height(), rgba.into_raw()))
                            })
                        } else {
                            None
                        };
                        Some(TrackSnapshot {
                            title: np.title,
                            artist: np.artist,
                            cover_rgba,
                        })
                    });
                    if snap.is_none() {
                        last_key.clear();
                    }
                    if tx.send(snap).is_err() {
                        break;
                    }
                    thread::sleep(Duration::from_secs(2));
                }
            });
        let overlay_enabled = read_overlay_enabled(data_dir).unwrap_or(true);
        Self {
            rx,
            title: None,
            artist: None,
            cover_tex: None,
            overlay_enabled,
            last_ipc_poll: std::time::Instant::now(),
        }
    }

    pub(crate) fn poll(&mut self, ctx: &egui::Context, data_dir: &Path) {
        let mut latest = None;
        while let Ok(msg) = self.rx.try_recv() {
            latest = Some(msg);
        }
        if let Some(opt) = latest {
            match opt {
                Some(snap) => {
                    let track_changed = self.title.as_deref() != Some(snap.title.as_str())
                        || self.artist.as_deref() != Some(snap.artist.as_str());
                    self.title = Some(snap.title);
                    self.artist = Some(snap.artist);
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
                    } else if track_changed {
                        self.cover_tex = None;
                    }
                }
                None => {
                    self.title = None;
                    self.artist = None;
                    self.cover_tex = None;
                }
            }
        }
        if self.last_ipc_poll.elapsed() >= Duration::from_secs(1) {
            self.last_ipc_poll = std::time::Instant::now();
            if let Some(on) = read_overlay_enabled(data_dir) {
                self.overlay_enabled = on;
            }
        }
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui, data_dir: &Path) -> Option<(String, bool)> {
        let mut feedback = None;
        egui::Frame::new()
            .fill(SURFACE_CARD)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CARD_RADIUS)
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (cover_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                    if let Some(tex) = &self.cover_tex {
                        ui.painter().image(
                            tex.id(),
                            cover_rect,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                        ui.painter().rect_stroke(
                            cover_rect,
                            5.0,
                            Stroke::new(1.0, BORDER_SUBTLE),
                            egui::StrokeKind::Inside,
                        );
                    } else {
                        ui.painter().rect_filled(cover_rect, 5.0, SURFACE_ELEVATED);
                        ui.painter().rect_stroke(
                            cover_rect,
                            5.0,
                            Stroke::new(1.0, BORDER_SUBTLE),
                            egui::StrokeKind::Inside,
                        );
                    }
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        let title = self.title.as_deref().unwrap_or("Nothing playing");
                        let artist = self
                            .artist
                            .as_deref()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("Idle");
                        ui.add(
                            egui::Label::new(egui::RichText::new(title).size(12.0).strong().color(
                                if self.title.is_some() {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_MUTED
                                },
                            ))
                            .truncate(),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(artist).size(11.0).color(TEXT_MUTED),
                            )
                            .truncate(),
                        );
                    });
                });

                ui.add_space(8.0);
                let line = ui.allocate_space(Vec2::new(ui.available_width(), 1.0)).1;
                ui.painter().rect_filled(line, 0.0, BORDER_SUBTLE);
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    let status_label = if self.overlay_enabled {
                        "Overlay active"
                    } else {
                        "Overlay hidden"
                    };
                    ui.label(
                        egui::RichText::new(status_label)
                            .size(11.0)
                            .color(TEXT_MUTED),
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
        feedback
    }
}
