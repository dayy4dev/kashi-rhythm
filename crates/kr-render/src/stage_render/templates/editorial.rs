use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::{clamp01, ease_out_cubic};
use kr_core::config::{ColorMode, Config, Position};
use kr_core::stage::edit_template::TemplatePlan;
use tiny_skia::{FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

use super::super::interlude::push_kashi_star;
use super::{TemplateRenderer, draw_tpl_sprite, get_or_build_tpl_sprite};
use crate::colors::mix_rgb;
use crate::fonts::pick_installed_family;

const EXIT_SECS: f32 = 0.42;

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    renderer: &mut TemplateRenderer,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    pixmap: &mut Pixmap,
    origin: (f32, f32),
    center: (f32, f32),
    plan: &TemplatePlan,
    pos_secs: f64,
    gone: f64,
    eff_alpha: f32,
    beat: f32,
    align: Position,
    cfg: &Config,
    cols: [[u8; 3]; 3],
    album_palette: [[u8; 3]; 3],
) -> (f32, f32) {
    let out = if gone > 0.0 {
        clamp01((gone as f32) / EXIT_SECS)
    } else {
        0.0
    };
    if out >= 1.0 || plan.pieces.is_empty() {
        return (0.0, 0.0);
    }

    let unit = plan.unit;
    let first_start = plan.pieces[0].word.start;
    let age = (pos_secs - first_start).max(0.0) as f32;
    let frame_in = ease_out_cubic(clamp01(age / 0.34));
    let base_alpha = eff_alpha * (1.0 - ease_out_cubic(out));
    let beat_sc = 1.0 + 0.025 * beat;

    // Keep Editorial straight so 1:1 native pixel snapping renders crisp magazine text.
    let _ = align;
    let cam = Transform::identity()
        .pre_translate(center.0 - origin.0, center.1 - origin.1)
        .pre_scale(unit * beat_sc, unit * beat_sc)
        .pre_translate(-plan.bounds.center_x(), -plan.bounds.center_y());

    let ed_sans = pick_installed_family(
        font_system,
        &["Bahnschrift", "Segoe UI Variable Display"],
        "Segoe UI Variable Display",
    );
    let ed_serif = pick_installed_family(
        font_system,
        &["Georgia", "Constantia", "Times New Roman"],
        "Segoe UI Variable Display",
    );

    let accent = if cfg.color == ColorMode::White {
        [235, 238, 246]
    } else if cfg.color == ColorMode::Custom {
        cols[0]
    } else {
        album_palette[0]
    };

    // Draw magazine framing hairlines and minimalist corner brackets.
    let bx0 = plan.bounds.x - 0.45;
    let by0 = plan.bounds.y - 0.42;
    let bx1 = plan.bounds.right() + 0.45;
    let by1 = plan.bounds.bottom() + 0.38;
    let arm = (0.55_f32).min(plan.bounds.w * 0.16);
    let stroke_w = (1.6 / unit.max(8.0)).clamp(0.022, 0.065);
    let rule_a = (base_alpha * frame_in * 0.72 * 255.0).round() as u8;
    let rule_paint = |a: u8, rgb: [u8; 3]| {
        let mut p = Paint {
            anti_alias: true,
            ..Default::default()
        };
        p.set_color_rgba8(rgb[0], rgb[1], rgb[2], a);
        p
    };
    let st = Stroke {
        width: stroke_w,
        line_cap: LineCap::Square,
        ..Default::default()
    };

    if cfg.editorial_rules {
        // Top-left and bottom-right geometric brackets echoing Japanese lyric print marks.
        let mut b_pb = PathBuilder::new();
        b_pb.move_to(bx0, by0 + arm);
        b_pb.line_to(bx0, by0);
        b_pb.line_to(bx0 + arm, by0);
        b_pb.move_to(bx1 - arm, by1);
        b_pb.line_to(bx1, by1);
        b_pb.line_to(bx1, by1 - arm);
        if let Some(path) = b_pb.finish() {
            pixmap.stroke_path(&path, &rule_paint(rule_a, accent), &st, cam, None);
        }

        // Subtle hairline top rule drawn progressively from the alignment edge.
        let span = (bx1 - bx0) * 0.56 * frame_in;
        let (rx0, rx1) = match align {
            Position::Left => (bx0 + arm + 0.22, bx0 + arm + 0.22 + span),
            Position::Right => (bx1 - arm - 0.22 - span, bx1 - arm - 0.22),
            Position::Center => {
                let mid = (bx0 + bx1) * 0.5;
                (mid - span * 0.5, mid + span * 0.5)
            }
        };
        if rx1 > rx0 + 0.05 {
            let mut r_pb = PathBuilder::new();
            r_pb.move_to(rx0, by0);
            r_pb.line_to(rx1, by0);
            if let Some(line_p) = r_pb.finish() {
                let subtle = rule_paint(
                    (base_alpha * frame_in * 0.42 * 255.0).round() as u8,
                    [255, 255, 255],
                );
                pixmap.stroke_path(
                    &line_p,
                    &subtle,
                    &Stroke {
                        width: stroke_w * 0.72,
                        ..st
                    },
                    cam,
                    None,
                );
            }
            // Small Kashi star mark anchored cleanly at the hairline endpoint.
            let mut s_pb = PathBuilder::new();
            let star_r = (0.14 + 0.06 * beat) * frame_in;
            push_kashi_star(&mut s_pb, rx1 + 0.14, by0, star_r, age * 0.35);
            if let Some(star) = s_pb.finish() {
                pixmap.fill_path(
                    &star,
                    &rule_paint(
                        (base_alpha * frame_in * (0.78 + 0.22 * beat) * 255.0).round() as u8,
                        accent,
                    ),
                    FillRule::Winding,
                    cam,
                    None,
                );
            }
        }
    }

    let out_rgb = [
        cfg.editorial_outline_color.r,
        cfg.editorial_outline_color.g,
        cfg.editorial_outline_color.b,
    ];
    if cfg.editorial_numbers {
        // Small editorial track index number (e.g. "01", "02") tucked above the line.
        let num_text = format!("{:02}", plan.line_num.min(99));
        let num_cap_r = renderer.cap_ratio(font_system, swash_cache, ed_sans, Weight::BOLD, false);
        let num_px = (0.42 * unit / num_cap_r).clamp(12.0, 64.0);
        let nsp = get_or_build_tpl_sprite(
            renderer,
            font_system,
            swash_cache,
            &num_text,
            ed_sans,
            num_px,
            Weight::BOLD,
            false,
            1.14,
            1.0,
            mix_rgb(accent, [255, 255, 255], 0.25),
            None,
            false,
            cfg.editorial_shadow * 0.85,
            0.0,
            out_rgb,
        );
        let n_scale = 0.42 / nsp.cap_h.max(1.0);
        draw_tpl_sprite(
            pixmap,
            &nsp,
            cam.pre_translate(bx0 + 0.10, by0 - 0.20)
                .pre_scale(n_scale, n_scale),
            base_alpha * frame_in * 0.85,
        );
    }

    for piece in &plan.pieces {
        let t = (pos_secs - piece.word.start) as f32;
        if t < 0.0 {
            continue;
        }
        let k_raw = clamp01(t / 0.36);
        let k = 1.0 - (1.0 - k_raw).powi(5);
        let rise = (1.0 - k) * 0.28;
        let is_serif = piece.italic;
        let family = if is_serif { ed_serif } else { ed_sans };
        let weight = if is_serif {
            Weight::NORMAL
        } else {
            Weight::BOLD
        };
        let tracking = if is_serif { 1.0 } else { 1.04 };
        let (fill_rgb, grad) = if is_serif && !piece.word.is_adlib {
            if !cfg.editorial_accent {
                ([255, 255, 255], None)
            } else {
                match cfg.color {
                    ColorMode::White => ([255, 255, 255], None),
                    ColorMode::Custom => (cols[0], None),
                    ColorMode::Album => (
                        mix_rgb(album_palette[0], [255, 255, 255], 0.18),
                        Some(album_palette),
                    ),
                }
            }
        } else if piece.word.is_adlib {
            (mix_rgb(accent, [255, 255, 255], 0.55), None)
        } else {
            ([246, 246, 250], None)
        };

        let cap_r = renderer.cap_ratio(font_system, swash_cache, family, weight, is_serif);
        let ref_px = (piece.size * unit / cap_r).clamp(16.0, 280.0);
        let sprite = get_or_build_tpl_sprite(
            renderer,
            font_system,
            swash_cache,
            &piece.word.text,
            family,
            ref_px,
            weight,
            is_serif,
            tracking,
            1.0,
            fill_rgb,
            grad,
            false,
            cfg.editorial_shadow,
            cfg.editorial_outline,
            out_rgb,
        );
        let norm_scale = piece.size / sprite.cap_h.max(1.0);
        let pt = cam
            .pre_translate(piece.rect.x, piece.rect.bottom() + rise)
            .pre_scale(norm_scale, norm_scale);
        let wa = base_alpha * k * if piece.word.is_adlib { 0.80 } else { 1.0 };
        draw_tpl_sprite(pixmap, &sprite, pt, wa);
    }

    (
        (plan.bounds.w * 0.5 + 0.5) * unit * beat_sc,
        (plan.bounds.h * 0.5 + 0.5) * unit * beat_sc,
    )
}
