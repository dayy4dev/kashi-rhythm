use std::sync::Arc;

use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::{clamp01, ease_out_cubic};
use kr_core::config::{ColorMode, Config};
use kr_core::stage::SimpleRng;
use kr_core::stage::edit_template::{
    PAPER_ROMAJI_RATIO, TemplatePlan, WordPiece, settle_camera_pieces,
};
use tiny_skia::{
    FillRule, FilterQuality, IntSize, Paint, PathBuilder, Pattern, Pixmap, PixmapPaint, SpreadMode,
    Transform,
};

use super::super::helpers::{box_blur_3pass, rgb_arr_u32};
use super::{PAPER_CACHE_CAP, PaperKey, PaperSprite, TemplateRenderer, rasterize_text_mask};
use crate::colors::mix_rgb;

const PAPER_DETAIL: f32 = 64.0;
const HAND_STRETCH: f32 = 0.90;
const MAX_SPRITE_DIM: usize = 4096;
const MAX_SPRITE_PIXELS: usize = 4 * 1024 * 1024;

pub(super) fn active_bottom_local(plan: &TemplatePlan, pos_secs: f64) -> f32 {
    let Some(first) = plan.pieces.first() else {
        return 0.0;
    };
    let mut active_bot = first.rect.bottom();
    for piece in &plan.pieces[1..] {
        let t = (pos_secs - piece.word.start) as f32;
        if t <= 0.0 {
            continue;
        }
        let b = piece.rect.bottom();
        if b > active_bot {
            active_bot += (b - active_bot) * ease_out_cubic(clamp01(t / 0.28));
        }
    }
    active_bot
}

pub(super) fn active_top_local(plan: &TemplatePlan, pos_secs: f64) -> f32 {
    let Some(first) = plan.pieces.first() else {
        return 0.0;
    };
    let mut active_top = first.rect.y;
    for piece in &plan.pieces[1..] {
        let t = (pos_secs - piece.word.start) as f32;
        if t <= 0.0 {
            continue;
        }
        if piece.rect.y < active_top {
            active_top += (piece.rect.y - active_top) * ease_out_cubic(clamp01(t / 0.28));
        }
    }
    active_top
}

pub(super) fn mask_ink_bbox(
    mask: &[u8],
    w: usize,
    h: usize,
) -> Option<(usize, usize, usize, usize)> {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            if mask[row + x] > 10 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    (min_x <= max_x && min_y <= max_y).then_some((min_x, min_y, max_x + 1, max_y + 1))
}

