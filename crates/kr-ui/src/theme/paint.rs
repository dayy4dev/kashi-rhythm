use std::f32::consts::{FRAC_PI_2, PI};

use egui::epaint::Mesh;
use egui::{Color32, Painter, Pos2, Rect, Stroke};

use super::{accent, is_dark, mix_color};

fn paint_rounded_grad(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    start: Color32,
    end: Color32,
    vertical: bool,
) {
    let w = rect.width();
    let h = rect.height();
    if w <= 0.5 || h <= 0.5 {
        return;
    }
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    let r_in = (r - 0.35).max(0.0);
    let r_out = r + 0.55;
    let corners = [
        (
            Pos2::new(rect.left() + r, rect.top() + r),
            PI,
            PI + FRAC_PI_2,
        ),
        (
            Pos2::new(rect.right() - r, rect.top() + r),
            PI + FRAC_PI_2,
            2.0 * PI,
        ),
        (
            Pos2::new(rect.right() - r, rect.bottom() - r),
            0.0,
            FRAC_PI_2,
        ),
        (Pos2::new(rect.left() + r, rect.bottom() - r), FRAC_PI_2, PI),
    ];

    let sample = |p: Pos2| {
        let t = if vertical {
            (p.y - rect.top()) / h
        } else {
            (p.x - rect.left()) / w
        };
        mix_color(start, end, t)
    };

    let segs = if r >= 4.0 { 6usize } else { 4usize };
    let mut inner_pts: Vec<(Pos2, Pos2)> = Vec::with_capacity(4 * (segs + 1));
    for (center, a0, a1) in corners {
        for i in 0..=segs {
            let a = a0 + (a1 - a0) * (i as f32 / segs as f32);
            let (sy, cx) = a.sin_cos();
            let p_in = Pos2::new(center.x + cx * r_in, center.y + sy * r_in);
            let p_out = Pos2::new(center.x + cx * r_out, center.y + sy * r_out);
            inner_pts.push((p_in, p_out));
        }
    }

    let n = inner_pts.len();
    let mut mesh = Mesh::default();
    let center_pos = rect.center();
    mesh.colored_vertex(center_pos, sample(center_pos));
    for &(p_in, p_out) in &inner_pts {
        let c = sample(p_in);
        mesh.colored_vertex(p_in, c);
        mesh.colored_vertex(p_out, Color32::TRANSPARENT);
    }
    for i in 0..n {
        let next = (i + 1) % n;
        let i_in = (1 + i * 2) as u32;
        let i_out = i_in + 1;
        let n_in = (1 + next * 2) as u32;
        let n_out = n_in + 1;
        mesh.add_triangle(0, i_in, n_in);
        mesh.add_triangle(i_in, i_out, n_out);
        mesh.add_triangle(i_in, n_out, n_in);
    }
    painter.add(egui::Shape::mesh(mesh));
}

pub fn paint_rounded_vgrad(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    bottom: Color32,
) {
    paint_rounded_grad(painter, rect, radius, top, bottom, true);
}

