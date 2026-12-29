mod screensaver;

pub(crate) use self::screensaver::screensaver_bg_tiles;

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};
use kr_core::config::{DisplayMode, InterludeStyle};

use crate::theme::{
    CONTROL_RADIUS, accent, accent_2, border_hover, border_subtle, is_dark, mix_color, stage_dark,
    surface_elevated, text_muted, text_primary,
};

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
        mix_color(surface_elevated(), acc, if is_dark() { 0.14 } else { 0.08 })
    } else if hovered {
        mix_color(surface_elevated(), text_primary(), 0.04)
    } else {
        surface_elevated()
    };
    let stroke = if selected {
        Stroke::new(1.5, acc)
    } else if hovered {
        Stroke::new(1.0, border_hover())
    } else {
        Stroke::new(1.0, border_subtle())
    };
    p.rect_filled(rect, CONTROL_RADIUS + 1.0, fill);
    p.rect_stroke(rect, CONTROL_RADIUS + 1.0, stroke, egui::StrokeKind::Inside);
    if has_focus {
        p.rect_stroke(
            rect.expand(1.5),
            CONTROL_RADIUS + 2.0,
            Stroke::new(1.5, crate::theme::border_focus()),
            egui::StrokeKind::Outside,
        );
    }
}

pub(crate) fn display_mode_tiles(ui: &mut egui::Ui, current: &mut DisplayMode) -> bool {
    let items = [
        (DisplayMode::Classic, "Classic", "Centered lines"),
        (DisplayMode::Edit, "Edit", "Stacked hero"),
        (DisplayMode::Typewriter, "Typewriter", "Typed lines"),
    ];
    let gap = 8.0;
    let avail = ui.available_width();
    let card_w = ((avail - gap * 2.0) / 3.0).max(96.0);
    let mut changed = false;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
        for (mode, title, desc) in items {
            let selected = *current == mode;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 92.0), Sense::click());
            tile_frame(ui, rect, selected, resp.hovered(), resp.has_focus());

            let stage = Rect::from_min_size(
                Pos2::new(rect.left() + 6.0, rect.top() + 6.0),
                Vec2::new(rect.width() - 12.0, 48.0),
            );
            let p = ui.painter();
            p.rect_filled(stage, 6.0, stage_dark());
            p.rect_stroke(
                stage,
                6.0,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
                egui::StrokeKind::Inside,
            );

            let acc = accent();
            let dim = Color32::from_rgba_unmultiplied(255, 255, 255, 76);
            let bright = Color32::from_rgba_unmultiplied(255, 255, 255, 238);
            let cx = stage.center().x;
            let cy = stage.center().y;
            match mode {
                DisplayMode::Classic => {
                    p.rect_filled(
                        Rect::from_center_size(Pos2::new(cx, cy - 10.0), Vec2::new(34.0, 3.0)),
                        1.5,
                        dim,
                    );
                    p.rect_filled(
                        Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(50.0, 5.0)),
                        2.5,
                        if selected { acc } else { bright },
                    );
                    p.rect_filled(
                        Rect::from_center_size(Pos2::new(cx, cy + 10.0), Vec2::new(30.0, 3.0)),
                        1.5,
                        dim,
                    );
                }
                DisplayMode::Edit => {
                    let s0 = Pos2::new(stage.left() + 14.0, cy - 9.0);
                    let s1 = Pos2::new(stage.left() + 12.0, cy + 1.0);
                    let s2 = Pos2::new(stage.left() + 16.0, cy + 11.0);
                    p.line_segment(
                        [s0, Pos2::new(s0.x + 28.0, s0.y - 3.0)],
                        Stroke::new(3.0, dim),
                    );
                    p.line_segment(
                        [s1, Pos2::new(s1.x + 56.0, s1.y - 5.5)],
                        Stroke::new(5.5, if selected { acc } else { bright }),
                    );
                    p.line_segment(
                        [s2, Pos2::new(s2.x + 36.0, s2.y - 3.5)],
                        Stroke::new(3.0, Color32::from_rgba_unmultiplied(255, 255, 255, 130)),
                    );
                }
                DisplayMode::Typewriter => {
                    let lx = stage.left() + 14.0;
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(lx, cy - 7.0), Vec2::new(40.0, 4.5)),
                        2.0,
                        bright,
                    );
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(lx + 43.0, cy - 9.0), Vec2::new(2.0, 8.5)),
                        1.0,
                        acc,
                    );
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(lx, cy + 4.0), Vec2::new(26.0, 3.0)),
                        1.5,
                        dim,
                    );
                }
            }

            let title_col = if selected {
                text_primary()
            } else {
                mix_color(text_primary(), text_muted(), 0.15)
            };
            p.text(
                Pos2::new(rect.left() + 8.0, stage.bottom() + 7.0),
                egui::Align2::LEFT_TOP,
                title,
                egui::FontId::new(11.5, egui::FontFamily::Name("bold".into())),
                title_col,
            );
            p.text(
                Pos2::new(rect.left() + 8.0, stage.bottom() + 22.0),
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
    fill: Color32,
    stroke: Option<Stroke>,
) {
    let pts: Vec<Pos2> = KASHI_STAR_VERTS
        .iter()
        .map(|(vx, vy)| Pos2::new(cx + vx * scale, cy + vy * scale))
        .collect();
    if let Some(st) = stroke {
        p.add(egui::Shape::closed_line(pts, st));
    } else {
        p.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
    }
}

