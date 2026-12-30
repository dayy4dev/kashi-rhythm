use egui::epaint::Mesh;
use egui::{Color32, Pos2, Rect, Sense, Stroke, TextureHandle, Vec2};
use kr_core::config::{ScreensaverBgMode, ScreensaverSettings};
use kr_render::colors::palette_from_rgba;

use super::{tile_frame, tile_widths};
use crate::theme::{
    accent, accent_2, is_dark, mix_color, surface_elevated, text_muted, text_primary,
};

pub(crate) fn load_ss_cover_wash(
    ctx: &egui::Context,
    cover_bytes: Option<&[u8]>,
    cover_rev: u64,
) -> Option<TextureHandle> {
    load_ss_tile_cache(ctx, cover_bytes, cover_rev).blurred_tex
}

#[derive(Clone)]
struct SsTileCache {
    cover_rev: u64,
    blurred_tex: Option<TextureHandle>,
    vinyl_bg_tex: Option<TextureHandle>,
    label_tex: Option<TextureHandle>,
    palette: [[u8; 3]; 3],
}

fn load_ss_tile_cache(
    ctx: &egui::Context,
    cover_bytes: Option<&[u8]>,
    cover_rev: u64,
) -> SsTileCache {
    let cache_id = egui::Id::unique("kr_ss_tile_cache");
    if let Some(existing) = ctx.data(|d| d.get_temp::<SsTileCache>(cache_id))
        && existing.cover_rev == cover_rev
    {
        return existing;
    }

    let mut blurred_tex = None;
    let mut vinyl_bg_tex = None;
    let mut label_tex = None;
    let mut palette = [
        [accent().r(), accent().g(), accent().b()],
        [accent_2().r(), accent_2().g(), accent_2().b()],
        [255, 255, 255],
    ];

    if let Some(raw) = cover_bytes
        && let Ok(img) = image::load_from_memory(raw)
    {
        let thumb_bg = img.resize_to_fill(64, 36, image::imageops::FilterType::Triangle);
        let blur = image::imageops::blur(&thumb_bg.to_rgba8(), 3.2);
        palette = palette_from_rgba(blur.as_raw());

        // Match screensaver.rs darkened 0.42 wash and vinyl vignette math.
        let mut cov_raw = blur.clone().into_raw();
        let mut vin_raw = blur.into_raw();
        for y in 0..36u32 {
            let ny = (y as f32 / 36.0) * 2.0 - 1.0;
            for x in 0..64u32 {
                let nx = (x as f32 / 64.0) * 2.0 - 1.0;
                let d2 = (nx * nx * 0.72 + ny * ny * 0.85).clamp(0.0, 1.4);
                let vig = (0.62 - d2 * 0.28).clamp(0.24, 0.62);
                let i = ((y * 64 + x) * 4) as usize;
                for c in 0..3 {
                    let base = cov_raw[i + c] as f32 * 0.42;
                    cov_raw[i + c] = base.round().clamp(0.0, 255.0) as u8;
                    vin_raw[i + c] = (base * vig).round().clamp(0.0, 255.0) as u8;
                }
                cov_raw[i + 3] = 255;
                vin_raw[i + 3] = 255;
            }
        }
        blurred_tex = Some(ctx.load_texture(
            "kr_ss_tile_blur",
            egui::ColorImage::from_rgba_unmultiplied([64, 36], &cov_raw),
            egui::TextureOptions::LINEAR,
        ));
        vinyl_bg_tex = Some(ctx.load_texture(
            "kr_ss_tile_vinyl_bg",
            egui::ColorImage::from_rgba_unmultiplied([64, 36], &vin_raw),
            egui::TextureOptions::LINEAR,
        ));

        let lbl = img
            .resize_to_fill(64, 64, image::imageops::FilterType::Triangle)
            .to_rgba8();
        let mut lbl_raw = lbl.into_raw();
        let c = 32.0_f32;
        for y in 0..64u32 {
            for x in 0..64u32 {
                let dx = x as f32 + 0.5 - c;
                let dy = y as f32 + 0.5 - c;
                let dist = (dx * dx + dy * dy).sqrt();
                let a = ((31.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
                lbl_raw[((y * 64 + x) * 4 + 3) as usize] = a;
            }
        }
        label_tex = Some(ctx.load_texture(
            "kr_ss_tile_label",
            egui::ColorImage::from_rgba_unmultiplied([64, 64], &lbl_raw),
            egui::TextureOptions::LINEAR,
        ));
    }

    let cache = SsTileCache {
        cover_rev,
        blurred_tex,
        vinyl_bg_tex,
        label_tex,
        palette,
    };
    ctx.data_mut(|d| d.insert_temp(cache_id, cache.clone()));
    cache
}

fn paint_ss_gradient(p: &egui::Painter, rect: Rect, p0: [u8; 3], p1: [u8; 3]) {
    let c0 = Color32::from_rgb(
        (p0[0] as f32 * 0.30).round() as u8,
        (p0[1] as f32 * 0.30).round() as u8,
        (p0[2] as f32 * 0.30).round() as u8,
    );
    let c1 = Color32::from_rgb(
        (p1[0] as f32 * 0.22).round() as u8,
        (p1[1] as f32 * 0.22).round() as u8,
        (p1[2] as f32 * 0.22).round() as u8,
    );
    let c_mid = mix_color(c0, c1, 0.5);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), c0);
    mesh.colored_vertex(rect.right_top(), mix_color(c0, c1, 0.45));
    mesh.colored_vertex(rect.right_bottom(), c1);
    mesh.colored_vertex(rect.left_bottom(), mix_color(c0, c1, 0.55));
    mesh.colored_vertex(rect.center(), c_mid);
    mesh.add_triangle(0, 1, 4);
    mesh.add_triangle(1, 2, 4);
    mesh.add_triangle(2, 3, 4);
    mesh.add_triangle(3, 0, 4);
    p.add(egui::Shape::mesh(mesh));
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn screensaver_bg_tiles(
    ui: &mut egui::Ui,
    current: &mut ScreensaverBgMode,
    ss: &ScreensaverSettings,
    title: Option<&str>,
    artist: Option<&str>,
    cover_bytes: Option<&[u8]>,
    cover_rev: u64,
) -> bool {
    let cache = load_ss_tile_cache(ui.ctx(), cover_bytes, cover_rev);
    let items = [
        (
            ScreensaverBgMode::Solid,
            "Solid color",
            "Minimal flat backdrop",
        ),
        (
            ScreensaverBgMode::Gradient,
            "Album gradient",
            "Extracted album blend",
        ),
        (
            ScreensaverBgMode::Cover,
            "Blurred cover",
            "Soft artwork wash",
        ),
        (ScreensaverBgMode::Vinyl, "Vinyl", "Spinning disc stage"),
    ];
    let gap = 10.0;
    let avail = ui.available_width();
    let widths = tile_widths(avail, items.len(), gap, 112.0);
    let min_card_w = widths.iter().copied().fold(f32::INFINITY, f32::min);
    let stage_h = ((min_card_w - 12.0) * 9.0 / 16.0).clamp(56.0, 96.0);
    let card_h = stage_h + 52.0;
    let mut changed = false;

    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let track_label = match (
        title.filter(|s| !s.is_empty()),
        artist.filter(|s| !s.is_empty()),
    ) {
        (Some(t), Some(a)) => format!("{t} - {a}"),
        (Some(t), None) => t.to_owned(),
        _ => "Now Playing".to_owned(),
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
        for ((mode, label, desc), card_w) in items.into_iter().zip(widths) {
            let selected = *current == mode;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
            tile_frame(
                ui,
                rect,
                selected,
                resp.hovered(),
                crate::theme::show_focus_ring(&resp),
            );

            let stage = Rect::from_min_size(
                Pos2::new(rect.left() + 6.0, rect.top() + 6.0),
                Vec2::new(rect.width() - 12.0, stage_h),
            );
            let p = ui.painter();
            let clip = p.with_clip_rect(stage);

            match mode {
                ScreensaverBgMode::Solid => {
                    clip.rect_filled(
                        stage,
                        6.0,
                        Color32::from_rgb(ss.bg_color.r, ss.bg_color.g, ss.bg_color.b),
                    );
                }
                ScreensaverBgMode::Gradient => {
                    paint_ss_gradient(&clip, stage, cache.palette[0], cache.palette[1]);
                }
                ScreensaverBgMode::Cover => {
                    if let Some(tex) = &cache.blurred_tex {
                        clip.image(tex.id(), stage, uv, Color32::WHITE);
                    } else {
                        paint_ss_gradient(&clip, stage, cache.palette[0], cache.palette[1]);
                    }
                }
                ScreensaverBgMode::Vinyl => {
                    if let Some(tex) = &cache.vinyl_bg_tex {
                        clip.image(tex.id(), stage, uv, Color32::WHITE);
                    } else {
                        clip.rect_filled(stage, 6.0, Color32::from_rgb(0x14, 0x11, 0x14));
                    }
                    let disc_d = (stage.height() * 0.68).min(stage.width() * 0.36);
                    let disc_r = disc_d * 0.5;
                    let dc = Pos2::new(stage.left() + stage.width() * 0.30, stage.center().y);
                    clip.circle_filled(
                        Pos2::new(dc.x, dc.y + 1.5),
                        disc_r + 1.2,
                        Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                    );
                    clip.circle_filled(dc, disc_r, Color32::from_rgb(12, 12, 16));
                    for i in 0..6 {
                        let t = i as f32 / 5.0;
                        let gr = disc_r * (0.46 + t * 0.48);
                        clip.circle_stroke(
                            dc,
                            gr,
                            Stroke::new(
                                0.6,
                                Color32::from_rgba_unmultiplied(
                                    210,
                                    214,
                                    228,
                                    if i % 2 == 0 { 38 } else { 22 },
                                ),
                            ),
                        );
                    }
                    clip.circle_stroke(
                        dc,
                        disc_r - 0.5,
                        Stroke::new(0.9, Color32::from_rgba_unmultiplied(220, 224, 236, 48)),
                    );
                    let sheen_col = Color32::from_rgba_unmultiplied(255, 255, 255, 24);
                    clip.line_segment(
                        [
                            Pos2::new(dc.x - disc_r * 0.72, dc.y - disc_r * 0.56),
                            Pos2::new(dc.x - disc_r * 0.38, dc.y - disc_r * 0.28),
                        ],
                        Stroke::new(3.5, sheen_col),
                    );
                    clip.line_segment(
                        [
                            Pos2::new(dc.x + disc_r * 0.38, dc.y + disc_r * 0.28),
                            Pos2::new(dc.x + disc_r * 0.72, dc.y + disc_r * 0.56),
                        ],
                        Stroke::new(3.5, sheen_col),
                    );

                    let label_r = disc_r * 0.39;
                    let lbl_rect = Rect::from_center_size(dc, Vec2::splat(label_r * 2.0));
                    if let Some(tex) = &cache.label_tex {
                        clip.image(tex.id(), lbl_rect, uv, Color32::WHITE);
                    } else {
                        clip.circle_filled(dc, label_r, accent());
                    }
                    clip.circle_stroke(
                        dc,
                        label_r,
                        Stroke::new(1.0, Color32::from_rgba_unmultiplied(18, 18, 22, 195)),
                    );
                    clip.circle_filled(
                        dc,
                        (label_r * 0.17).max(2.0),
                        Color32::from_rgba_unmultiplied(232, 234, 240, 225),
                    );
                    clip.circle_filled(
                        dc,
                        (label_r * 0.08).max(1.0),
                        Color32::from_rgb(12, 12, 16),
                    );
                }
            }

            let dim_line = Color32::from_rgba_unmultiplied(255, 255, 255, 96);
            let act_line = Color32::from_rgba_unmultiplied(255, 255, 255, 244);
            let next_line = Color32::from_rgba_unmultiplied(255, 255, 255, 134);
            let now_txt = title
                .filter(|s| !s.is_empty())
                .map(|s| s.chars().take(18).collect::<String>())
                .unwrap_or_else(|| "Till I'm in the grave".to_owned());
            if mode == ScreensaverBgMode::Vinyl {
                let lx = stage.left() + stage.width() * 0.53;
                let cy = stage.center().y;
                clip.text(
                    Pos2::new(lx, cy - 10.0),
                    egui::Align2::LEFT_CENTER,
                    "Hold this line",
                    egui::FontId::proportional(6.5),
                    dim_line,
                );
                clip.text(
                    Pos2::new(lx, cy),
                    egui::Align2::LEFT_CENTER,
                    now_txt,
                    egui::FontId::new(8.2, egui::FontFamily::Name("bold".into())),
                    act_line,
                );
                clip.text(
                    Pos2::new(lx, cy + 10.0),
                    egui::Align2::LEFT_CENTER,
                    "Into the quiet night",
                    egui::FontId::proportional(6.5),
                    next_line,
                );
            } else {
                let cx = stage.center().x;
                let cy = stage.center().y;
                clip.text(
                    Pos2::new(cx, cy - 10.0),
                    egui::Align2::CENTER_CENTER,
                    "Hold this line",
                    egui::FontId::proportional(6.5),
                    dim_line,
                );
                clip.text(
                    Pos2::new(cx, cy),
                    egui::Align2::CENTER_CENTER,
                    now_txt,
                    egui::FontId::new(8.2, egui::FontFamily::Name("bold".into())),
                    act_line,
                );
                clip.text(
                    Pos2::new(cx, cy + 10.0),
                    egui::Align2::CENTER_CENTER,
                    "Into the quiet night",
                    egui::FontId::proportional(6.5),
                    next_line,
                );
            }

            if ss.show_clock {
                clip.text(
                    Pos2::new(stage.right() - 6.0, stage.top() + 5.0),
                    egui::Align2::RIGHT_TOP,
                    "21:42",
                    egui::FontId::proportional(7.5),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 195),
                );
            }
            if ss.show_track {
                let short: String = track_label.chars().take(18).collect();
                clip.text(
                    Pos2::new(stage.left() + 6.0, stage.bottom() - 5.0),
                    egui::Align2::LEFT_BOTTOM,
                    short,
                    egui::FontId::proportional(7.0),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 180),
                );
            }

            // Soften outer stage corners so square mesh/texture fills match card rounding.
            let card_bg_col = if selected {
                mix_color(
                    surface_elevated(),
                    accent(),
                    if is_dark() { 0.14 } else { 0.08 },
                )
            } else if resp.hovered() {
                mix_color(surface_elevated(), text_primary(), 0.04)
            } else {
                surface_elevated()
            };
            p.rect_stroke(
                stage.expand(1.5),
                7.5,
                Stroke::new(3.0, card_bg_col),
                egui::StrokeKind::Inside,
            );
            p.rect_stroke(
                stage,
                6.0,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
                egui::StrokeKind::Inside,
            );

            p.text(
                Pos2::new(rect.left() + 8.0, stage.bottom() + 7.0),
                egui::Align2::LEFT_TOP,
                label,
                egui::FontId::new(11.5, egui::FontFamily::Name("bold".into())),
                if selected {
                    text_primary()
                } else {
                    mix_color(text_primary(), text_muted(), 0.15)
                },
            );
            p.text(
                Pos2::new(rect.left() + 8.0, stage.bottom() + 22.0),
                egui::Align2::LEFT_TOP,
                desc,
                egui::FontId::proportional(10.0),
                text_muted(),
            );

            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let activated = resp.clicked()
                || (resp.has_focus()
                    && ui.input(|i| {
                        i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)
                    }));
            if activated && !selected {
                *current = mode;
                changed = true;
            }
        }
    });
    changed
}