pub fn paint_hgrad_bar(painter: &Painter, rect: Rect, left: Color32, right: Color32) {
    paint_rounded_grad(painter, rect, rect.height() * 0.5, left, right, false);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StageGradKind {
    HeroDark,
    HeroLight,
    Notch,
}

#[derive(Clone)]
struct CachedStageGrad {
    key: (u32, u32, u8, u32),
    tex: egui::TextureHandle,
}

fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn blend_radial(rgb: &mut [f32; 3], col: Color32, alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    rgb[0] = lerp_f32(rgb[0], col.r() as f32, a);
    rgb[1] = lerp_f32(rgb[1], col.g() as f32, a);
    rgb[2] = lerp_f32(rgb[2], col.b() as f32, a);
}

pub fn paint_stage_gradient(ui: &egui::Ui, rect: Rect, radius: f32, kind: StageGradKind) {
    let acc = super::accent();
    let acc2 = super::accent_2();
    let acc_key = ((acc.r() as u32) << 16) | ((acc.g() as u32) << 8) | (acc.b() as u32);
    let acc2_key = ((acc2.r() as u32) << 16) | ((acc2.g() as u32) << 8) | (acc2.b() as u32);
    let kind_id = match kind {
        StageGradKind::HeroDark => 0u8,
        StageGradKind::HeroLight => 1u8,
        StageGradKind::Notch => 2u8,
    };
    let aspect = (rect.width() / rect.height().max(1.0)).clamp(1.2, 6.0);
    let aspect_q = (aspect * 20.0).round() as u32;
    let key = (acc_key, acc2_key, kind_id, aspect_q);
    let cache_id = egui::Id::unique(("kr_stage_grad_tex", kind_id));

    let tex = if let Some(existing) = ui.ctx().data(|d| d.get_temp::<CachedStageGrad>(cache_id))
        && existing.key == key
    {
        existing.tex
    } else {
        let w = 96usize;
        let h = 48usize;
        let mut pixels = vec![0u8; w * h * 4];
        for y in 0..h {
            let v = (y as f32 + 0.5) / h as f32;
            for x in 0..w {
                let u = (x as f32 + 0.5) / w as f32;
                let mut rgb = match kind {
                    StageGradKind::HeroDark => [0x0C as f32, 0x0C as f32, 0x10 as f32],
                    StageGradKind::HeroLight => [0xF2 as f32, 0xF2 as f32, 0xF7 as f32],
                    StageGradKind::Notch => [
                        lerp_f32(0x18 as f32, 0x0C as f32, v),
                        lerp_f32(0x1A as f32, 0x0D as f32, v),
                        lerp_f32(0x24 as f32, 0x12 as f32, v),
                    ],
                };
                match kind {
                    StageGradKind::HeroDark => {
                        let d1 = (((u - 0.18) * aspect * 0.55).powi(2) + (v - 0.20).powi(2)).sqrt();
                        let t1 = (1.0 - d1 / 0.85).clamp(0.0, 1.0);
                        blend_radial(&mut rgb, acc, 0.44 * t1 * t1);

                        let d2 = (((u - 0.86) * aspect * 0.55).powi(2) + (v - 0.82).powi(2)).sqrt();
                        let t2 = (1.0 - d2 / 0.90).clamp(0.0, 1.0);
                        blend_radial(&mut rgb, acc2, 0.55 * t2 * t2);
                    }
                    StageGradKind::HeroLight => {
                        let d1 = (((u - 0.18) * aspect * 0.55).powi(2) + (v - 0.20).powi(2)).sqrt();
                        let t1 = (1.0 - d1 / 0.85).clamp(0.0, 1.0);
                        blend_radial(&mut rgb, acc, 0.20 * t1 * t1);
                    }
                    StageGradKind::Notch => {
                        let d1 = (((u - 0.50) * aspect * 0.58).powi(2) + (v * 0.95).powi(2)).sqrt();
                        let t1 = (1.0 - d1 / 0.90).clamp(0.0, 1.0);
                        blend_radial(&mut rgb, acc, 0.34 * t1 * t1);
                    }
                }
                let idx = (y * w + x) * 4;
                pixels[idx] = rgb[0].round().clamp(0.0, 255.0) as u8;
                pixels[idx + 1] = rgb[1].round().clamp(0.0, 255.0) as u8;
                pixels[idx + 2] = rgb[2].round().clamp(0.0, 255.0) as u8;
                pixels[idx + 3] = 255;
            }
        }
        let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &pixels);
        let handle = ui.ctx().load_texture(
            format!("kr_stage_grad_{kind_id}"),
            img,
            egui::TextureOptions::LINEAR,
        );
        ui.ctx().data_mut(|d| {
            d.insert_temp(
                cache_id,
                CachedStageGrad {
                    key,
                    tex: handle.clone(),
                },
            );
        });
        handle
    };

    egui::Image::from_texture((tex.id(), rect.size()))
        .corner_radius(radius)
        .paint_at(ui, rect);
}

