mod screensaver;

pub(crate) use self::screensaver::{load_ss_cover_wash, screensaver_bg_tiles};

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};
use kr_core::config::{DisplayMode, InterludeStyle};

use crate::theme::{
    CONTROL_RADIUS, accent, border_hover, border_subtle, is_dark, mix_color, stage_dark,
    surface_card, surface_elevated, text_muted, text_primary,
};

fn tile_widths(avail: f32, count: usize, gap: f32, min_w: f32) -> Vec<f32> {
    let total_gap = gap * (count.saturating_sub(1)) as f32;
    let raw = ((avail - total_gap) / count as f32).max(min_w);
    let base = raw.floor();
    let mut rem = ((avail - total_gap) - base * count as f32).round().max(0.0) as usize;
    (0..count)
        .map(|_| {
            if rem > 0 {
                rem -= 1;
                base + 1.0
            } else {
                base
            }
        })
        .collect()
}

const KASHI_STAR_VERTS: [(f32, f32); 8] = [
    (0.0, -1.00),
    (0.26, -0.25),
    (0.82, 0.0),
    (0.26, 0.27),
    (0.0, 1.18),
    (-0.26, 0.27),
    (-0.82, 0.0),
    (-0.26, -0.25),
];

fn tile_frame(ui: &egui::Ui, rect: Rect, selected: bool, hovered: bool, has_focus: bool) {
    let p = ui.painter();
    let acc = accent();
    let fill = if selected {
        mix_color(surface_card(), acc, if is_dark() { 0.14 } else { 0.08 })
    } else if hovered {
        mix_color(surface_elevated(), text_primary(), 0.03)
    } else {
        surface_card()
    };
    let stroke = if selected {
        Stroke::new(1.5, acc)
    } else if hovered {
        Stroke::new(1.0, border_hover())
    } else {
        Stroke::new(1.0, border_subtle())
    };
    p.rect_filled(rect, 12.0, fill);
    p.rect_stroke(rect, 12.0, stroke, egui::StrokeKind::Inside);
    if has_focus {
        p.rect_stroke(
            rect.expand(1.5),
            CONTROL_RADIUS + 5.0,
            Stroke::new(1.5, crate::theme::border_focus()),
            egui::StrokeKind::Outside,
        );
    }
}

pub(crate) fn display_mode_tiles(ui: &mut egui::Ui, current: &mut DisplayMode) -> bool {
    let items = [
        (
            DisplayMode::Classic,
            "Classic",
            "Single clean subtitle line",
        ),
        (DisplayMode::Edit, "Edit", "Expressive stacked typography"),
        (
            DisplayMode::Typewriter,
            "Typewriter",
            "Character reveal cursor",
        ),
    ];
    let gap = 10.0;
    let avail = ui.available_width();
    let widths = tile_widths(avail, items.len(), gap, 120.0);
    let mut changed = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
        for ((mode, title, desc), card_w) in items.into_iter().zip(widths) {
            let selected = *current == mode;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 114.0), Sense::click());
            tile_frame(ui, rect, selected, resp.hovered(), resp.has_focus());

            let stage = Rect::from_min_size(
                Pos2::new(rect.left() + 12.0, rect.top() + 12.0),
                Vec2::new(rect.width() - 24.0, 56.0),
            );
            let p = ui.painter();
            p.rect_filled(stage, 8.0, stage_dark());
            p.rect_stroke(
                stage,
                8.0,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 16)),
                egui::StrokeKind::Inside,
            );

            let acc = accent();
            let dim = Color32::from_rgba_unmultiplied(255, 255, 255, 64);
            let bright = Color32::from_rgba_unmultiplied(255, 255, 255, 240);
            let inner_w = stage.width() - 20.0;
            let lx = stage.left() + 10.0;
            let cy = stage.center().y;
            match mode {
                DisplayMode::Classic => {
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx, cy - 7.5),
                            Vec2::new(inner_w * 0.45, 5.0),
                        ),
                        2.5,
                        dim,
                    );
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx, cy + 1.5),
                            Vec2::new(inner_w * 0.82, 7.0),
                        ),
                        3.5,
                        bright,
                    );
                }
                DisplayMode::Edit => {
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx, cy - 13.5),
                            Vec2::new(inner_w * 0.40, 5.0),
                        ),
                        2.5,
                        dim,
                    );
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx, cy - 5.0),
                            Vec2::new(inner_w * 0.92, 11.0),
                        ),
                        3.5,
                        acc,
                    );
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx, cy + 9.5),
                            Vec2::new(inner_w * 0.58, 5.0),
                        ),
                        2.5,
                        dim,
                    );
                }
                DisplayMode::Typewriter => {
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx, cy - 6.0),
                            Vec2::new(inner_w * 0.68, 7.0),
                        ),
                        3.5,
                        bright,
                    );
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx, cy + 4.5),
                            Vec2::new(inner_w * 0.18, 3.0),
                        ),
                        1.5,
                        acc,
                    );
                }
            }

            p.text(
                Pos2::new(rect.left() + 12.0, stage.bottom() + 9.0),
                egui::Align2::LEFT_TOP,
                title,
                egui::FontId::new(12.5, egui::FontFamily::Name("bold".into())),
                text_primary(),
            );
            p.text(
                Pos2::new(rect.left() + 12.0, stage.bottom() + 26.0),
                egui::Align2::LEFT_TOP,
                desc,
                egui::FontId::proportional(11.0),
                text_muted(),
            );

            if resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
                && !selected
            {
                *current = mode;
                changed = true;
            }
        }
    });
    changed
}

