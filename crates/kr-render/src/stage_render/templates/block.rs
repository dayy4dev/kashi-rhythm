use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::clamp01;
use kr_core::config::{BlockColorMode, ColorMode, Config};
use kr_core::stage::edit_template::{PieceEnter, TemplatePlan, WordPiece, settle_camera_smooth};
use tiny_skia::{
    FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, PixmapRef, Transform,
};

use super::super::interlude::push_kashi_star;
use super::bounds::{
    SAFE_PAD, block_cam_linear, clamp_anchor_inside_screen, clamp_scale_to_fit,
    project_rect_extents,
};
use super::{TemplateRenderer, TplSprite, draw_tpl_sprite, get_or_build_tpl_sprite};
use crate::colors::mix_rgb;
use crate::fonts::pick_installed_family;

const EXIT_SECS: f32 = 0.20;
const PUNCH_OVERSHOOT: f32 = 0.22;
const BLOCK_CAM_TAU: f64 = 0.14;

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
    screen_w: f32,
    screen_h: f32,
    sub_pad: (f32, f32),
    cfg: &Config,
    cols: [[u8; 3]; 3],
    album_palette: [[u8; 3]; 3],
) -> ((f32, f32), (f32, f32)) {
    let out = if gone > 0.0 {
        clamp01((gone as f32) / EXIT_SECS)
    } else {
        0.0
    };
    if out >= 1.0 || plan.pieces.is_empty() {
        return (center, (0.0, 0.0));
    }

    let starts: Vec<f64> = plan.pieces.iter().map(|p| p.word.start).collect();
    let (cx, cy, raw_unit) = settle_camera_smooth(&plan.views, &starts, pos_secs, BLOCK_CAM_TAU);
    let age = (pos_secs - starts[0]).max(0.0) as f32;
    let zoom = (1.0 + 0.010 * age.min(6.0) + 0.03 * out) * (1.0 + 0.032 * beat);
    let yaw_deg = plan.yaw_deg + 2.8 * (age * 0.65).sin();

    // Clamp against un-punched visible rects so Punch overshoot never jolts already-drawn words.
    let mut vis_rect: Option<kr_core::stage::RectF> = None;
    for piece in &plan.pieces {
        let t = (pos_secs - piece.word.start) as f32;
        if t < 0.0 {
            continue;
        }
        vis_rect = Some(match vis_rect {
            Some(acc) => acc.union(piece.rect),
            None => piece.rect,
        });
    }
    let check_rect = vis_rect.unwrap_or(plan.bounds);
    let base_lin = block_cam_linear(plan, cfg, screen_w, yaw_deg, raw_unit, zoom);
    let raw_ext = project_rect_extents(check_rect, base_lin, cx, cy);
    let pad_x = (0.36 * raw_unit).max(10.0);
    let pad_y = (0.18 * raw_unit).max(6.0);
    let star_pad = (0.55 * raw_unit).max(12.0);
    let padded_ext = (
        raw_ext.0 + pad_x,
        raw_ext.1 + pad_y + sub_pad.0,
        raw_ext.2 + star_pad,
        raw_ext.3 + pad_y + sub_pad.1,
    );
    let fit_mul = clamp_scale_to_fit(padded_ext, screen_w, screen_h, SAFE_PAD);
    let unit = raw_unit * fit_mul;
    let lin = block_cam_linear(plan, cfg, screen_w, yaw_deg, unit, zoom);
    let ext = (
        raw_ext.0 * fit_mul + pad_x * fit_mul,
        raw_ext.1 * fit_mul + pad_y * fit_mul + sub_pad.0,
        raw_ext.2 * fit_mul + star_pad * fit_mul,
        raw_ext.3 * fit_mul + pad_y * fit_mul + sub_pad.1,
    );
    let clamped_center = clamp_anchor_inside_screen(center, ext, screen_w, screen_h, SAFE_PAD);
    let cam = Transform::identity()
        .pre_translate(clamped_center.0 - origin.0, clamped_center.1 - origin.1)
        .pre_concat(lin)
        .pre_translate(-cx, -cy);

    let block_light = pick_installed_family(
        font_system,
        &["Bahnschrift", "DIN Alternate", "Barlow"],
        "Segoe UI Variable Display",
    );
    let block_heavy = pick_installed_family(
        font_system,
        &["Impact", "Anton", "Oswald", "Arial Black"],
        "Segoe UI Variable Display",
    );

    let base_alpha = eff_alpha * (1.0 - out).powi(2);
    let mut star_spot: Option<(f32, f32, f32, f32)> = None;
    let last_heavy_idx = plan.pieces.iter().rposition(|p| p.heavy);

    for (i, piece) in plan.pieces.iter().enumerate() {
        let t = (pos_secs - piece.word.start) as f32;
        if t < 0.0 {
            continue;
        }

        let is_heavy = piece.heavy;
        let family = if is_heavy { block_heavy } else { block_light };
        let weight = if is_heavy {
            if block_heavy.eq_ignore_ascii_case("Impact") {
                Weight::NORMAL
            } else {
                Weight::BLACK
            }
        } else {
            Weight::BOLD
        };
        let tracking = if is_heavy { 1.0 } else { 1.18 };
        let stretch_x = if is_heavy { 1.14 } else { 1.0 };
        let is_accent = piece.upright || last_heavy_idx == Some(i);
        let (fill_rgb, grad) = match cfg.block_color {
            BlockColorMode::White => ([255, 255, 255], None),
            BlockColorMode::Accent if is_accent => match cfg.color {
                ColorMode::White => ([255, 255, 255], None),
                ColorMode::Custom => (cols[0], None),
                ColorMode::Album => (album_palette[0], Some(album_palette)),
            },
            BlockColorMode::Album if is_heavy => match cfg.color {
                ColorMode::White => ([255, 255, 255], None),
                ColorMode::Custom => (cols[0], None),
                ColorMode::Album => (album_palette[0], Some(album_palette)),
            },
            _ => ([255, 255, 255], None),
        };

        // Rasterize at the piece's peak entrance unit so words stay sharp before the camera settles.
        let start_unit = settle_camera_smooth(&plan.views, &starts, starts[i], BLOCK_CAM_TAU)
            .2
            .max(plan.unit);
        let enter_headroom = if piece.enter == PieceEnter::Punch {
            1.0 + PUNCH_OVERSHOOT
        } else {
            1.12
        };
        let cap_r = renderer.cap_ratio(font_system, swash_cache, family, weight, false);
        let ref_px = (piece.size * start_unit * enter_headroom / cap_r).clamp(18.0, 320.0);
        let sprite = get_or_build_tpl_sprite(
            renderer,
            font_system,
            swash_cache,
            &piece.word.text.to_uppercase(),
            family,
            ref_px,
            weight,
            false,
            tracking,
            stretch_x,
            fill_rgb,
            grad,
            piece.upright,
            0.32,
        );

        draw_piece(pixmap, &sprite, cam, piece, t, base_alpha, out);

        if is_heavy && ((t < 0.28 && piece.enter == PieceEnter::Punch) || beat > 0.18) {
            // Delay the star flash slightly so it never pops into empty space before the word fades in.
            let star_in = clamp01((t - 0.025) / 0.06);
            let star_out = (1.0 - clamp01((t - 0.05) / 0.23)).powf(1.4);
            let intensity = if t < 0.28 && piece.enter == PieceEnter::Punch {
                (star_in * star_out * 0.88).max(beat)
            } else {
                beat
            };
            if intensity > 0.03 {
                star_spot = Some((piece.rect.right(), piece.rect.y, piece.size, intensity));
            }
        }
    }

    // Kashi Rhythm signature: subtle 8-point Kashi star flash on punch landings and beats.
    if let Some((sx, sy, psz, k)) = star_spot {
        let star_base = if cfg.block_color == BlockColorMode::White || cfg.color == ColorMode::White
        {
            [255, 255, 255]
        } else if cfg.color == ColorMode::Custom {
            cols[0]
        } else {
            album_palette[0]
        };
        let star_col = mix_rgb(star_base, [255, 255, 255], 0.25);
        let star_r = (0.28 + 0.14 * k) * psz.clamp(0.9, 2.0);
        let star_x = sx + star_r * 0.72;
        let star_y = sy - star_r * 0.08;
        let mut pb = PathBuilder::new();
        push_kashi_star(&mut pb, star_x, star_y, star_r, age * 0.8);
        if let Some(path) = pb.finish() {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(
                star_col[0],
                star_col[1],
                star_col[2],
                (base_alpha * k * 0.94 * 255.0).round() as u8,
            );
            pixmap.fill_path(&path, &paint, FillRule::Winding, cam, None);
        }
        let mut inner_pb = PathBuilder::new();
        push_kashi_star(&mut inner_pb, star_x, star_y, star_r * 0.42, age * 0.8);
        if let Some(inner) = inner_pb.finish() {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(255, 255, 255, (base_alpha * k * 0.88 * 255.0).round() as u8);
            pixmap.fill_path(&inner, &paint, FillRule::Winding, cam, None);
        }
    }

    // Keep romaji/translation sublines anchored to settled tilted/zoomed bounds so they never drift or overlap.
    let settled = super::bounds::worst_case_extents(
        kr_core::config::EditTemplate::Block,
        plan,
        cfg,
        screen_w,
    );
    (
        center,
        (
            settled.0.max(settled.2) - (0.30 * plan.unit).max(6.0),
            settled.1.max(settled.3),
        ),
    )
}