pub fn active_tint_gradient() -> (Color32, Color32, Color32) {
    let acc = accent();
    if is_dark() {
        let top = mix_color(Color32::from_rgb(0x34, 0x34, 0x3A), acc, 0.26);
        let bot = mix_color(Color32::from_rgb(0x23, 0x23, 0x28), acc, 0.12);
        let border = mix_color(Color32::from_rgb(0x46, 0x46, 0x4E), acc, 0.36);
        (top, bot, border)
    } else {
        let top = Color32::WHITE;
        let bot = mix_color(Color32::from_rgb(0xF5, 0xF5, 0xF8), acc, 0.10);
        let border = mix_color(Color32::from_rgb(0xD8, 0xD8, 0xE0), acc, 0.34);
        (top, bot, border)
    }
}

pub fn hide_tint_gradient() -> (Color32, Color32, Color32) {
    let danger = Color32::from_rgb(0xE0, 0x6C, 0x67);
    if is_dark() {
        let top = mix_color(Color32::from_rgb(0x2E, 0x2A, 0x2C), danger, 0.20);
        let bot = mix_color(Color32::from_rgb(0x23, 0x20, 0x22), danger, 0.09);
        let border = mix_color(Color32::from_rgb(0x48, 0x3E, 0x40), danger, 0.32);
        (top, bot, border)
    } else {
        let top = Color32::WHITE;
        let bot = mix_color(Color32::from_rgb(0xFA, 0xF5, 0xF5), danger, 0.09);
        let border = mix_color(Color32::from_rgb(0xE0, 0xD4, 0xD4), danger, 0.34);
        (top, bot, border)
    }
}

pub fn draw_check_icon(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size * 0.5;
    let stroke = Stroke::new(1.7, color);
    let p0 = Pos2::new(center.x - s * 0.72, center.y + s * 0.04);
    let p1 = Pos2::new(center.x - s * 0.18, center.y + s * 0.62);
    let p2 = Pos2::new(center.x + s * 0.78, center.y - s * 0.58);
    painter.line_segment([p0, p1], stroke);
    painter.line_segment([p1, p2], stroke);
}

/// Crisp counter-clockwise circular arrow icon for per-slider reset buttons.
pub fn draw_reset_icon(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.40;
    let stroke = Stroke::new(1.35, color);
    let start_deg = -135.0_f32;
    let end_deg = 145.0_f32;
    let segs = 14usize;
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let a = (start_deg + (end_deg - start_deg) * t).to_radians();
        pts.push(Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r));
    }
    let tip = pts[0];
    painter.add(egui::Shape::line(pts, stroke));
    let arm = size * 0.25;
    painter.line_segment([tip, Pos2::new(tip.x, tip.y - arm)], stroke);
    painter.line_segment([tip, Pos2::new(tip.x + arm, tip.y)], stroke);
}

pub fn draw_eye_off_icon(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let hw = size * 0.52;
    let hh = size * 0.30;
    let stroke = Stroke::new(1.25, color);
    let segs = 8usize;
    let mut upper = Vec::with_capacity(segs + 1);
    let mut lower = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let x = center.x - hw + t * hw * 2.0;
        let arch = (t * PI).sin() * hh;
        upper.push(Pos2::new(x, center.y - arch));
        lower.push(Pos2::new(x, center.y + arch));
    }
    painter.add(egui::Shape::line(upper, stroke));
    painter.add(egui::Shape::line(lower, stroke));
    painter.circle_filled(center, size * 0.13, color);
    painter.line_segment(
        [
            Pos2::new(center.x - hw * 0.85, center.y - hh * 1.45),
            Pos2::new(center.x + hw * 0.85, center.y + hh * 1.45),
        ],
        stroke,
    );
}

