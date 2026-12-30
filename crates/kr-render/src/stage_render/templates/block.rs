use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::clamp01;
use kr_core::config::{BlockCameraFeel, BlockColorMode, ColorMode, Config};
use kr_core::stage::SimpleRng;
use kr_core::stage::edit_template::{
    PieceEnter, TemplatePlan, WordPiece, settle_camera_calm_pieces, settle_camera_pieces,
};
use tiny_skia::{
    FillRule, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, PixmapPaint, PixmapRef,
    SpreadMode, Transform,
};

use super::super::interlude::push_kashi_star;
use super::block_sub::{self, BlockSubBundle};
use super::bounds::{
    SAFE_PAD, block_cam_linear, clamp_anchor_inside_screen, clamp_scale_to_fit,
    project_rect_extents,
};
use super::{
    TemplateRenderer, TplSprite, draw_tpl_sprite, draw_tpl_sprite_q, get_or_build_tpl_sprite,
};
use crate::colors::mix_rgb;

pub(super) const CAM_LEAD: f64 = 0.10;
pub(super) const CAM_LEN: f64 = 0.26;
pub(super) const CALM_CAM_TAU: f64 = 0.14;
const PUNCH_OVERSHOOT: f32 = 0.28;

pub(super) fn sample_block_camera(
    plan: &TemplatePlan,
    pos_secs: f64,
    feel: BlockCameraFeel,
) -> (f32, f32, f32) {
    match feel {
        BlockCameraFeel::Snappy => {
            settle_camera_pieces(&plan.views, &plan.pieces, pos_secs, CAM_LEAD, CAM_LEN)
        }
        BlockCameraFeel::Calm => {
            settle_camera_calm_pieces(&plan.views, &plan.pieces, pos_secs, CALM_CAM_TAU)
        }
    }
}

