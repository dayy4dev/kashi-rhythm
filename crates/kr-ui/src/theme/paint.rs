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
