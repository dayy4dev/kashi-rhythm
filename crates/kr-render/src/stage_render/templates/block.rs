use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::clamp01;
use kr_core::config::{BlockColorMode, ColorMode, Config};
use kr_core::stage::SimpleRng;
use kr_core::stage::edit_template::{PieceEnter, TemplatePlan, WordPiece, settle_camera};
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

const EXIT_SECS: f32 = 0.28;
const PUNCH_OVERSHOOT: f32 = 0.24;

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
    let (cx, cy, raw_unit) = settle_camera(&plan.views, &starts, pos_secs, 0.12, 0.34);
    let age = (pos_secs - starts[0]).max(0.0) as f32;
    let zoom = (1.0 + 0.012 * age.min(6.0) + 0.05 * out) * (1.0 + 0.038 * beat);
    let yaw_deg = plan.yaw_deg + 3.2 * (age * 0.7).sin();

    // Clamp the actual transformed visible union so tilted/entering/punching words never clip at edges.
    let mut vis_rect: Option<kr_core::stage::RectF> = None;
    for piece in &plan.pieces {
        let t = (pos_secs - piece.word.start) as f32;
        if t < 0.0 {
            continue;
        }
        let mut r = piece.rect;
        if piece.enter == PieceEnter::Punch {
            let k = clamp01(t / 0.24);
            let rest = (1.0 - k).powi(5);
            let grow = 1.0 + PUNCH_OVERSHOOT * rest;
            let dw = r.w * (grow - 1.0) * 0.5;
            let dh = r.h * (grow - 1.0) * 0.5;
            r = r.adjusted(-dw, -dh, dw, dh);
        }
        vis_rect = Some(match vis_rect {
            Some(acc) => acc.union(r),
            None => r,
        });
    }
    let check_rect = vis_rect.unwrap_or(plan.bounds);
    let base_lin = block_cam_linear(plan, cfg, screen_w, yaw_deg, raw_unit, zoom);
    let raw_ext = project_rect_extents(check_rect, base_lin, cx, cy);
    let pad_x = (0.28 * raw_unit).max(8.0);
    let pad_y = (0.16 * raw_unit).max(6.0);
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

    let base_alpha = eff_alpha * (1.0 - out).powf(0.85);
    let mut star_spot: Option<(f32, f32, f32, f32)> = None;
    let last_heavy_idx = plan.pieces.iter().rposition(|p| p.heavy);

    for (i, piece) in plan.pieces.iter().enumerate() {
        let t = (pos_secs - piece.word.start) as f32;
        if t < 0.0 {
            continue;
        }
        let mut cut = 0.0_f32;
        for &(target, hit_at) in &plan.slices {
            if target == i {
                let dt = (pos_secs - hit_at) as f32;
                if (0.0..0.13).contains(&dt) {
                    cut = cut.max(0.16 * (1.0 - dt / 0.13));
                }
            }
        }
        if out > 0.0 {
            cut = 0.12 + 0.35 * out;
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
        let start_unit = settle_camera(&plan.views, &starts, starts[i], 0.12, 0.34)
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

        draw_piece(
            pixmap, &sprite, cam, piece, t, base_alpha, cut, pos_secs, out,
        );

        if is_heavy && ((t < 0.24 && piece.enter == PieceEnter::Punch) || beat > 0.18) {
            let intensity = if t < 0.24 {
                ((1.0 - t / 0.24) * 0.9).max(beat)
            } else {
                beat
            };
            star_spot = Some((piece.rect.right(), piece.rect.y, piece.size, intensity));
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

    (
        clamped_center,
        (
            plan.bounds.w * unit * zoom * 0.5,
            plan.bounds.h * unit * zoom * 0.5,
        ),
    )
}

#[allow(clippy::too_many_arguments)]
fn draw_piece(
    pixmap: &mut Pixmap,
    sprite: &TplSprite,
    cam: Transform,
    piece: &WordPiece,
    t: f32,
    base_alpha: f32,
    cut: f32,
    pos_secs: f64,
    out: f32,
) {
    let k = clamp01(t / 0.24);
    let e = 1.0 - (1.0 - k).powi(5);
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
            pt = pt.pre_translate(1.1 * sprite.cap_h * rest, 0.0);
            trail = Some((0.42 * sprite.cap_h * rest, 0.0));
            alpha = clamp01(k * 3.0);
        }
        PieceEnter::Rise => {
            pt = pt.pre_translate(0.0, 0.75 * sprite.cap_h * rest);
            trail = Some((0.0, 0.30 * sprite.cap_h * rest));
            alpha = clamp01(k * 2.2);
        }
        PieceEnter::Punch => {
            let grow = 1.0 + PUNCH_OVERSHOOT * rest;
            pt = pt
                .pre_translate(w_px * 0.5, -sprite.cap_h * 0.5)
                .pre_scale(grow, grow)
                .pre_translate(-w_px * 0.5, sprite.cap_h * 0.5);
            alpha = clamp01(k * 3.5);
        }
        PieceEnter::Type => {
            let u = clamp01(t / 0.22);
            type_frac = 1.0 - (1.0 - u).powi(3);
        }
        _ => {
            alpha = clamp01(t / 0.12);
        }
    }

    if out > 0.0 {
        let dir = if piece.seed & 1 == 0 { -1.0 } else { 1.0 };
        pt = pt.pre_translate(0.25 * sprite.cap_h * out * dir, 0.0);
    }

    let op = (base_alpha * alpha).clamp(0.0, 1.0);
    if let Some((tx, ty)) = trail
        && rest > 0.12
    {
        for (step, mul) in [(0.5_f32, 0.10_f32), (1.0, 0.05)] {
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
    } else if cut > 0.004 {
        draw_sliced(
            pixmap,
            sprite,
            pt,
            op,
            piece.seed ^ ((pos_secs * 24.0) as u64),
            cut,
        );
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
    let cut_x = (sprite.pad + sprite.text_w * frac.clamp(0.0, 1.0)).ceil() as usize;
    let vis_w = cut_x.min(sw);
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

fn draw_sliced(
    pixmap: &mut Pixmap,
    sprite: &TplSprite,
    transform: Transform,
    alpha: f32,
    seed: u64,
    amount: f32,
) {
    let sw = sprite.pixmap.width();
    let sh = sprite.pixmap.height();
    if sw == 0 || sh < 5 {
        draw_tpl_sprite(pixmap, sprite, transform, alpha);
        return;
    }
    let mut rng = SimpleRng::new(seed);
    let mut edges = [
        0.0_f32,
        rng.range(0.08, 0.92),
        rng.range(0.08, 0.92),
        rng.range(0.08, 0.92),
        rng.range(0.08, 0.92),
        1.0,
    ];
    edges.sort_by(|a, b| a.total_cmp(b));
    let data = sprite.pixmap.data();
    let row_bytes = sw as usize * 4;
    let paint = PixmapPaint {
        opacity: alpha.clamp(0.0, 1.0),
        quality: FilterQuality::Bicubic,
        ..Default::default()
    };
    let shift_px = amount * sprite.cap_h;
    for pair in edges.windows(2) {
        let y0 = (pair[0] * sh as f32).floor() as u32;
        let y1 = (pair[1] * sh as f32).ceil().min(sh as f32) as u32;
        if y1 <= y0 {
            continue;
        }
        let bh = y1 - y0;
        let slice = &data[(y0 as usize * row_bytes)..(y1 as usize * row_bytes)];
        if let Some(src_ref) = PixmapRef::from_bytes(slice, sw, bh) {
            let dx = rng.range(-shift_px, shift_px);
            pixmap.draw_pixmap(
                0,
                0,
                src_ref,
                &paint,
                transform.pre_translate(-sprite.pad + dx, -sprite.ascent - sprite.pad + y0 as f32),
                None,
            );
        }
    }
}