fn draw_piece(
    pixmap: &mut Pixmap,
    sprite: &TplSprite,
    cam: Transform,
    piece: &WordPiece,
    t: f32,
    base_alpha: f32,
    out: f32,
) {
    let k = clamp01(t / 0.28);
    let e = 1.0 - (1.0 - k).powi(4);
    let rest = 1.0 - e;

    let mut pt = cam;
    if piece.upright {
        pt = pt
            .pre_translate(piece.rect.right(), piece.rect.bottom())
            .pre_rotate(-90.0);
    } else {
        pt = pt.pre_translate(piece.rect.x, piece.rect.bottom());
    }
    let norm_scale = piece.size / sprite.cap_h.max(1.0);
    pt = pt.pre_scale(norm_scale, norm_scale);
    let w_px = sprite.text_w;

    let mut alpha = 1.0_f32;
    let mut trail: Option<(f32, f32)> = None;
    let mut type_frac = 1.0_f32;

    match piece.enter {
        PieceEnter::Slide => {
            pt = pt.pre_translate(0.95 * sprite.cap_h * rest, 0.0);
            trail = Some((0.36 * sprite.cap_h * rest, 0.0));
            alpha = clamp01(k * 2.8);
        }
        PieceEnter::Rise => {
            pt = pt.pre_translate(0.0, 0.65 * sprite.cap_h * rest);
            trail = Some((0.0, 0.26 * sprite.cap_h * rest));
            alpha = clamp01(k * 2.4);
        }
        PieceEnter::Punch => {
            let grow = 1.0 + PUNCH_OVERSHOOT * rest;
            pt = pt
                .pre_translate(w_px * 0.5, -sprite.cap_h * 0.5)
                .pre_scale(grow, grow)
                .pre_translate(-w_px * 0.5, sprite.cap_h * 0.5);
            alpha = clamp01(k * 3.2);
        }
        PieceEnter::Type => {
            let u = clamp01(t / 0.28);
            type_frac = 1.0 - (1.0 - u).powi(4);
        }
        _ => {
            alpha = clamp01(t / 0.14);
        }
    }

    if out > 0.0 {
        let lift = out * out;
        pt = pt.pre_translate(0.0, -0.22 * sprite.cap_h * lift);
    }

    let op = (base_alpha * alpha).clamp(0.0, 1.0);
    if let Some((tx, ty)) = trail
        && rest > 0.12
    {
        for (step, mul) in [(0.5_f32, 0.09_f32), (1.0, 0.04)] {
            draw_tpl_sprite(
                pixmap,
                sprite,
                pt.pre_translate(tx * step, ty * step),
                op * mul,
            );
        }
    }

    if type_frac < 0.995 {
        draw_cropped_width(pixmap, sprite, pt, op, type_frac);
    } else {
        draw_tpl_sprite(pixmap, sprite, pt, op);
    }
}