/// Crisp vector icons for the 9 sidebar navigation items (zero fonts, zero Unicode glyphs).
pub fn draw_nav_icon(painter: &Painter, center: Pos2, idx: u8, color: Color32) {
    let s = Stroke::new(1.4, color);
    let r = |dx: f32, dy: f32, w: f32, h: f32| {
        Rect::from_min_size(Pos2::new(center.x + dx, center.y + dy), egui::vec2(w, h))
    };
    match idx {
        // General: layout card with two text bars
        0 => {
            painter.rect_stroke(r(-6.0, -5.0, 12.0, 10.0), 2.0, s, egui::StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(center.x - 3.5, center.y - 1.5),
                    Pos2::new(center.x + 3.5, center.y - 1.5),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 3.5, center.y + 1.8),
                    Pos2::new(center.x + 1.2, center.y + 1.8),
                ],
                s,
            );
        }
        // Text FX: crisp T glyph
        1 => {
            painter.line_segment(
                [
                    Pos2::new(center.x - 5.0, center.y - 4.5),
                    Pos2::new(center.x + 5.0, center.y - 4.5),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y - 4.5),
                    Pos2::new(center.x, center.y + 5.0),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 2.6, center.y + 5.0),
                    Pos2::new(center.x + 2.6, center.y + 5.0),
                ],
                s,
            );
        }
        // Language: globe ring + crosshair lines
        2 => {
            painter.circle_stroke(center, 5.5, s);
            painter.line_segment(
                [
                    Pos2::new(center.x - 5.4, center.y),
                    Pos2::new(center.x + 5.4, center.y),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y - 5.4),
                    Pos2::new(center.x, center.y + 5.4),
                ],
                s,
            );
        }
        // Notch: monitor outline + top island notch pill
        3 => {
            painter.rect_stroke(r(-6.0, -4.5, 12.0, 9.0), 2.5, s, egui::StrokeKind::Inside);
            painter.rect_filled(r(-2.8, -4.5, 5.6, 2.8), 1.0, color);
        }
        // Screen Saver: vinyl ring + center dot
        4 => {
            painter.circle_stroke(center, 5.5, s);
            painter.circle_stroke(center, 1.9, s);
        }
        // Sources: three staggered horizontal lines
        5 => {
            painter.line_segment(
                [
                    Pos2::new(center.x - 5.5, center.y - 3.6),
                    Pos2::new(center.x + 5.5, center.y - 3.6),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 5.5, center.y),
                    Pos2::new(center.x + 2.2, center.y),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 5.5, center.y + 3.6),
                    Pos2::new(center.x + 4.4, center.y + 3.6),
                ],
                s,
            );
        }
        // Integrations: two linked rounded nodes
        6 => {
            painter.rect_stroke(r(-5.8, -5.5, 4.8, 4.8), 1.4, s, egui::StrokeKind::Inside);
            painter.rect_stroke(r(1.0, 0.7, 4.8, 4.8), 1.4, s, egui::StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(center.x - 1.0, center.y - 3.1),
                    Pos2::new(center.x + 3.4, center.y - 3.1),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + 3.4, center.y - 3.1),
                    Pos2::new(center.x + 3.4, center.y + 0.7),
                ],
                s,
            );
        }
        // Game Zones: frame with HUD corner box
        7 => {
            painter.rect_stroke(r(-6.0, -4.8, 12.0, 9.6), 1.8, s, egui::StrokeKind::Inside);
            painter.rect_stroke(r(-4.0, -0.2, 4.2, 3.2), 0.8, s, egui::StrokeKind::Inside);
        }
        // Updates & Logs: download arrow + base bar
        _ => {
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y - 5.2),
                    Pos2::new(center.x, center.y + 2.0),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 2.8, center.y - 0.8),
                    Pos2::new(center.x, center.y + 2.2),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + 2.8, center.y - 0.8),
                    Pos2::new(center.x, center.y + 2.2),
                ],
                s,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 5.0, center.y + 5.0),
                    Pos2::new(center.x + 5.0, center.y + 5.0),
                ],
                s,
            );
        }
    }
}
