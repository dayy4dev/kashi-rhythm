use std::sync::Arc;

use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::{clamp01, ease_out_cubic};
use kr_core::config::{ColorMode, Config};
use kr_core::stage::SimpleRng;
use kr_core::stage::edit_template::{
    PAPER_ROMAJI_RATIO, TemplatePlan, WordPiece, settle_camera_pieces,
};
use tiny_skia::{
    FillRule, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, PixmapPaint, SpreadMode,
    Transform,
};

use super::super::helpers::{box_blur_3pass, dilate_mask, rgb_arr_u32};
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

    // Draw earlier pieces on top so bottom romaji labels stay clear when rows tuck underneath.
    for (i, piece) in plan.pieces.iter().enumerate().rev() {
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
            cfg.romaji.bold,
            cfg.romaji.italic,
            cfg.romaji.opacity,
            if cfg.romaji.outline {
                cfg.romaji.outline_width
            } else {
                0.0
            },
            [
                cfg.romaji.outline_color.r,
                cfg.romaji.outline_color.g,
                cfg.romaji.outline_color.b,
            ],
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
                pb.line_to(-hw, hh);
            } else if bot_x >= 0.0 {
                pb.line_to(-hw + bot_x, hh);
                pb.line_to(-hw, hh);
            } else {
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
                    FilterQuality::Bilinear,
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
        quality: FilterQuality::Bilinear,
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
    romaji_bold: bool,
    romaji_italic: bool,
    romaji_opacity: f32,
    romaji_outline_w: f32,
    romaji_outline_rgb: [u8; 3],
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
    let out_w = if !romaji_text.is_empty() && romaji_outline_w >= 0.2 {
        romaji_outline_w.clamp(0.2, 4.0)
    } else {
        0.0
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
        romaji_bold: !romaji_text.is_empty() && romaji_bold,
        romaji_italic: !romaji_text.is_empty() && romaji_italic,
        romaji_op_x100: if romaji_text.is_empty() { 0 } else { op_x100 },
        romaji_outline_w_x10: (out_w * 10.0).round() as u8,
        romaji_outline_rgb: if out_w > 0.0 {
            rgb_arr_u32(romaji_outline_rgb)
        } else {
            0
        },
        family,
        px_q,
        seed: piece.seed,
        dark,
        washi,
        washi_rgb: if washi || (dark && !romaji_text.is_empty()) {
            rgb_arr_u32(washi_rgb)
        } else {
            0
        },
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
            if romaji_bold {
                Weight::SEMIBOLD
            } else {
                Weight::NORMAL
            },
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
        synthesize_torn_paper(union_ref, bw, bh, sw, sh, fpx, piece.seed, dark, None);

    if washi {
        paint_washi_tape(&mut out_pm, fpx, piece.seed, washi_rgb, dark, scrap_bounds);
    }

    // Lift glyph mask contrast to keep curves crisp.
    let ink_rgb = if dark { [244, 240, 234] } else { [20, 19, 23] };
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
            [72, 62, 56]
        };
        let op_mul = (0.58 + 0.42 * romaji_opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        if out_w > 0.0 {
            let rad = (out_w * (px_q as f32 / 64.0).clamp(0.7, 2.0))
                .round()
                .clamp(1.0, 6.0) as i32;
            let ring = dilate_mask(&sub_mask, bw, bh, rad);
            for (i, &raw_a) in ring.iter().enumerate().take(bw * bh) {
                if raw_a == 0 {
                    continue;
                }
                let a = (raw_a as f32 / 255.0).clamp(0.0, 1.0);
                let inv = 1.0 - a;
                let idx = i * 4;
                data[idx] =
                    (romaji_outline_rgb[0] as f32 * a + data[idx] as f32 * inv).round() as u8;
                data[idx + 1] =
                    (romaji_outline_rgb[1] as f32 * a + data[idx + 1] as f32 * inv).round() as u8;
                data[idx + 2] =
                    (romaji_outline_rgb[2] as f32 * a + data[idx + 2] as f32 * inv).round() as u8;
                data[idx + 3] = (255.0 * a + data[idx + 3] as f32 * inv).round() as u8;
            }
        }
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

pub(super) fn build_wave_profile(len: usize, unit_px: f32, seed: u64) -> Vec<f32> {
    if len == 0 {
        return Vec::new();
    }
    let mut rng = SimpleRng::new(seed);
    let sample_octave = |step: f32, amp: f32, rng: &mut SimpleRng| -> Vec<f32> {
        let s = step.max(2.0);
        let count = ((len as f32 / s).ceil() as usize).max(2) + 2;
        let pts: Vec<f32> = (0..count).map(|_| rng.range(0.0, amp)).collect();
        (0..len)
            .map(|i| {
                let f = i as f32 / s;
                let idx = (f.floor() as usize).min(count - 2);
                let t = f - idx as f32;
                let e = t * t * (3.0 - 2.0 * t);
                pts[idx] + (pts[idx + 1] - pts[idx]) * e
            })
            .collect()
    };
    let coarse = sample_octave(unit_px * 0.24, unit_px * 0.042, &mut rng);
    let fine = sample_octave(unit_px * 0.085, unit_px * 0.024, &mut rng);
    coarse.into_iter().zip(fine).map(|(c, f)| c + f).collect()
}

/// Renders a crisp full-res wavy torn-paper contour with downsampled fiber grain and soft shadow.
#[allow(clippy::too_many_arguments)]
pub(super) fn synthesize_torn_paper(
    union_mask: &[u8],
    bw: usize,
    bh: usize,
    sw: usize,
    sh: usize,
    unit_px: f32,
    seed: u64,
    dark: bool,
    explicit_box: Option<(f32, f32, f32, f32)>,
) -> (Pixmap, (f32, f32, f32, f32)) {
    let (bx0, by0, bx1, by1) = if let Some(b) = explicit_box {
        b
    } else {
        let mut min_x = bw;
        let mut max_x = 0usize;
        let mut min_y = bh;
        let mut max_y = 0usize;
        for y in 0..bh {
            let row = y * bw;
            for x in 0..bw {
                if union_mask[row + x] > 18 {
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
        let pad_x = (unit_px * 0.14).max(4.5);
        let pad_y = (unit_px * 0.11).max(4.0);
        (
            (min_x as f32 - pad_x).clamp(3.0, bw as f32 - 6.0),
            (min_y as f32 - pad_y).clamp(3.0, bh as f32 - 6.0),
            (max_x as f32 + 1.0 + pad_x).clamp(6.0, bw as f32 - 3.0),
            (max_y as f32 + 1.0 + pad_y).clamp(6.0, bh as f32 - 3.0),
        )
    };
    let scrap_bounds = (
        bx0 / bw.max(1) as f32,
        by0 / bh.max(1) as f32,
        bx1 / bw.max(1) as f32,
        by1 / bh.max(1) as f32,
    );

    let wave_unit = unit_px.clamp(22.0, 120.0);
    let top_d = build_wave_profile(bw, wave_unit, seed ^ 0x1111_2222);
    let bot_d = build_wave_profile(bw, wave_unit, seed ^ 0x3333_4444);
    let left_d = build_wave_profile(bh, wave_unit, seed ^ 0x5555_6666);
    let right_d = build_wave_profile(bh, wave_unit, seed ^ 0x7777_8888);
    let corner_r = (wave_unit * 0.075).clamp(2.5, 9.0);

    let mut grain_rng = SimpleRng::new(seed ^ 0xA5A5_5A5A);
    let mut noise = vec![0u8; sw * sh];
    for v in &mut noise {
        *v = (grain_rng.next_u64() & 0xFF) as u8;
    }
    let small_unit = (unit_px * sw as f32 / bw.max(1) as f32).max(16.0);
    let rough_r = ((small_unit * 0.035).round() as usize).max(1);
    let rough = box_blur_3pass(&noise, sw, sh, rough_r);

    let mut small_a = vec![0u8; sw * sh];
    let sx_to_full = bw as f32 / sw.max(1) as f32;
    let sy_to_full = bh as f32 / sh.max(1) as f32;
    for sy in 0..sh {
        let fy = (sy as f32 + 0.5) * sy_to_full;
        let iy = (fy as usize).min(bh.saturating_sub(1));
        let l = bx0 - left_d[iy];
        let r = bx1 + right_d[iy];
        let row = sy * sw;
        for sx in 0..sw {
            let fx = (sx as f32 + 0.5) * sx_to_full;
            let ix = (fx as usize).min(bw.saturating_sub(1));
            if fx >= l && fx <= r && fy >= (by0 - top_d[ix]) && fy <= (by1 + bot_d[ix]) {
                small_a[row + sx] = 255;
            }
        }
    }
    let drop_blur = box_blur_3pass(
        &small_a,
        sw,
        sh,
        ((small_unit * 0.07).round() as usize).max(1),
    );
    let dx = (wave_unit * 0.025).round().max(1.0);
    let dy = (wave_unit * 0.055).round().max(1.0);

    let base_tint = if dark {
        [34.0_f32, 33.0, 40.0]
    } else {
        [246.0_f32, 242.0, 234.0]
    };
    let mut out_pm = Pixmap::new(bw as u32, bh as u32).expect("valid full paper");
    let data = out_pm.data_mut();
    let full_to_sx = sw as f32 / bw.max(1) as f32;
    let full_to_sy = sh as f32 / bh.max(1) as f32;

    for y in 0..bh {
        let fy = y as f32 + 0.5;
        let l = bx0 - left_d[y];
        let r = bx1 + right_d[y];
        let gy = ((y as f32 * full_to_sy) as usize).min(sh.saturating_sub(1));
        let s_fy = (fy - dy) * full_to_sy;
        let s_y = s_fy.floor() as isize;
        let s_ty = (s_fy - s_y as f32).clamp(0.0, 1.0);
        let row_idx = y * bw;
        for x in 0..bw {
            let fx = x as f32 + 0.5;
            let t = by0 - top_d[x];
            let b = by1 + bot_d[x];
            let dx_in = (fx - l).min(r - fx);
            let dy_in = (fy - t).min(b - fy);
            let sd = if dx_in < corner_r && dy_in < corner_r {
                let ox = corner_r - dx_in;
                let oy = corner_r - dy_in;
                corner_r - (ox * ox + oy * oy).sqrt()
            } else {
                dx_in.min(dy_in)
            };
            let p = ((sd + 0.65) / 1.3).clamp(0.0, 1.0);

            let drop = if s_y >= 0 && (s_y as usize) + 1 < sh {
                let s_fx = (fx - dx) * full_to_sx;
                let s_x = s_fx.floor() as isize;
                if s_x >= 0 && (s_x as usize) + 1 < sw {
                    let s_tx = (s_fx - s_x as f32).clamp(0.0, 1.0);
                    let r0 = s_y as usize * sw + s_x as usize;
                    let r1 = r0 + sw;
                    let d0 = drop_blur[r0] as f32 * (1.0 - s_tx) + drop_blur[r0 + 1] as f32 * s_tx;
                    let d1 = drop_blur[r1] as f32 * (1.0 - s_tx) + drop_blur[r1 + 1] as f32 * s_tx;
                    (d0 * (1.0 - s_ty) + d1 * s_ty) / 255.0
                } else {
                    0.0
                }
            } else {
                0.0
            };

            let a = (p + (1.0 - p) * drop * 0.44).clamp(0.0, 1.0);
            if a <= 0.002 {
                continue;
            }
            let gx = ((x as f32 * full_to_sx) as usize).min(sw.saturating_sub(1));
            let rf = (rough[gy * sw + gx] as f32 / 255.0 - 0.5) * 2.0;
            let rim = (1.0 - (sd / 3.8).clamp(0.0, 1.0)).max(0.0);
            let tone = if dark {
                (0.96 + 0.03 * rf + 0.22 * rim).clamp(0.84, 1.28)
            } else {
                (0.988 + 0.024 * rf - 0.055 * rim).clamp(0.86, 1.08)
            };
            let idx = (row_idx + x) * 4;
            data[idx] = (p * tone * base_tint[0]).round().clamp(0.0, 255.0) as u8;
            data[idx + 1] = (p * tone * base_tint[1]).round().clamp(0.0, 255.0) as u8;
            data[idx + 2] = (p * tone * base_tint[2]).round().clamp(0.0, 255.0) as u8;
            data[idx + 3] = (a * 255.0).round() as u8;
        }
    }
    (out_pm, scrap_bounds)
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
    fn torn_paper_contour_stays_solid_inside_core_bounds() {
        let bw = 200usize;
        let bh = 100usize;
        let mut ink = vec![0u8; bw * bh];
        for y in 30..70 {
            for x in 35..165 {
                ink[y * bw + x] = 255;
            }
        }
        for seed in 1u64..=20 {
            let (pm, _) = synthesize_torn_paper(&ink, bw, bh, 80, 40, 60.0, seed, false, None);
            let data = pm.data();
            for y in 35..65 {
                for x in 42..158 {
                    assert_eq!(
                        data[(y * bw + x) * 4 + 3],
                        255,
                        "interior gap at ({x},{y}) for seed {seed}"
                    );
                }
            }
        }
    }
}