#[allow(clippy::too_many_arguments)]
fn blit_mask_region(
    dst: &mut [u8],
    dst_w: usize,
    dst_h: usize,
    src: &[u8],
    src_w: usize,
    bbox: (usize, usize, usize, usize),
    dst_x0: isize,
    dst_y0: isize,
) {
    let (sx0, sy0, sx1, sy1) = bbox;
    for sy in sy0..sy1 {
        let dy = dst_y0 + (sy - sy0) as isize;
        if dy < 0 || dy >= dst_h as isize {
            continue;
        }
        let s_row = sy * src_w;
        let d_row = dy as usize * dst_w;
        for sx in sx0..sx1 {
            let dx = dst_x0 + (sx - sx0) as isize;
            if dx < 0 || dx >= dst_w as isize {
                continue;
            }
            let v = src[s_row + sx];
            let di = d_row + dx as usize;
            if v > dst[di] {
                dst[di] = v;
            }
        }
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
    cfg: &Config,
    album_palette: [[u8; 3]; 3],
) -> (f32, f32) {
    if plan.pieces.is_empty() {
        return (0.0, 0.0);
    }
    let (cx, cy, _) = settle_camera_pieces(&plan.views, &plan.pieces, pos_secs, 0.05, 0.60);
    let count = plan.pieces.len().max(1);
    let stagger = (0.45 / count as f32).min(0.055);
    let beat_sc = 1.0 + 0.04 * beat;
    let unit = plan.unit;

    let cam = Transform::identity()
        .pre_translate(center.0 - origin.0, center.1 - origin.1)
        .pre_scale(unit * beat_sc, unit * beat_sc)
        .pre_translate(-cx, -cy);

    let hand_fam = renderer.resolved_fonts(font_system).hand_fam;
    let washi_rgb = if cfg.color == ColorMode::Custom {
        [cfg.text_color.r, cfg.text_color.g, cfg.text_color.b]
    } else {
        album_palette[0]
    };

    for (i, piece) in plan.pieces.iter().enumerate() {
        let t = (pos_secs - piece.word.start) as f32;
        if t < 0.0 {
            continue;
        }
        let out = if gone > 0.0 {
            clamp01((gone as f32 - i as f32 * stagger) / 0.32)
        } else {
            0.0
        };
        if out >= 1.0 {
            continue;
        }
        let alpha = (eff_alpha * clamp01(0.35 + t / 0.12) * (1.0 - out).powf(0.8)).clamp(0.0, 1.0);
        if alpha <= 0.004 {
            continue;
        }
        let sprite = get_or_build_paper(
            renderer,
            font_system,
            swash_cache,
            piece,
            hand_fam,
            &cfg.font,
            cfg.romaji.enabled,
            cfg.romaji.italic,
            cfg.romaji.opacity,
            unit,
            cfg.paper_dark,
            cfg.paper_washi && piece.washi,
            washi_rgb,
        );
        draw_scrap(pixmap, &sprite, cam, piece, t, out, alpha, cfg.paper_tilt);
    }

    (
        plan.bounds.w * unit * beat_sc * 0.5,
        plan.bounds.h * unit * beat_sc * 0.5,
    )
}

#[allow(clippy::too_many_arguments)]
fn draw_scrap(
    pixmap: &mut Pixmap,
    sprite: &PaperSprite,
    cam: Transform,
    piece: &WordPiece,
    t: f32,
    out: f32,
    alpha: f32,
    tilt_mul: f32,
) {
    let turn = if piece.seed & 1 == 0 { -1.0 } else { 1.0 };
    let k = clamp01(t / 0.42);
    let e = 1.0 - (1.0 - k).powi(3);
    let rest = 1.0 - e;
    let slow = (1.0 - clamp01(t / 0.75)).powi(2);
    let fall = out * out;
    let angle = piece.angle_deg * tilt_mul
        + turn * 34.0 * rest
        + 1.3 * (t * 1.1 + (piece.seed % 7) as f32).sin()
        + turn * 48.0 * fall;
    let scale_mul = 1.0 + 0.26 * slow + 0.08 * fall;

    let c = (piece.rect.center_x(), piece.rect.center_y());
    let draw_scale = piece.size / sprite.em_px.max(1.0);
    let tr = cam
        .pre_translate(c.0 + 0.12 * turn * rest, c.1 + 0.4 * rest + 0.9 * fall)
        .pre_rotate(angle)
        .pre_scale(scale_mul * draw_scale, scale_mul * draw_scale);
    let w = sprite.pixmap.width() as f32;
    let h = sprite.pixmap.height() as f32;
    let hw = w * 0.5;
    let hh = h * 0.5;
    let shown = clamp01(t / 0.13);

    if shown < 0.99 {
        let edge = w * shown;
        let lean = (h * 0.35).max(1.0);
        let top_x = edge + 0.5 * lean;
        let bot_x = edge - 0.5 * lean;
        if top_x <= 0.0 && bot_x <= 0.0 {
            return;
        }
        if top_x < w || bot_x < w {
            let mut pb = PathBuilder::new();
            pb.move_to(-hw, -hh);
            pb.line_to(-hw + top_x.clamp(0.0, w), -hh);
            if top_x > w {
                let ty = (top_x - w) / lean;
                pb.line_to(hw, -hh + h * ty.clamp(0.0, 1.0));
            }
            if bot_x >= w {
                pb.line_to(hw, hh);
            } else {
                pb.line_to(-hw + bot_x.clamp(0.0, w), hh);
            }
            if bot_x < 0.0 {
                let ty = top_x / lean;
                pb.line_to(-hw, -hh + h * ty.clamp(0.0, 1.0));
            }
            pb.close();
            if let Some(path) = pb.finish() {
                let mut paint = Paint {
                    anti_alias: true,
                    ..Default::default()
                };
                paint.shader = Pattern::new(
                    (*sprite.pixmap).as_ref(),
                    SpreadMode::Pad,
                    FilterQuality::Bicubic,
                    alpha,
                    Transform::from_translate(-hw, -hh),
                );
                pixmap.fill_path(&path, &paint, FillRule::Winding, tr, None);
            }
            return;
        }
    }

    let paint = PixmapPaint {
        opacity: alpha,
        quality: FilterQuality::Bicubic,
        ..Default::default()
    };
    pixmap.draw_pixmap(
        0,
        0,
        (*sprite.pixmap).as_ref(),
        &paint,
        tr.pre_translate(-hw, -hh),
        None,
    );
}

#[allow(clippy::too_many_arguments)]
fn get_or_build_paper(
    renderer: &mut TemplateRenderer,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    piece: &WordPiece,
    family: &'static str,
    romaji_font: &str,
    romaji_enabled: bool,
    romaji_italic: bool,
    romaji_opacity: f32,
    unit: f32,
    dark: bool,
    washi: bool,
    washi_rgb: [u8; 3],
) -> PaperSprite {
    renderer.lru_clock = renderer.lru_clock.wrapping_add(1);
    let px = ((piece.size * unit * 1.28).round() as u32).clamp(18, 240);
    let px_q = (px / 2).max(6) * 2;
    let romaji_text = if romaji_enabled && romaji_opacity > 0.01 {
        piece.romaji.trim()
    } else {
        ""
    };
    let op_x100 = (romaji_opacity.clamp(0.0, 1.0) * 100.0).round() as u8;
    let key = PaperKey {
        text: piece.word.text.clone(),
        romaji: romaji_text.to_owned(),
        romaji_font: if romaji_text.is_empty() {
            String::new()
        } else {
            romaji_font.to_owned()
        },
        romaji_italic: !romaji_text.is_empty() && romaji_italic,
        romaji_op_x100: if romaji_text.is_empty() { 0 } else { op_x100 },
        family,
        px_q,
        seed: piece.seed,
        dark,
        washi,
        washi_rgb: rgb_arr_u32(washi_rgb),
        is_adlib: piece.word.is_adlib,
    };
    if let Some(hit) = renderer.papers.get_mut(&key) {
        hit.last_used = renderer.lru_clock;
        return hit.clone();
    }

    let fpx = px_q as f32;
    let small = fpx.min(PAPER_DETAIL);
    let pad_full = (fpx * 0.34).ceil().max(12.0);
    let (main_mask, sub_mask_opt, union_opt, bw, bh) = if romaji_text.is_empty() {
        let (ink_mask, bw, bh, _, _) = rasterize_text_mask(
            font_system,
            swash_cache,
            &piece.word.text,
            family,
            fpx,
            Weight::NORMAL,
            false,
            1.0,
            HAND_STRETCH,
            pad_full,
        );
        (ink_mask, None, None, bw, bh)
    } else {
        let main_pad = (fpx * 0.12).ceil().max(4.0);
        let (m_raw, mw, mh, _, _) = rasterize_text_mask(
            font_system,
            swash_cache,
            &piece.word.text,
            family,
            fpx,
            Weight::NORMAL,
            false,
            1.0,
            HAND_STRETCH,
            main_pad,
        );
        let r_px = (fpx * PAPER_ROMAJI_RATIO).clamp(11.0, 68.0);
        let sub_pad = (r_px * 0.22).ceil().max(4.0);
        let (s_raw, smw, smh, _, _) = rasterize_text_mask(
            font_system,
            swash_cache,
            romaji_text,
            romaji_font,
            r_px,
            Weight::SEMIBOLD,
            romaji_italic,
            1.0,
            1.0,
            sub_pad,
        );
        let mb = mask_ink_bbox(&m_raw, mw, mh).unwrap_or((0, 0, mw, mh));
        let sb_opt = mask_ink_bbox(&s_raw, smw, smh);
        let main_iw = mb.2 - mb.0;
        let main_ih = mb.3 - mb.1;
        let gap_px = (fpx * 0.055).round().max(2.0) as usize;
        let (sub_iw, sub_ih) = sb_opt.map_or((0, 0), |b| (b.2 - b.0, b.3 - b.1));
        let content_w = main_iw.max(sub_iw).max(8);
        let content_h = if sub_ih > 0 {
            main_ih + gap_px + sub_ih
        } else {
            main_ih
        }
        .max(8);
        let bh = (content_h + pad_full as usize * 2 + 4).clamp(1, MAX_SPRITE_DIM);
        let max_bw = (MAX_SPRITE_PIXELS / bh).clamp(1, MAX_SPRITE_DIM);
        let bw = (content_w + pad_full as usize * 2 + 4).clamp(1, max_bw);

        let mut main_canvas = vec![0u8; bw * bh];
        let mut union = vec![0u8; bw * bh];
        let content_y0 = ((bh as isize - content_h as isize) / 2).max(0);
        let main_x0 = (bw as isize - main_iw as isize) / 2;
        blit_mask_region(
            &mut main_canvas,
            bw,
            bh,
            &m_raw,
            mw,
            mb,
            main_x0,
            content_y0,
        );
        blit_mask_region(&mut union, bw, bh, &m_raw, mw, mb, main_x0, content_y0);

        let sub_canvas_opt = sb_opt.map(|sb| {
            let mut sub_canvas = vec![0u8; bw * bh];
            let sub_x0 = (bw as isize - sub_iw as isize) / 2;
            let sub_y0 = content_y0 + main_ih as isize + gap_px as isize;
            blit_mask_region(&mut sub_canvas, bw, bh, &s_raw, smw, sb, sub_x0, sub_y0);
            blit_mask_region(&mut union, bw, bh, &s_raw, smw, sb, sub_x0, sub_y0);
            sub_canvas
        });
        (main_canvas, sub_canvas_opt, Some(union), bw, bh)
    };
    let union_ref = union_opt.as_deref().unwrap_or(&main_mask);
    let sw = ((bw as f32 * small / fpx).ceil() as usize).max(16);
    let sh = ((bh as f32 * small / fpx).ceil() as usize).max(12);
    let (mut out_pm, scrap_bounds) =
        synthesize_torn_paper(union_ref, bw, bh, sw, sh, small, piece.seed, dark);

    if washi {
        paint_washi_tape(&mut out_pm, fpx, piece.seed, washi_rgb, dark, scrap_bounds);
    }

    // Lift glyph mask contrast to keep curves crisp.
    let ink_rgb = if dark { [244, 241, 234] } else { [22, 21, 24] };
    let data = out_pm.data_mut();
    for (i, &raw_a) in main_mask.iter().enumerate().take(bw * bh) {
        if raw_a == 0 {
            continue;
        }
        let a = (raw_a as f32 / 255.0).powf(0.86).clamp(0.0, 1.0);
        let inv = 1.0 - a;
        let idx = i * 4;
        data[idx] = (ink_rgb[0] as f32 * a + data[idx] as f32 * inv).round() as u8;
        data[idx + 1] = (ink_rgb[1] as f32 * a + data[idx + 1] as f32 * inv).round() as u8;
        data[idx + 2] = (ink_rgb[2] as f32 * a + data[idx + 2] as f32 * inv).round() as u8;
        data[idx + 3] = (255.0 * a + data[idx + 3] as f32 * inv).round() as u8;
    }
    if let Some(sub_mask) = sub_mask_opt {
        let roma_rgb = if dark {
            mix_rgb(washi_rgb, [242, 238, 232], 0.58)
        } else {
            [84, 72, 66]
        };
        let op_mul = (0.40 + 0.60 * romaji_opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        for (i, &raw_a) in sub_mask.iter().enumerate().take(bw * bh) {
            if raw_a == 0 {
                continue;
            }
            let a = ((raw_a as f32 / 255.0).powf(0.88) * op_mul).clamp(0.0, 1.0);
            let inv = 1.0 - a;
            let idx = i * 4;
            data[idx] = (roma_rgb[0] as f32 * a + data[idx] as f32 * inv).round() as u8;
            data[idx + 1] = (roma_rgb[1] as f32 * a + data[idx + 1] as f32 * inv).round() as u8;
            data[idx + 2] = (roma_rgb[2] as f32 * a + data[idx + 2] as f32 * inv).round() as u8;
            data[idx + 3] = (255.0 * a + data[idx + 3] as f32 * inv).round() as u8;
        }
    }

    let sp = PaperSprite {
        pixmap: Arc::new(out_pm),
        em_px: fpx,
        last_used: renderer.lru_clock,
    };
    if renderer.papers.len() >= PAPER_CACHE_CAP
        && let Some(oldest) = renderer
            .papers
            .iter()
            .min_by_key(|(_, v)| v.last_used)
            .map(|(k, _)| k.clone())
    {
        renderer.papers.remove(&oldest);
    }
    renderer.papers.insert(key, sp.clone());
    sp
}

#[allow(clippy::too_many_arguments)]
pub(super) fn synthesize_torn_paper(
    union_mask: &[u8],
    bw: usize,
    bh: usize,
    sw: usize,
    sh: usize,
    small: f32,
    seed: u64,
    dark: bool,
) -> (Pixmap, (f32, f32, f32, f32)) {
    // Build a continuous torn-paper mask around actual ink bounds so scraps never split internally.
    let (small_mask, scrap_bounds) = build_torn_paper_mask(union_mask, bw, bh, sw, sh, small, seed);
    let mut rng = SimpleRng::new(seed ^ 0xA5A5_5A5A);

    let mut noise = vec![0u8; sw * sh];
    for v in &mut noise {
        *v = (rng.next_u64() & 0xFF) as u8;
    }
    let rough_r = ((small * 0.032).round() as usize).max(1);
    let soft_r = ((small * 0.042).round() as usize).max(1);
    let rough = box_blur_3pass(&noise, sw, sh, rough_r);
    let soft = box_blur_3pass(&small_mask, sw, sh, soft_r);

    let mut paper_a = vec![0u8; sw * sh];
    let mut inner = vec![0.0_f32; sw * sh];
    for i in 0..sw * sh {
        let sf = soft[i] as f32 / 255.0;
        let rf = (rough[i] as f32 / 255.0 - 0.5) * 2.2;
        let p = ((sf + rf * 0.085 - 0.46) * 10.5 + 0.5).clamp(0.0, 1.0);
        paper_a[i] = (p * 255.0).round() as u8;
        inner[i] = ((sf - 0.64) * 5.0).clamp(0.0, 1.0);
    }

    let drop_blur = box_blur_3pass(&paper_a, sw, sh, ((small * 0.065).round() as usize).max(1));
    let dx = ((small * 0.035).round() as isize).max(1);
    let dy = ((small * 0.065).round() as isize).max(1);

    let base_tint = if dark {
        [34.0_f32, 33.0, 40.0]
    } else {
        [245.0_f32, 241.0, 233.0]
    };
    let mut small_rgba = vec![0u8; sw * sh * 4];
    for y in 0..sh {
        for x in 0..sw {
            let i = y * sw + x;
            let p = paper_a[i] as f32 / 255.0;
            let rf = (rough[i] as f32 / 255.0 - 0.5) * 2.0;
            let edge_rim = 1.0 - inner[i];
            let tone = if dark {
                (0.96 + 0.03 * rf + 0.30 * edge_rim).clamp(0.80, 1.38)
            } else {
                (0.985 + 0.025 * rf - 0.08 * edge_rim).clamp(0.75, 1.12)
            };
            let sy = y as isize - dy;
            let sx = x as isize - dx;
            let drop = if sy >= 0 && sx >= 0 && (sy as usize) < sh && (sx as usize) < sw {
                drop_blur[sy as usize * sw + sx as usize] as f32 / 255.0
            } else {
                0.0
            };
            let a = (p + (1.0 - p) * drop * 0.48).clamp(0.0, 1.0);
            let idx = i * 4;
            small_rgba[idx] = (p * tone * base_tint[0]).round().clamp(0.0, 255.0) as u8;
            small_rgba[idx + 1] = (p * tone * base_tint[1]).round().clamp(0.0, 255.0) as u8;
            small_rgba[idx + 2] = (p * tone * base_tint[2]).round().clamp(0.0, 255.0) as u8;
            small_rgba[idx + 3] = (a * 255.0).round() as u8;
        }
    }

    let small_pm = Pixmap::from_vec(
        small_rgba,
        IntSize::from_wh(sw as u32, sh as u32).expect("valid paper small"),
    )
    .expect("valid paper pixmap");
    let mut out_pm = Pixmap::new(bw as u32, bh as u32).expect("valid full paper");
    let up_sx = bw as f32 / sw as f32;
    let up_sy = bh as f32 / sh as f32;
    out_pm.draw_pixmap(
        0,
        0,
        small_pm.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..Default::default()
        },
        Transform::from_scale(up_sx, up_sy),
        None,
    );
    (out_pm, scrap_bounds)
}

fn build_torn_paper_mask(
    ink_mask: &[u8],
    bw: usize,
    bh: usize,
    sw: usize,
    sh: usize,
    small: f32,
    seed: u64,
) -> (Vec<u8>, (f32, f32, f32, f32)) {
    let mut min_x = bw;
    let mut max_x = 0usize;
    let mut min_y = bh;
    let mut max_y = 0usize;
    for y in 0..bh {
        let row = y * bw;
        for x in 0..bw {
            if ink_mask[row + x] > 18 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x >= max_x || min_y >= max_y {
        min_x = bw / 4;
        max_x = bw * 3 / 4;
        min_y = bh / 4;
        max_y = bh * 3 / 4;
    }

    let sx = sw as f32 / bw.max(1) as f32;
    let sy = sh as f32 / bh.max(1) as f32;
    let pad_x = (small * 0.125).max(2.5);
    let pad_y = (small * 0.105).max(2.5);
    let bx0 = ((min_x as f32 * sx - pad_x).floor() as isize).clamp(2, sw as isize - 3);
    let bx1 = ((max_x as f32 * sx + pad_x).ceil() as isize).clamp(bx0 + 2, sw as isize - 2);
    let by0 = ((min_y as f32 * sy - pad_y).floor() as isize).clamp(2, sh as isize - 3);
    let by1 = ((max_y as f32 * sy + pad_y).ceil() as isize).clamp(by0 + 2, sh as isize - 2);

    let mut mask = vec![0u8; sw * sh];
    for y in by0..by1 {
        let row = y as usize * sw;
        for x in bx0..bx1 {
            mask[row + x as usize] = 255;
        }
    }

    // Add outward-only torn edge tabs so the core scrap stays 100% solid with zero interior slits.
    let mut rng = SimpleRng::new(seed);
    let h_steps = (((bx1 - bx0) as f32 / (small * 0.13).max(2.5)).ceil() as usize).clamp(4, 22);
    let step_w = (bx1 - bx0) as f32 / h_steps as f32;
    for s in 0..h_steps {
        let x0 = (bx0 as f32 + s as f32 * step_w).floor() as isize;
        let x1 = ((bx0 as f32 + (s + 1) as f32 * step_w).ceil() as isize + 1).min(sw as isize - 2);
        let top_out = rng.range(0.0, small * 0.045).round() as isize;
        let bot_out = rng.range(0.0, small * 0.045).round() as isize;
        for y in (by0 - top_out).max(1)..by0 {
            let row = y as usize * sw;
            for x in x0.max(1)..x1 {
                mask[row + x as usize] = 255;
            }
        }
        for y in by1..(by1 + bot_out).min(sh as isize - 1) {
            let row = y as usize * sw;
            for x in x0.max(1)..x1 {
                mask[row + x as usize] = 255;
            }
        }
    }

    let v_steps = (((by1 - by0) as f32 / (small * 0.14).max(2.5)).ceil() as usize).clamp(3, 12);
    let step_h = (by1 - by0) as f32 / v_steps as f32;
    for s in 0..v_steps {
        let y0 = (by0 as f32 + s as f32 * step_h).floor() as isize;
        let y1 = ((by0 as f32 + (s + 1) as f32 * step_h).ceil() as isize + 1).min(sh as isize - 2);
        let left_out = rng.range(0.0, small * 0.045).round() as isize;
        let right_out = rng.range(0.0, small * 0.045).round() as isize;
        for y in y0.max(1)..y1 {
            let row = y as usize * sw;
            for x in (bx0 - left_out).max(1)..bx0 {
                mask[row + x as usize] = 255;
            }
            for x in bx1..(bx1 + right_out).min(sw as isize - 1) {
                mask[row + x as usize] = 255;
            }
        }
    }

    let norm = (
        bx0 as f32 / sw.max(1) as f32,
        by0 as f32 / sh.max(1) as f32,
        bx1 as f32 / sw.max(1) as f32,
        by1 as f32 / sh.max(1) as f32,
    );
    (mask, norm)
}

// Translucent album-tinted washi tape anchored on the scrap edge.
fn paint_washi_tape(
    pixmap: &mut Pixmap,
    fpx: f32,
    seed: u64,
    accent: [u8; 3],
    dark: bool,
    scrap_bounds: (f32, f32, f32, f32),
) {
    let w = pixmap.width() as f32;
    let h = pixmap.height() as f32;
    let s_left = scrap_bounds.0 * w;
    let s_top = scrap_bounds.1 * h;
    let s_right = scrap_bounds.2 * w;
    let s_w = (s_right - s_left).max(16.0);
    let tape_w = (fpx * 0.92).min(s_w * 0.68).max(16.0);
    let tape_h = (fpx * 0.22).clamp(6.0, 18.0);
    let side = if seed & 2 == 0 { -1.0 } else { 1.0 };
    let cx = s_left + s_w * if side < 0.0 { 0.28 } else { 0.72 };
    let cy = (s_top + tape_h * 0.14).max(tape_h * 0.65);
    let angle = side * 10.0_f32;
    let col = if dark {
        mix_rgb(accent, [255, 255, 255], 0.18)
    } else {
        mix_rgb(accent, [248, 244, 236], 0.20)
    };
    let hw = tape_w * 0.5;
    let hh = tape_h * 0.5;
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(-hw + 2.0, -hh);
    pb.line_to(hw - 1.5, -hh + 0.5);
    pb.line_to(hw, -hh * 0.25);
    pb.line_to(hw - 2.2, hh * 0.3);
    pb.line_to(hw - 0.5, hh);
    pb.line_to(-hw + 1.0, hh - 0.6);
    pb.line_to(-hw, hh * 0.2);
    pb.line_to(-hw + 2.4, -hh * 0.3);
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = tiny_skia::Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(col[0], col[1], col[2], 196);
        let tr = Transform::identity()
            .pre_translate(cx, cy)
            .pre_rotate(angle);
        pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tr, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn torn_paper_mask_stays_continuous_without_interior_splits() {
        let bw = 200usize;
        let bh = 100usize;
        let mut ink = vec![0u8; bw * bh];
        for y in 30..70 {
            for x in 35..165 {
                ink[y * bw + x] = 255;
            }
        }
        let sw = 120usize;
        let sh = 60usize;
        for seed in 1u64..=20 {
            let (mask, _) = build_torn_paper_mask(&ink, bw, bh, sw, sh, 60.0, seed);
            for y in 20..40 {
                for x in 25..95 {
                    assert_eq!(
                        mask[y * sw + x],
                        255,
                        "interior gap at ({x},{y}) for seed {seed}"
                    );
                }
            }
        }
    }
}