pub(super) struct BlockFrameCam {
    pub(super) clamped_center: (f32, f32),
    pub(super) cx: f32,
    pub(super) cy: f32,
    pub(super) unit: f32,
    pub(super) lin: Transform,
    pub(super) lin_unit: Transform,
    pub(super) out: f32,
    pub(super) age: f32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compute_frame_cam(
    center: (f32, f32),
    plan: &TemplatePlan,
    pos_secs: f64,
    gone: f64,
    beat: f32,
    screen_w: f32,
    screen_h: f32,
    subs: Option<&BlockSubBundle>,
    cfg: &Config,
) -> Option<BlockFrameCam> {
    let exit_secs = cfg.effective_exit_secs() as f32;
    let out = if gone > 0.0 {
        clamp01((gone as f32) / exit_secs)
    } else {
        0.0
    };
    if out >= 1.0 || plan.pieces.is_empty() {
        return None;
    }

    let (cx, cy, raw_unit) = sample_block_camera(plan, pos_secs, cfg.block_camera);
    let age = (pos_secs - plan.pieces[0].word.start).max(0.0) as f32;
    let zoom = (1.0 + 0.012 * age.min(6.0) + 0.05 * out) * (1.0 + 0.038 * beat);
    let yaw_deg = plan.yaw_deg + 3.2 * (age * 0.7).sin();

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
    let lin_unit = block_cam_linear(plan, cfg, screen_w, yaw_deg, 1.0, zoom);
    let raw_ext = project_rect_extents(check_rect, base_lin, cx, cy);
    let pad_x = (0.36 * raw_unit).max(10.0);
    let pad_y = (0.18 * raw_unit).max(6.0);
    let star_pad = (0.55 * raw_unit).max(12.0);
    let mut padded_ext = (
        raw_ext.0 + pad_x,
        raw_ext.1 + pad_y,
        raw_ext.2 + star_pad,
        raw_ext.3 + pad_y,
    );
    let (active_top, active_bot) = block_sub::active_vertical_local(plan, pos_secs);
    if let Some(bundle) = subs {
        padded_ext = block_sub::project_sub_extents(
            padded_ext, bundle, plan, base_lin, lin_unit, cx, cy, active_top, active_bot,
        );
    }
    let fit_mul = clamp_scale_to_fit(padded_ext, screen_w, screen_h, SAFE_PAD);
    let unit = raw_unit * fit_mul;
    let lin = block_cam_linear(plan, cfg, screen_w, yaw_deg, unit, zoom);
    let mut ext = (
        raw_ext.0 * fit_mul + pad_x * fit_mul,
        raw_ext.1 * fit_mul + pad_y * fit_mul,
        raw_ext.2 * fit_mul + star_pad * fit_mul,
        raw_ext.3 * fit_mul + pad_y * fit_mul,
    );
    if let Some(bundle) = subs {
        ext = block_sub::project_sub_extents(
            ext, bundle, plan, lin, lin_unit, cx, cy, active_top, active_bot,
        );
    }
    let clamped_center = clamp_anchor_inside_screen(center, ext, screen_w, screen_h, SAFE_PAD);
    Some(BlockFrameCam {
        clamped_center,
        cx,
        cy,
        unit,
        lin,
        lin_unit,
        out,
        age,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    renderer: &mut TemplateRenderer,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    pixmap: &mut Pixmap,
    origin: (f32, f32),
    fc: &BlockFrameCam,
    plan: &TemplatePlan,
    pos_secs: f64,
    eff_alpha: f32,
    beat: f32,
    subs: Option<&BlockSubBundle>,
    cfg: &Config,
    cols: [[u8; 3]; 3],
    album_palette: [[u8; 3]; 3],
) -> ((f32, f32), (f32, f32)) {
    let BlockFrameCam {
        clamped_center,
        cx,
        cy,
        lin,
        lin_unit,
        out,
        age,
        ..
    } = *fc;
    let cam = Transform::identity()
        .pre_translate(clamped_center.0 - origin.0, clamped_center.1 - origin.1)
        .pre_concat(lin)
        .pre_translate(-cx, -cy);

    let fonts = renderer.resolved_fonts(font_system);
    let block_light = fonts.block_light;
    let block_heavy = fonts.block_heavy;

    let base_alpha = eff_alpha * (1.0 - out).powf(0.7);
    let mut star_spot: Option<(f32, f32, f32, f32)> = None;
    let last_heavy_idx = plan.pieces.iter().rposition(|p| p.heavy);

    for (i, piece) in plan.pieces.iter().enumerate() {
        let t = (pos_secs - piece.word.start) as f32;
        if t < 0.0 {
            continue;
        }
        let mut cut = 0.0_f32;
        if cfg.block_glitch {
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
        // Keep upright (-90 deg) pillars unstretched so yaw.cos() does not compound squish.
        let stretch_x = if is_heavy && !piece.upright {
            1.14
        } else {
            1.0
        };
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
        let start_unit = sample_block_camera(plan, piece.word.start, cfg.block_camera)
            .2
            .max(plan.unit);
        let enter_headroom = if piece.enter == PieceEnter::Punch {
            1.0 + PUNCH_OVERSHOOT
        } else {
            1.12
        };
        let cap_r = renderer.cap_ratio(font_system, swash_cache, family, weight, false);
        let ref_px = (piece.size * start_unit * enter_headroom / cap_r).clamp(18.0, 320.0);
        let out_rgb = [
            cfg.block_outline_color.r,
            cfg.block_outline_color.g,
            cfg.block_outline_color.b,
        ];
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
            cfg.block_shadow,
            cfg.block_outline,
            out_rgb,
        );

        draw_piece(
            pixmap,
            &sprite,
            cam,
            piece,
            t,
            base_alpha,
            cut,
            pos_secs,
            out,
            cfg.block_trail,
            cfg.block_camera,
        );

        if cfg.block_star
            && is_heavy
            && ((t < 0.22 && piece.enter == PieceEnter::Punch) || beat > 0.18)
        {
            let star_in = clamp01((t - 0.02) / 0.05);
            let star_out = (1.0 - clamp01((t - 0.04) / 0.18)).powf(1.2);
            let intensity = if t < 0.22 && piece.enter == PieceEnter::Punch {
                (star_in * star_out * 0.9).max(beat)
            } else {
                beat
            };
            if intensity > 0.03 {
                star_spot = Some((piece.rect.right(), piece.rect.y, piece.size, intensity));
            }
        }
    }

    // Subtle 8-point star flash on punch landings and beats.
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

    if let Some(bundle) = subs {
        block_sub::draw_block_subs(
            renderer,
            font_system,
            swash_cache,
            pixmap,
            bundle,
            plan,
            cam,
            lin_unit,
            pos_secs,
            out,
            eff_alpha,
            &cfg.font,
        );
    }

    (clamped_center, (0.0, 0.0))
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
    use_trail: bool,
    feel: BlockCameraFeel,
) {
    let dur = match feel {
        BlockCameraFeel::Snappy => 0.18,
        BlockCameraFeel::Calm => 0.26,
    };
    let k = clamp01(t / dur);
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
            pt = pt.pre_translate(1.1 * sprite.cap_h * rest, 0.0);
            if use_trail {
                trail = Some((0.5 * sprite.cap_h * rest, 0.0));
            }
            alpha = clamp01(k * 3.0);
        }
        PieceEnter::Rise => {
            pt = pt.pre_translate(0.0, 0.75 * sprite.cap_h * rest);
            if use_trail {
                trail = Some((0.0, 0.35 * sprite.cap_h * rest));
            }
            alpha = clamp01(k * 2.2);
        }
        PieceEnter::Punch => {
            let grow = 1.0 + PUNCH_OVERSHOOT * rest;
            pt = pt
                .pre_translate(w_px * 0.5, -sprite.cap_h * 0.5)
                .pre_scale(grow, grow)
                .pre_translate(-w_px * 0.5, sprite.cap_h * 0.5);
            if use_trail {
                trail = Some((0.28 * sprite.cap_h * rest, 0.0));
            }
            alpha = clamp01(k * 3.5);
        }
        PieceEnter::Type => {
            if feel == BlockCameraFeel::Calm {
                let u = clamp01(t / 0.24);
                type_frac = 1.0 - (1.0 - u).powi(4);
            } else {
                type_frac = clamp01(t / 0.16);
            }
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
        && rest > 0.02
    {
        for step in [-1.0_f32, -0.5, 0.5, 1.0] {
            draw_tpl_sprite_q(
                pixmap,
                sprite,
                pt.pre_translate(tx * step, ty * step),
                op * 0.20,
                FilterQuality::Nearest,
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
    let op = alpha.clamp(0.0, 1.0);
    if op <= 0.004 {
        return;
    }
    let sh = sprite.pixmap.height() as f32;
    let sw = sprite.pixmap.width() as f32;
    let clip_right = (sprite.text_w * frac.clamp(0.0, 1.0)).min(sw - sprite.pad);
    let x0 = -sprite.pad;
    if clip_right <= x0 + 0.5 || sh <= 0.0 {
        return;
    }
    let y0 = -sprite.ascent - sprite.pad;
    let Some(clip_rect) = tiny_skia::Rect::from_ltrb(x0, y0, clip_right, y0 + sh) else {
        return;
    };
    let path = PathBuilder::from_rect(clip_rect);
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    paint.shader = Pattern::new(
        (*sprite.pixmap).as_ref(),
        SpreadMode::Pad,
        FilterQuality::Bilinear,
        op,
        Transform::from_translate(x0, y0),
    );
    pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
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
        quality: FilterQuality::Bilinear,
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