fn draw_kashi_star(
    p: &egui::Painter,
    cx: f32,
    cy: f32,
    scale: f32,
    rot: f32,
    fill: Color32,
    stroke: Option<Stroke>,
) {
    let (sin_r, cos_r) = rot.sin_cos();
    let pts: Vec<Pos2> = KASHI_STAR_VERTS
        .iter()
        .map(|(vx, vy)| {
            let rx = vx * cos_r - vy * sin_r;
            let ry = vx * sin_r + vy * cos_r;
            Pos2::new(cx + rx * scale, cy + ry * scale)
        })
        .collect();
    if let Some(st) = stroke {
        p.add(egui::Shape::closed_line(pts, st));
    } else {
        // Fan-triangulate from center so the concave 8-point star renders sharp without convex fill artifacts.
        let mut mesh = egui::epaint::Mesh::default();
        mesh.colored_vertex(Pos2::new(cx, cy), fill);
        for &pt in &pts {
            mesh.colored_vertex(pt, fill);
        }
        let n = pts.len() as u32;
        for i in 0..n {
            mesh.add_triangle(0, 1 + i, 1 + ((i + 1) % n));
        }
        p.add(egui::Shape::mesh(mesh));
    }
}

pub(crate) fn interlude_style_tiles(ui: &mut egui::Ui, current: &mut InterludeStyle) -> bool {
    let items = [
        (InterludeStyle::Dots, "Dots", "3 pulsing dots"),
        (InterludeStyle::CountdownRing, "Ring", "Countdown arc + dot"),
        (InterludeStyle::Waveform, "Wave", "Dual sine wave"),
        (InterludeStyle::Spectrum, "Spectrum", "7 balanced bars"),
        (InterludeStyle::Spark, "Spark", "Kashi star + orbit"),
    ];
    let gap = 8.0;
    let avail = ui.available_width();
    let widths = tile_widths(avail, items.len(), gap, 64.0);
    let mut changed = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
        for ((style, label, desc), card_w) in items.into_iter().zip(widths) {
            let selected = *current == style;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 98.0), Sense::click());
            let p = ui.painter();
            let acc = accent();
            let base_bg = mix_color(surface_elevated(), crate::theme::bg_base(), 0.45);
            let fill = if selected {
                mix_color(surface_elevated(), acc, if is_dark() { 0.14 } else { 0.08 })
            } else if resp.hovered() {
                surface_elevated()
            } else {
                base_bg
            };
            let stroke = if selected {
                Stroke::new(1.5, acc)
            } else if resp.hovered() {
                Stroke::new(1.0, border_hover())
            } else {
                Stroke::new(1.0, border_subtle())
            };
            p.rect_filled(rect, 10.0, fill);
            p.rect_stroke(rect, 10.0, stroke, egui::StrokeKind::Inside);

            let stage = Rect::from_min_size(
                Pos2::new(rect.left() + 8.0, rect.top() + 8.0),
                Vec2::new(rect.width() - 16.0, 50.0),
            );
            p.rect_filled(stage, 7.0, stage_dark());
            p.rect_stroke(
                stage,
                7.0,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 16)),
                egui::StrokeKind::Inside,
            );

            let c0 = acc;
            let c1 = mix_color(c0, Color32::WHITE, 0.44);
            let c2 = Color32::WHITE;
            let s = (stage.width() / 118.0).clamp(0.72, 1.0);
            let cx = stage.center().x;
            let cy = stage.center().y;

            match style {
                InterludeStyle::Dots => {
                    let step = 22.0 * s;
                    let r = 6.0 * s;
                    let now_secs = 0.45_f64;
                    let cols = [c0, c1, c2];
                    for (k, col) in cols.iter().enumerate() {
                        let pulse = 0.5 + 0.5 * ((now_secs * 4.0 - k as f64 * 0.9).sin() as f32);
                        let a = (0.35 + 0.65 * pulse).clamp(0.0, 1.0);
                        let rr = r * (0.8 + 0.35 * pulse);
                        let x = cx + (k as f32 - 1.0) * step;
                        let y = cy + 2.0 * s - 4.0 * s * pulse;
                        let rgba = Color32::from_rgba_unmultiplied(
                            col.r(),
                            col.g(),
                            col.b(),
                            (a * 255.0).round() as u8,
                        );
                        p.circle_filled(Pos2::new(x, y), rr, rgba);
                    }
                }
                InterludeStyle::CountdownRing => {
                    let r = 15.0 * s;
                    let stroke_w = (3.2 * s).max(1.8);
                    let track_col = Color32::from_rgba_unmultiplied(c0.r(), c0.g(), c0.b(), 62);
                    p.circle_stroke(Pos2::new(cx, cy), r, Stroke::new(stroke_w, track_col));
                    let progress = 0.68_f32;
                    let sweep = progress * TAU;
                    let segs = 36usize;
                    let arc_col = mix_color(c0, c1, progress);
                    let pts: Vec<Pos2> = (0..=segs)
                        .map(|i| {
                            let a = -FRAC_PI_2 + sweep * (i as f32 / segs as f32);
                            Pos2::new(cx + a.cos() * r, cy + a.sin() * r)
                        })
                        .collect();
                    let cap_r = stroke_w * 0.5;
                    if let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
                        p.circle_filled(first, cap_r, arc_col);
                        p.circle_filled(last, cap_r, arc_col);
                    }
                    p.add(egui::Shape::line(pts, Stroke::new(stroke_w, arc_col)));
                    p.circle_filled(
                        Pos2::new(cx, cy),
                        3.4 * s,
                        Color32::from_rgba_unmultiplied(c2.r(), c2.g(), c2.b(), 200),
                    );
                }
                InterludeStyle::Waveform => {
                    let hw = (42.0 * s).min(stage.width() * 0.40);
                    let steps = 40usize;
                    let amp = 10.5 * s;
                    let phase = 0.0_f32;
                    let make_wave = |freq: f32, ph_off: f32, amp_mul: f32| -> Vec<Pos2> {
                        (0..=steps)
                            .map(|i| {
                                let u = i as f32 / steps as f32;
                                let x = cx - hw + u * hw * 2.0;
                                let env = (u * PI).sin().max(0.0).powf(1.25);
                                let y = cy
                                    + (u * TAU * freq - phase + ph_off).sin() * amp * amp_mul * env;
                                Pos2::new(x, y)
                            })
                            .collect()
                    };
                    let halo = Color32::from_rgba_unmultiplied(c1.r(), c1.g(), c1.b(), 108);
                    let halo_pts = make_wave(1.6, 1.1, 0.72);
                    let halo_w = (5.2 * s).max(2.2);
                    if let (Some(&a), Some(&b)) = (halo_pts.first(), halo_pts.last()) {
                        p.circle_filled(a, halo_w * 0.5, halo);
                        p.circle_filled(b, halo_w * 0.5, halo);
                    }
                    p.add(egui::Shape::line(halo_pts, Stroke::new(halo_w, halo)));
                    let core_pts = make_wave(2.0, 0.0, 1.0);
                    let core_w = (2.8 * s).max(1.5);
                    let core_col = Color32::from_rgba_unmultiplied(c0.r(), c0.g(), c0.b(), 242);
                    if let (Some(&a), Some(&b)) = (core_pts.first(), core_pts.last()) {
                        p.circle_filled(a, core_w * 0.5, core_col);
                        p.circle_filled(b, core_w * 0.5, core_col);
                    }
                    p.add(egui::Shape::line(core_pts, Stroke::new(core_w, core_col)));
                }
                InterludeStyle::Spectrum => {
                    let bars = 7usize;
                    let gap_b = 9.0 * s;
                    let width = (4.2 * s).max(2.4);
                    let total_w = gap_b * (bars - 1) as f32;
                    let now_secs = 1.05_f64;
                    let beat = 0.32_f32;
                    for i in 0..bars {
                        let u = i as f32 / (bars - 1) as f32;
                        let center_bias = 1.0 - (u * 2.0 - 1.0).abs() * 0.45;
                        let w1 = 0.5 + 0.5 * ((now_secs * 5.8 + i as f64 * 0.85).sin() as f32);
                        let w2 = 0.5 + 0.5 * ((now_secs * 3.1 - i as f64 * 1.4).cos() as f32);
                        let level = (0.25
                            + (0.45 * w1 + 0.30 * w2) * center_bias
                            + 0.38 * beat * center_bias)
                            .clamp(0.18, 1.15);
                        let hh = 11.5 * level * s;
                        let col = if u < 0.5 {
                            mix_color(c0, c1, u * 2.0)
                        } else {
                            mix_color(c1, c2, (u - 0.5) * 2.0)
                        };
                        let a = (0.55 + 0.45 * level.min(1.0)).clamp(0.0, 1.0);
                        let rgba = Color32::from_rgba_unmultiplied(
                            col.r(),
                            col.g(),
                            col.b(),
                            (a * 255.0).round() as u8,
                        );
                        let x = cx - total_w * 0.5 + i as f32 * gap_b;
                        let bar =
                            Rect::from_center_size(Pos2::new(x, cy), Vec2::new(width, hh * 2.0));
                        p.rect_filled(bar, width * 0.5, rgba);
                    }
                }
                InterludeStyle::Spark => {
                    let scale = 14.5 * s;
                    let rot = 0.04_f32;
                    let halo = Color32::from_rgba_unmultiplied(c1.r(), c1.g(), c1.b(), 74);
                    draw_kashi_star(p, cx, cy, scale * 1.24, rot, halo, None);
                    draw_kashi_star(p, cx, cy, scale, rot, mix_color(c0, c2, 0.25), None);
                    draw_kashi_star(
                        p,
                        cx,
                        cy,
                        scale * 0.66,
                        rot,
                        Color32::TRANSPARENT,
                        Some(Stroke::new(
                            (1.2 * s).max(0.9),
                            Color32::from_rgba_unmultiplied(255, 255, 255, 115),
                        )),
                    );
                    for k in 0..2 {
                        let angle = 0.35 + k as f32 * PI;
                        let ox = cx + angle.cos() * (22.0 * s);
                        let oy = cy + angle.sin() * (8.5 * s);
                        let col = if k == 0 { c1 } else { c2 };
                        draw_kashi_star(
                            p,
                            ox,
                            oy,
                            4.0 * s,
                            -rot,
                            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 184),
                            None,
                        );
                    }
                }
            }

            p.text(
                Pos2::new(rect.left() + 9.0, stage.bottom() + 6.0),
                egui::Align2::LEFT_TOP,
                label,
                egui::FontId::new(11.5, egui::FontFamily::Name("bold".into())),
                text_primary(),
            );
            p.text(
                Pos2::new(rect.left() + 9.0, stage.bottom() + 20.0),
                egui::Align2::LEFT_TOP,
                desc,
                egui::FontId::proportional(10.0),
                text_muted(),
            );

            if resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
                && !selected
            {
                *current = style;
                changed = true;
            }
        }
    });
    changed
}
