use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};
use kr_core::config::EditTemplate;

use super::{draw_kashi_star, tile_frame, tile_widths};
use crate::theme::{accent, mix_color, stage_dark, text_muted, text_primary};

pub(crate) fn edit_template_tiles(
    ui: &mut egui::Ui,
    current: &mut EditTemplate,
    paper_dark: bool,
) -> bool {
    let items = [
        (EditTemplate::Original, "Original", "Stacked & tilted lines"),
        (EditTemplate::Block, "Kinetic Block", "Poster stack & slice"),
        (EditTemplate::Paper, "Paper Cutout", "Torn scraps & washi"),
        (
            EditTemplate::Editorial,
            "Editorial",
            "Sans, serif & brackets",
        ),
    ];
    let gap = 10.0;
    let avail = ui.available_width();
    let widths = tile_widths(avail, items.len(), gap, 108.0);
    let mut changed = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
        for ((tpl, title, desc), card_w) in items.into_iter().zip(widths) {
            let selected = *current == tpl;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 120.0), Sense::click());
            tile_frame(
                ui,
                rect,
                selected,
                resp.hovered(),
                crate::theme::show_focus_ring(&resp),
            );

            let stage = Rect::from_min_size(
                Pos2::new(rect.left() + 10.0, rect.top() + 10.0),
                Vec2::new(rect.width() - 20.0, 58.0),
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
            let dim = Color32::from_rgba_unmultiplied(255, 255, 255, 76);
            let bright = Color32::from_rgba_unmultiplied(255, 255, 255, 240);
            let cx = stage.center().x;
            let cy = stage.center().y;
            let iw = stage.width() - 20.0;
            let lx = stage.left() + 10.0;

            match tpl {
                EditTemplate::Original => {
                    let tilted =
                        |x0: f32, x1: f32, yc: f32, hl: f32, hr: f32, sl: f32, c: Color32| {
                            let yl = yc - sl * 0.5;
                            let yr = yc + sl * 0.5;
                            let pts = vec![
                                Pos2::new(x0, yl - hl * 0.5),
                                Pos2::new(x1, yr - hr * 0.5),
                                Pos2::new(x1, yr + hr * 0.5),
                                Pos2::new(x0, yl + hl * 0.5),
                            ];
                            p.add(egui::Shape::convex_polygon(pts, c, Stroke::NONE));
                        };
                    tilted(lx, lx + iw * 0.44, cy - 12.0, 4.5, 3.5, -2.5, dim);
                    tilted(lx + iw * 0.08, lx + iw * 0.80, cy, 9.0, 6.8, -4.5, acc);
                    tilted(lx + iw * 0.46, lx + iw, cy + 12.0, 3.5, 4.5, 2.8, dim);
                }
                EditTemplate::Block => {
                    // Light header bar, thick growing poster bars, vertical pillar, and Kashi star.
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx + 4.0, cy - 18.0),
                            Vec2::new(iw * 0.34, 3.2),
                        ),
                        1.2,
                        dim,
                    );
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx + 4.0, cy - 11.0),
                            Vec2::new(iw * 0.62, 10.0),
                        ),
                        1.6,
                        bright,
                    );
                    // Sliced accent strip peeking slightly right.
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx + 8.0, cy + 1.5),
                            Vec2::new(iw * 0.58, 4.5),
                        ),
                        1.0,
                        mix_color(bright, acc, 0.55),
                    );
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx + 4.0, cy + 7.5),
                            Vec2::new(iw * 0.62, 10.0),
                        ),
                        1.6,
                        acc,
                    );
                    // Vertical pillar block on the right edge.
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(lx + iw * 0.73, cy - 11.0),
                            Vec2::new(8.5, 28.5),
                        ),
                        1.6,
                        bright,
                    );
                    draw_kashi_star(p, lx + iw * 0.89, cy - 14.5, 4.2, 0.12, acc, None);
                }
                EditTemplate::Paper => {
                    let paper_fill = if paper_dark {
                        Color32::from_rgb(40, 39, 46)
                    } else {
                        Color32::from_rgb(245, 241, 233)
                    };
                    let ink_fill = if paper_dark {
                        Color32::from_rgb(242, 238, 230)
                    } else {
                        Color32::from_rgb(26, 25, 29)
                    };
                    let scrap = |sc: Pos2, w: f32, h: f32, ang: f32| {
                        let (s, c) = ang.sin_cos();
                        let rot = |dx: f32, dy: f32| {
                            Pos2::new(sc.x + dx * c - dy * s, sc.y + dx * s + dy * c)
                        };
                        let hw = w * 0.5;
                        let hh = h * 0.5;
                        let pts = vec![
                            rot(-hw, -hh),
                            rot(hw, -hh + 0.8),
                            rot(hw - 0.8, hh),
                            rot(-hw + 0.6, hh - 0.6),
                        ];
                        p.add(egui::Shape::convex_polygon(pts, paper_fill, Stroke::NONE));
                        let stroke_pts = vec![rot(-hw * 0.66, 0.0), rot(hw * 0.66, 0.0)];
                        p.add(egui::Shape::line(stroke_pts, Stroke::new(2.2, ink_fill)));
                    };
                    scrap(Pos2::new(cx - 18.0, cy - 10.5), 34.0, 14.5, -0.14);
                    scrap(Pos2::new(cx + 17.0, cy - 2.0), 38.0, 15.5, 0.12);
                    scrap(Pos2::new(cx - 4.0, cy + 12.5), 32.0, 13.5, -0.07);
                    // Washi tape accent strip across top-left scrap.
                    let tape_col = Color32::from_rgba_unmultiplied(acc.r(), acc.g(), acc.b(), 190);
                    let tape_pts = vec![
                        Pos2::new(cx - 32.0, cy - 19.5),
                        Pos2::new(cx - 17.0, cy - 22.0),
                        Pos2::new(cx - 16.0, cy - 16.5),
                        Pos2::new(cx - 31.0, cy - 14.0),
                    ];
                    p.add(egui::Shape::convex_polygon(
                        tape_pts,
                        tape_col,
                        Stroke::NONE,
                    ));
                }
                EditTemplate::Editorial => {
                    let x0 = lx + 4.0;
                    let x1 = stage.right() - 14.0;
                    let y0 = stage.top() + 10.0;
                    let y1 = stage.bottom() - 10.0;
                    let brk = Stroke::new(1.3, acc);
                    let arm = 8.0;
                    p.line_segment([Pos2::new(x0, y0 + arm), Pos2::new(x0, y0)], brk);
                    p.line_segment([Pos2::new(x0, y0), Pos2::new(x0 + arm, y0)], brk);
                    p.line_segment([Pos2::new(x1 - arm, y1), Pos2::new(x1, y1)], brk);
                    p.line_segment([Pos2::new(x1, y1), Pos2::new(x1, y1 - arm)], brk);
                    p.line_segment(
                        [Pos2::new(x0 + arm + 5.0, y0), Pos2::new(x1 - 14.0, y0)],
                        Stroke::new(1.0, dim),
                    );
                    draw_kashi_star(p, x1 - 8.0, y0, 3.0, 0.0, acc, None);
                    // Contrasting sans lead bar + taller slanted serif accent bar.
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(x0 + 8.0, cy - 10.0),
                            Vec2::new(iw * 0.36, 5.0),
                        ),
                        1.2,
                        bright,
                    );
                    let spts = vec![
                        Pos2::new(x0 + 11.0, cy - 1.0),
                        Pos2::new(x0 + iw * 0.72 + 3.0, cy - 1.0),
                        Pos2::new(x0 + iw * 0.72, cy + 7.5),
                        Pos2::new(x0 + 8.0, cy + 7.5),
                    ];
                    p.add(egui::Shape::convex_polygon(spts, acc, Stroke::NONE));
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(x0 + 8.0, cy + 12.0),
                            Vec2::new(iw * 0.48, 2.4),
                        ),
                        1.0,
                        dim,
                    );
                }
            }

            p.text(
                Pos2::new(rect.left() + 10.0, stage.bottom() + 9.0),
                egui::Align2::LEFT_TOP,
                title,
                egui::FontId::new(12.0, egui::FontFamily::Name("bold".into())),
                text_primary(),
            );
            p.text(
                Pos2::new(rect.left() + 10.0, stage.bottom() + 26.5),
                egui::Align2::LEFT_TOP,
                desc,
                egui::FontId::proportional(10.5),
                text_muted(),
            );

            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let activated = resp.clicked()
                || (resp.has_focus()
                    && ui.input(|i| {
                        i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)
                    }));
            if activated && !selected {
                *current = tpl;
                changed = true;
            }
        }
    });
    changed
}