pub(crate) fn interlude_style_tiles(ui: &mut egui::Ui, current: &mut InterludeStyle) -> bool {
    let items = [
        (InterludeStyle::Dots, "Dots"),
        (InterludeStyle::CountdownRing, "Ring"),
        (InterludeStyle::Waveform, "Wave"),
        (InterludeStyle::Spectrum, "Spectrum"),
        (InterludeStyle::Spark, "Spark"),
    ];
    let gap = 6.0;
    let avail = ui.available_width();
    let card_w = ((avail - gap * 4.0) / 5.0).max(66.0);
    let mut changed = false;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
        for (style, label) in items {
            let selected = *current == style;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 68.0), Sense::click());
            tile_frame(ui, rect, selected, resp.hovered(), resp.has_focus());

            let stage = Rect::from_min_size(
                Pos2::new(rect.left() + 5.0, rect.top() + 5.0),
                Vec2::new(rect.width() - 10.0, 38.0),
            );
            let p = ui.painter();
            p.rect_filled(stage, 5.5, stage_dark());
            p.rect_stroke(
                stage,
                5.5,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 16)),
                egui::StrokeKind::Inside,
            );

            let c0 = accent();
            let c1 = mix_color(c0, Color32::WHITE, 0.34);
            let c2 = mix_color(accent_2(), c0, 0.65);
            let cx = stage.center().x;
            let cy = stage.center().y;

            match style {
                InterludeStyle::Dots => {
                    let cols = [c0, c1, c2];
                    let step = 12.0_f32.min(stage.width() * 0.24);
                    let lifts = [0.0, -3.2, -1.2];
                    let radii = [3.6, 4.4, 3.8];
                    for (k, col) in cols.iter().enumerate() {
                        let x = cx + (k as f32 - 1.0) * step;
                        p.circle_filled(Pos2::new(x, cy + lifts[k] + 1.0), radii[k], *col);
                    }
                }
                InterludeStyle::CountdownRing => {
                    let r = 10.5;
                    let track_col = Color32::from_rgba_unmultiplied(c0.r(), c0.g(), c0.b(), 64);
                    p.circle_stroke(Pos2::new(cx, cy), r, Stroke::new(2.4, track_col));
                    let segs = 24usize;
                    let sweep = 0.68 * TAU;
                    let pts: Vec<Pos2> = (0..=segs)
                        .map(|i| {
                            let a = -FRAC_PI_2 + sweep * (i as f32 / segs as f32);
                            Pos2::new(cx + a.cos() * r, cy + a.sin() * r)
                        })
                        .collect();
                    p.add(egui::Shape::line(pts, Stroke::new(2.4, c0)));
                    p.circle_filled(Pos2::new(cx, cy), 2.8, c1);
                }
                InterludeStyle::Waveform => {
                    let hw = (stage.width() * 0.37).min(24.0);
                    let steps = 28usize;
                    let make_wave = |freq: f32, ph: f32, amp: f32| -> Vec<Pos2> {
                        (0..=steps)
                            .map(|i| {
                                let u = i as f32 / steps as f32;
                                let x = cx - hw + u * hw * 2.0;
                                let env = (u * PI).sin().max(0.0).powf(1.25);
                                let y = cy + (u * TAU * freq + ph).sin() * amp * env;
                                Pos2::new(x, y)
                            })
                            .collect()
                    };
                    let halo = Color32::from_rgba_unmultiplied(c1.r(), c1.g(), c1.b(), 105);
                    p.add(egui::Shape::line(
                        make_wave(1.6, 1.1, 6.2),
                        Stroke::new(3.4, halo),
                    ));
                    p.add(egui::Shape::line(
                        make_wave(2.0, 0.0, 8.6),
                        Stroke::new(1.8, c0),
                    ));
                }
                InterludeStyle::Spectrum => {
                    let bars = 7usize;
                    let gap_b = 5.4_f32.min(stage.width() * 0.11);
                    let total_w = gap_b * (bars - 1) as f32;
                    let levels = [0.38_f32, 0.68, 0.92, 1.0, 0.76, 0.56, 0.34];
                    for (i, lvl) in levels.iter().enumerate() {
                        let u = i as f32 / (bars - 1) as f32;
                        let col = if u < 0.5 {
                            mix_color(c0, c1, u * 2.0)
                        } else {
                            mix_color(c1, c2, (u - 0.5) * 2.0)
                        };
                        let x = cx - total_w * 0.5 + i as f32 * gap_b;
                        let hh = 9.8 * lvl;
                        p.line_segment(
                            [Pos2::new(x, cy - hh), Pos2::new(x, cy + hh)],
                            Stroke::new(2.5, col),
                        );
                    }
                }
                InterludeStyle::Spark => {
                    let halo = Color32::from_rgba_unmultiplied(c1.r(), c1.g(), c1.b(), 72);
                    draw_kashi_star(p, cx, cy, 11.2, halo, None);
                    draw_kashi_star(p, cx, cy, 8.8, c0, None);
                    draw_kashi_star(
                        p,
                        cx,
                        cy,
                        5.4,
                        Color32::TRANSPARENT,
                        Some(Stroke::new(
                            0.9,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 130),
                        )),
                    );
                    draw_kashi_star(p, cx + 13.0, cy - 5.5, 2.6, c1, None);
                    draw_kashi_star(p, cx - 13.0, cy + 5.5, 2.4, c2, None);
                }
            }

            p.text(
                Pos2::new(rect.center().x, stage.bottom() + 6.0),
                egui::Align2::CENTER_TOP,
                label,
                egui::FontId::new(
                    10.5,
                    if selected {
                        egui::FontFamily::Name("bold".into())
                    } else {
                        egui::FontFamily::Proportional
                    },
                ),
                if selected {
                    text_primary()
                } else {
                    text_muted()
                },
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
