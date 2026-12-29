mod screensaver;

pub(crate) use self::screensaver::{load_ss_cover_wash, screensaver_bg_tiles};

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};
use kr_core::config::{DisplayMode, InterludeStyle};

use crate::theme::{
    CONTROL_RADIUS, accent, accent_2, border_hover, border_subtle, is_dark, mix_color, stage_dark,
    surface_card, surface_elevated, text_muted, text_primary,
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
    let card_w = ((avail - gap * 2.0) / 3.0).max(150.0);
    let mut changed = false;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
        for (mode, title, desc) in items {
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
        (InterludeStyle::Dots, "Dots", "3 pulsing dots"),
        (InterludeStyle::CountdownRing, "Ring", "Countdown arc + dot"),
        (InterludeStyle::Waveform, "Wave", "Dual sine wave"),
        (InterludeStyle::Spectrum, "Spectrum", "7 balanced bars"),
        (InterludeStyle::Spark, "Spark", "Kashi star + orbit"),
    ];
    let gap = 8.0;
    let avail = ui.available_width();
    let cols = if avail >= 480.0 { 5 } else { 3 };
    let card_w = ((avail - gap * (cols - 1) as f32) / cols as f32).max(88.0);
    let mut changed = false;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
        for (style, label, desc) in items {
            let selected = *current == style;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 96.0), Sense::click());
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
                Vec2::new(rect.width() - 16.0, 48.0),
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
            let cx = stage.center().x;
            let cy = stage.center().y;

            match style {
                InterludeStyle::Dots => {
                    let step = 20.0_f32.min(stage.width() * 0.24);
                    let lifts = [-2.0_f32, -0.5, 1.0];
                    let radii = [6.0_f32, 5.4, 4.6];
                    let alphas = [242u8, 182, 114];
                    let cols = [c0, c1, c2];
                    for k in 0..3 {
                        let x = cx + (k as f32 - 1.0) * step;
                        let col = Color32::from_rgba_unmultiplied(
                            cols[k].r(),
                            cols[k].g(),
                            cols[k].b(),
                            alphas[k],
                        );
                        p.circle_filled(Pos2::new(x, cy + lifts[k]), radii[k], col);
                    }
                }
                InterludeStyle::CountdownRing => {
                    let r = 13.5;
                    let track_col = Color32::from_rgba_unmultiplied(c0.r(), c0.g(), c0.b(), 62);
                    p.circle_stroke(Pos2::new(cx, cy), r, Stroke::new(3.0, track_col));
                    let segs = 28usize;
                    let sweep = 0.68 * TAU;
                    let pts: Vec<Pos2> = (0..=segs)
                        .map(|i| {
                            let a = -FRAC_PI_2 + sweep * (i as f32 / segs as f32);
                            Pos2::new(cx + a.cos() * r, cy + a.sin() * r)
                        })
                        .collect();
                    p.add(egui::Shape::line(pts, Stroke::new(3.0, c0)));
                    p.circle_filled(
                        Pos2::new(cx, cy),
                        3.6,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                    );
                }
                InterludeStyle::Waveform => {
                    let hw = (stage.width() * 0.37).min(38.0);
                    let steps = 32usize;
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
                    let halo = Color32::from_rgba_unmultiplied(c1.r(), c1.g(), c1.b(), 108);
                    p.add(egui::Shape::line(
                        make_wave(1.6, 1.1, 7.6),
                        Stroke::new(4.6, halo),
                    ));
                    p.add(egui::Shape::line(
                        make_wave(2.0, 0.0, 10.2),
                        Stroke::new(2.5, c0),
                    ));
                }
                InterludeStyle::Spectrum => {
                    let bars = 7usize;
                    let gap_b = 8.4_f32.min(stage.width() * 0.11);
                    let total_w = gap_b * (bars - 1) as f32;
                    let levels = [0.46_f32, 0.62, 0.78, 1.0, 0.96, 0.70, 0.40];
                    for (i, lvl) in levels.iter().enumerate() {
                        let u = i as f32 / (bars - 1) as f32;
                        let col = if u < 0.5 {
                            mix_color(c0, c1, u * 2.0)
                        } else {
                            mix_color(c1, c2, (u - 0.5) * 2.0)
                        };
                        let x = cx - total_w * 0.5 + i as f32 * gap_b;
                        let hh = 11.2 * lvl;
                        p.line_segment(
                            [Pos2::new(x, cy - hh), Pos2::new(x, cy + hh)],
                            Stroke::new(3.6, col),
                        );
                    }
                }
                InterludeStyle::Spark => {
                    let halo = Color32::from_rgba_unmultiplied(c1.r(), c1.g(), c1.b(), 76);
                    draw_kashi_star(p, cx + 1.0, cy, 13.6, halo, None);
                    draw_kashi_star(p, cx + 1.0, cy, 10.8, c0, None);
                    draw_kashi_star(
                        p,
                        cx + 1.0,
                        cy,
                        6.8,
                        Color32::TRANSPARENT,
                        Some(Stroke::new(
                            1.0,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 118),
                        )),
                    );
                    draw_kashi_star(p, cx + 18.0, cy + 2.0, 3.6, c1, None);
                    draw_kashi_star(p, cx - 19.0, cy - 5.0, 3.4, c2, None);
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
    let _ = accent_2();
    changed
}
