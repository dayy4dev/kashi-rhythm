use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::{clamp01, ease_out_cubic};
use kr_core::config::{ColorMode, Config, Position, RgbColor};
use kr_core::lyrics::model::Line;
use kr_core::stage::edit_template::TemplatePlan;
use tiny_skia::{
    FillRule, FilterQuality, LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform,
};

use super::super::interlude::push_kashi_star;
use super::block_sub::{self, BlockSubSpec};
use super::bounds::SAFE_PAD;
use super::{TemplateRenderer, draw_tpl_sprite, get_or_build_tpl_sprite};
use crate::colors::mix_rgb;

const EXIT_SECS: f32 = 0.42;

#[derive(Debug, Clone, Default)]
pub(super) struct EditorialSubBundle {
    pub(super) romaji: Option<BlockSubSpec>,
    pub(super) translation: Option<BlockSubSpec>,
    pub(super) num_w_px: f32,
    pub(super) dot_r: f32,
    pub(super) dot_gap: f32,
    pub(super) top_gap_px: f32,
    pub(super) bot_gap_px: f32,
}

impl EditorialSubBundle {
    pub(super) fn is_empty(&self) -> bool {
        self.romaji.is_none() && self.translation.is_none()
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn measure_editorial_subs(
    renderer: &mut TemplateRenderer,
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    plan: &TemplatePlan,
    line: Option<&Line>,
    cfg: &Config,
    s: f32,
    screen_w: f32,
    cols: [[u8; 3]; 3],
    album_palette: [[u8; 3]; 3],
) -> EditorialSubBundle {
    let Some(line) = line else {
        return EditorialSubBundle::default();
    };
    let ed_sans = renderer.resolved_fonts(fs).ed_sans;
    let accent = if cfg.color == ColorMode::White {
        [235, 238, 246]
    } else if cfg.color == ColorMode::Custom {
        cols[0]
    } else {
        album_palette[0]
    };

    let num_w_px = if cfg.editorial_numbers {
        let num_text = format!("{:02}", plan.line_num.min(99));
        renderer.measure_em(fs, sw, &num_text, ed_sans, Weight::BOLD, false, 1.14, 1.0)
            * 0.42
            * plan.unit
    } else {
        0.0
    };
    let dot_r = (2.2 * s.max(0.75)).clamp(1.8, 3.2);
    let dot_gap = (7.5 * s.max(0.75)).max(6.0);
    let prefix_w = if cfg.editorial_numbers {
        num_w_px + dot_gap * 2.0 + dot_r * 2.0
    } else {
        0.0
    };
    let frame_w = ((plan.bounds.w + 0.90) * plan.unit).max(1.0);
    let screen_cap = (screen_w - SAFE_PAD * 2.0 - 40.0).max(200.0);
    let max_tr_w = frame_w.max(300.0 * s.max(0.75)).min(screen_cap);
    let max_r_w = (frame_w - prefix_w)
        .max(260.0 * s.max(0.75))
        .min((screen_cap - prefix_w).max(160.0));

    let romaji =
        if cfg.romaji.enabled && cfg.romaji.opacity > 0.01 && !line.romaji.trim().is_empty() {
            let rgb = if cfg.romaji.color == RgbColor::WHITE {
                mix_rgb(accent, [255, 255, 255], 0.72)
            } else {
                [cfg.romaji.color.r, cfg.romaji.color.g, cfg.romaji.color.b]
            };
            let shadow_alpha = if cfg.romaji.shadow {
                cfg.editorial_shadow.max(0.50)
            } else {
                0.0
            };
            let outline_w = if cfg.romaji.outline {
                cfg.romaji.outline_width
            } else {
                0.0
            };
            let outline_rgb = [
                cfg.romaji.outline_color.r,
                cfg.romaji.outline_color.g,
                cfg.romaji.outline_color.b,
            ];
            let opacity = (0.64 + 0.36 * cfg.romaji.opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let r_px = (13.0 * s.max(0.75)).clamp(11.0, 20.0);
            block_sub::build_spec(
                renderer,
                fs,
                sw,
                line.romaji.trim(),
                &cfg.font,
                r_px,
                cfg.romaji.bold,
                cfg.romaji.italic,
                max_r_w,
                rgb,
                shadow_alpha,
                outline_w,
                outline_rgb,
                opacity,
            )
        } else {
            None
        };

    let translation = if cfg.translation.enabled
        && cfg.translation.opacity > 0.01
        && !line.translation.trim().is_empty()
    {
        let rgb = if cfg.translation.color == RgbColor::WHITE {
            [232, 234, 240]
        } else {
            [
                cfg.translation.color.r,
                cfg.translation.color.g,
                cfg.translation.color.b,
            ]
        };
        let shadow_alpha = if cfg.translation.shadow {
            cfg.editorial_shadow.max(0.52)
        } else {
            0.0
        };
        let outline_w = if cfg.translation.outline {
            cfg.translation.outline_width
        } else {
            0.0
        };
        let outline_rgb = [
            cfg.translation.outline_color.r,
            cfg.translation.outline_color.g,
            cfg.translation.outline_color.b,
        ];
        let opacity = (0.62 + 0.38 * cfg.translation.opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let tr_px = (15.0 * s.max(0.75)).clamp(12.5, 25.0);
        block_sub::build_spec(
            renderer,
            fs,
            sw,
            line.translation.trim(),
            &cfg.font,
            tr_px,
            cfg.translation.bold,
            cfg.translation.italic,
            max_tr_w,
            rgb,
            shadow_alpha,
            outline_w,
            outline_rgb,
            opacity,
        )
    } else {
        None
    };

    EditorialSubBundle {
        romaji,
        translation,
        num_w_px,
        dot_r,
        dot_gap,
        top_gap_px: (8.0 * s.max(0.75)).max(6.0),
        bot_gap_px: (10.0 * s.max(0.75)).max(7.0),
    }
}

pub(super) fn expand_editorial_extents(
    base_ext: (f32, f32, f32, f32),
    bundle: &EditorialSubBundle,
    plan: &TemplatePlan,
    cfg: &Config,
) -> (f32, f32, f32, f32) {
    if bundle.is_empty() {
        return base_ext;
    }
    let beat_mul = if cfg.beat && cfg.beat_text {
        1.025
    } else {
        1.0
    };
    let u = plan.unit * beat_mul;
    let left_from_cx = (plan.bounds.w * 0.5 + 0.35) * u;
    let mut ext = base_ext;
    if let Some(ref r) = bundle.romaji {
        let r_pad = 10.0 + r.outline_w.ceil();
        let prefix = if cfg.editorial_numbers {
            bundle.num_w_px * beat_mul + bundle.dot_gap * 2.0 + bundle.dot_r * 2.0
        } else {
            0.0
        };
        ext.2 = ext.2.max((prefix + r.width_px + r_pad) - left_from_cx);
        let top = if cfg.editorial_numbers {
            (plan.bounds.h * 0.5 + 0.41) * u + (r.height_px - r.line_h * 0.5) + r_pad
        } else {
            (plan.bounds.h * 0.5 + 0.42) * u + bundle.top_gap_px + r.height_px + r_pad
        };
        ext.1 = ext.1.max(top);
    }
    if let Some(ref tr) = bundle.translation {
        let t_pad = 10.0 + tr.outline_w.ceil();
        ext.2 = ext.2.max((tr.width_px + t_pad) - left_from_cx);
        let bot = (plan.bounds.h * 0.5 + 0.38) * u + bundle.bot_gap_px + tr.height_px + t_pad;
        ext.3 = ext.3.max(bot);
    }
    ext
}

#[allow(clippy::too_many_arguments)]
fn draw_editorial_subs(
    renderer: &mut TemplateRenderer,
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    pixmap: &mut Pixmap,
    bundle: &EditorialSubBundle,
    cam: Transform,
    bx0: f32,
    by0: f32,
    by1: f32,
    beat_sc: f32,
    base_alpha: f32,
    frame_in: f32,
    accent: [u8; 3],
    cfg: &Config,
) {
    if bundle.is_empty() || base_alpha <= 0.004 {
        return;
    }
    let paint_sub = |renderer: &mut TemplateRenderer,
                     fs: &mut FontSystem,
                     sw: &mut SwashCache,
                     pixmap: &mut Pixmap,
                     spec: &BlockSubSpec,
                     x: f32,
                     y: f32| {
        let op = (base_alpha * frame_in * spec.opacity).clamp(0.0, 1.0);
        if op <= 0.004 {
            return;
        }
        let sprite = block_sub::get_or_build_sub(renderer, fs, sw, spec, &cfg.font, 1);
        let pad_px = block_sub::sub_edge_pad(spec.outline_w, 1);
        let tr = Transform::from_translate((x - pad_px).round(), (y - pad_px).round());
        pixmap.draw_pixmap(
            0,
            0,
            (*sprite.pixmap).as_ref(),
            &PixmapPaint {
                opacity: op,
                quality: FilterQuality::Nearest,
                ..Default::default()
            },
            tr,
            None,
        );
    };

    if let Some(ref r) = bundle.romaji {
        let mut p_top = tiny_skia::Point::from_xy(bx0 + 0.10, by0);
        cam.map_point(&mut p_top);
        let (rx, ry) = if cfg.editorial_numbers {
            let mut p_mid = tiny_skia::Point::from_xy(bx0 + 0.10, by0 - 0.41);
            cam.map_point(&mut p_mid);
            let num_right = p_mid.x + bundle.num_w_px * beat_sc;
            let dot_cx = num_right + bundle.dot_gap + bundle.dot_r;
            let dot_op = (base_alpha * frame_in * r.opacity * 0.90).clamp(0.0, 1.0);
            if dot_op > 0.004
                && let Some(dot) = PathBuilder::from_circle(dot_cx, p_mid.y, bundle.dot_r)
            {
                let mut dp = Paint {
                    anti_alias: true,
                    ..Default::default()
                };
                dp.set_color_rgba8(
                    accent[0],
                    accent[1],
                    accent[2],
                    (dot_op * 255.0).round() as u8,
                );
                pixmap.fill_path(&dot, &dp, FillRule::Winding, Transform::identity(), None);
            }
            (
                dot_cx + bundle.dot_r + bundle.dot_gap,
                p_mid.y - r.height_px + r.line_h * 0.5,
            )
        } else {
            (p_top.x, p_top.y - bundle.top_gap_px - r.height_px)
        };
        paint_sub(renderer, fs, sw, pixmap, r, rx, ry);
    }

    if let Some(ref tr) = bundle.translation {
        let mut p_bot = tiny_skia::Point::from_xy(bx0 + 0.10, by1);
        cam.map_point(&mut p_bot);
        paint_sub(
            renderer,
            fs,
            sw,
            pixmap,
            tr,
            p_bot.x,
            p_bot.y + bundle.bot_gap_px,
        );
    }
}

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
    subs: Option<&EditorialSubBundle>,
    cfg: &Config,
    cols: [[u8; 3]; 3],
    album_palette: [[u8; 3]; 3],
) {
    let out = if gone > 0.0 {
        clamp01((gone as f32) / EXIT_SECS)
    } else {
        0.0
    };
    if out >= 1.0 || plan.pieces.is_empty() {
        return;
    }

    let unit = plan.unit;
    let first_start = plan.pieces[0].word.start;
    let age = (pos_secs - first_start).max(0.0) as f32;
    let frame_in = ease_out_cubic(clamp01(age / 0.34));
    let base_alpha = eff_alpha * (1.0 - ease_out_cubic(out));

    // Keep Editorial straight at 1:1 scale so native pixel snapping stays crisp on beats.
    let _ = (align, beat);
    let cam = Transform::identity()
        .pre_translate(center.0 - origin.0, center.1 - origin.1)
        .pre_scale(unit, unit)
        .pre_translate(-plan.bounds.center_x(), -plan.bounds.center_y());

    let fonts = renderer.resolved_fonts(font_system);
    let ed_sans = fonts.ed_sans;
    let ed_serif = fonts.ed_serif;

    let accent = if cfg.color == ColorMode::White {
        [235, 238, 246]
    } else if cfg.color == ColorMode::Custom {
        cols[0]
    } else {
        album_palette[0]
    };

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

    if let Some(bundle) = subs {
        draw_editorial_subs(
            renderer,
            font_system,
            swash_cache,
            pixmap,
            bundle,
            cam,
            bx0,
            by0,
            by1,
            1.0,
            base_alpha,
            frame_in,
            accent,
            cfg,
        );
    }
}