fn draw_cropped_width(
    pixmap: &mut Pixmap,
    sprite: &TplSprite,
    transform: Transform,
    alpha: f32,
    frac: f32,
) {
    let sw = sprite.pixmap.width() as usize;
    let sh = sprite.pixmap.height() as usize;
    let feather = (sprite.cap_h * 0.18).clamp(8.0, 24.0);
    let edge_x = sprite.pad + sprite.text_w * frac.clamp(0.0, 1.0);
    let vis_w = ((edge_x + feather).ceil() as usize).min(sw);
    if vis_w == 0 || sh == 0 {
        return;
    }
    let src = sprite.pixmap.data();
    let mut sub = vec![0u8; vis_w * sh * 4];
    for y in 0..sh {
        let s0 = y * sw * 4;
        let d0 = y * vis_w * 4;
        sub[d0..d0 + vis_w * 4].copy_from_slice(&src[s0..s0 + vis_w * 4]);
    }
    // Feather the leading reveal edge in premultiplied RGBA so Type glides smoothly.
    let fade_start = (edge_x - feather * 0.35).floor().max(0.0) as usize;
    for x in fade_start.min(vis_w)..vis_w {
        let t = ((edge_x + feather - x as f32) / (feather * 1.35)).clamp(0.0, 1.0);
        let mul = t * t * (3.0 - 2.0 * t);
        for y in 0..sh {
            let idx = (y * vis_w + x) * 4;
            sub[idx] = (sub[idx] as f32 * mul).round() as u8;
            sub[idx + 1] = (sub[idx + 1] as f32 * mul).round() as u8;
            sub[idx + 2] = (sub[idx + 2] as f32 * mul).round() as u8;
            sub[idx + 3] = (sub[idx + 3] as f32 * mul).round() as u8;
        }
    }
    if let Some(src_ref) = PixmapRef::from_bytes(&sub, vis_w as u32, sh as u32) {
        let paint = PixmapPaint {
            opacity: alpha.clamp(0.0, 1.0),
            quality: FilterQuality::Bicubic,
            ..Default::default()
        };
        pixmap.draw_pixmap(
            0,
            0,
            src_ref,
            &paint,
            transform.pre_translate(-sprite.pad, -sprite.ascent - sprite.pad),
            None,
        );
    }
}
