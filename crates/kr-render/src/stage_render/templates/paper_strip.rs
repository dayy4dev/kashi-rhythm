use std::sync::Arc;

use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::{clamp01, ease_out_cubic};
use kr_core::config::{ColorMode, Config, PaperTranslationStyle};
use kr_core::stage::edit_template::TemplatePlan;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

use super::super::helpers::{box_blur_3pass, dilate_mask, rgb_arr_u32};
use super::bounds::SAFE_PAD;
use super::paper::{build_wave_profile, mask_ink_bbox};
use super::raster::rasterize_text_mask;
use super::{STRIP_CACHE_CAP, StripKey, StripSprite, TemplateRenderer};
use crate::colors::mix_rgb;

const MAX_STRIP_ROWS: usize = 3;
const SHADOW_PAD: f32 = 8.0;
const NOTE_DETAIL: f32 = 56.0;

#[derive(Debug, Clone)]
pub(super) struct StripSpec {
    pub(super) rows: Vec<String>,
    pub(super) font_px: f32,
    pub(super) pad_x: f32,
    pub(super) pad_y: f32,
    pub(super) line_h: f32,
    pub(super) strip_w: f32,
    pub(super) strip_h: f32,
    pub(super) angle_deg: f32,
    pub(super) rot_hw: f32,
    pub(super) rot_hh: f32,
    pub(super) is_note: bool,
    pub(super) seed: u64,
}

fn rotated_half_extents(w: f32, h: f32, angle_deg: f32, is_note: bool) -> (f32, f32) {
    let rad = angle_deg.to_radians();
    let c = rad.cos().abs();
    let s = rad.sin().abs();
    let extra = if is_note { 8.0 } else { 3.0 };
    ((w * c + h * s) * 0.5 + extra, (w * s + h * c) * 0.5 + extra)
}

#[allow(clippy::too_many_arguments)]
fn split_long_token(
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    renderer: &mut TemplateRenderer,
    token: &str,
    font: &str,
    px: f32,
    weight: Weight,
    italic: bool,
    max_text_w: f32,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in token.chars() {
        let mut cand = cur.clone();
        cand.push(ch);
        let w = renderer.measure_px_dyn(fs, sw, &cand, font, weight, italic, px);
        if !cur.is_empty() && w > max_text_w {
            out.push(cur);
            cur = ch.to_string();
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub(super) fn wrap_strip_lines(
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    renderer: &mut TemplateRenderer,
    text: &str,
    font: &str,
    px: f32,
    weight: Weight,
    italic: bool,
    max_text_w: f32,
) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut rows = Vec::new();
    let mut cur = String::new();
    for word in trimmed.split_whitespace() {
        let cand = if cur.is_empty() {
            word.to_owned()
        } else {
            format!("{cur} {word}")
        };
        let cw = renderer.measure_px_dyn(fs, sw, &cand, font, weight, italic, px);
        if cw <= max_text_w {
            cur = cand;
            continue;
        }
        if !cur.is_empty() {
            rows.push(cur);
            cur = String::new();
        }
        let ww = renderer.measure_px_dyn(fs, sw, word, font, weight, italic, px);
        if ww <= max_text_w {
            cur = word.to_owned();
        } else {
            let mut parts =
                split_long_token(fs, sw, renderer, word, font, px, weight, italic, max_text_w);
            if let Some(last) = parts.pop() {
                rows.extend(parts);
                cur = last;
            }
        }
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    if rows.len() > MAX_STRIP_ROWS {
        let mut tail = rows.split_off(MAX_STRIP_ROWS - 1).join(" ");
        while tail.chars().count() > 4
            && renderer.measure_px_dyn(fs, sw, &format!("{tail}..."), font, weight, italic, px)
                > max_text_w
        {
            tail.pop();
        }
        tail = tail.trim_end().to_owned();
        if !tail.is_empty() {
            tail.push_str("...");
            rows.push(tail);
        }
    }
    rows
}

#[allow(clippy::too_many_arguments)]
pub(super) fn measure_strip(
    renderer: &mut TemplateRenderer,
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    text: &str,
    font: &str,
    font_px: f32,
    bold: bool,
    italic: bool,
    max_strip_w: f32,
    pad_x: f32,
    pad_y: f32,
    angle_deg: f32,
    is_note: bool,
    seed: u64,
) -> Option<StripSpec> {
    let weight = if bold {
        Weight::SEMIBOLD
    } else {
        Weight::NORMAL
    };
    let min_w = (font_px * 2.2 + pad_x * 2.0).max(40.0);
    let clamped_max = max_strip_w.max(min_w);
    let max_text_w = (clamped_max - pad_x * 2.0).max(24.0);
    let rows = wrap_strip_lines(
        fs, sw, renderer, text, font, font_px, weight, italic, max_text_w,
    );
    if rows.is_empty() {
        return None;
    }
    let widest = rows
        .iter()
        .map(|r| renderer.measure_px_dyn(fs, sw, r, font, weight, italic, font_px))
        .fold(0.0_f32, f32::max);
    let strip_w = (widest + pad_x * 2.0).min(clamped_max).max(min_w);
    let line_h = if is_note {
        (font_px * 1.14).ceil()
    } else {
        (font_px * 1.24).ceil()
    };
    let strip_h = pad_y * 2.0 + rows.len() as f32 * line_h;
    let eff_angle = if is_note { angle_deg } else { 0.0 };
    let (rot_hw, rot_hh) = rotated_half_extents(strip_w, strip_h, eff_angle, is_note);
    Some(StripSpec {
        rows,
        font_px,
        pad_x,
        pad_y,
        line_h,
        strip_w,
        strip_h,
        angle_deg: eff_angle,
        rot_hw,
        rot_hh,
        is_note,
        seed,
    })
}

pub(super) fn clamp_strip_center(
    cx: f32,
    cy: f32,
    spec: &StripSpec,
    sw: f32,
    sh: f32,
) -> (f32, f32) {
    let min_x = SAFE_PAD + spec.rot_hw;
    let max_x = sw - SAFE_PAD - spec.rot_hw;
    let x = if min_x >= max_x {
        sw * 0.5
    } else {
        cx.clamp(min_x, max_x)
    };
    let min_y = SAFE_PAD + spec.rot_hh;
    let max_y = sh - SAFE_PAD - spec.rot_hh;
    let y = if min_y >= max_y {
        sh * 0.5
    } else {
        cy.clamp(min_y, max_y)
    };
    (x, y)
}

/// Computes when the translation note should begin pasting in so it never pops up under word #1.
pub(super) fn note_reveal_time(plan: &TemplatePlan) -> f64 {
    let first = plan.pieces.first().map_or(0.0, |p| p.word.start);
    let main_count = plan.pieces.iter().filter(|p| !p.word.is_adlib).count();
    if main_count <= 2 {
        return first;
    }
    let mid_idx = (main_count - 1) / 2;
    let mid_start = plan
        .pieces
        .iter()
        .filter(|p| !p.word.is_adlib)
        .nth(mid_idx)
        .map_or(first, |p| p.word.start);
    mid_start.min(first + 0.55)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_mask_into(
    dst: &mut [u8],
    dst_w: usize,
    dst_h: usize,
    mask: &[u8],
    mw: usize,
    bbox: (usize, usize, usize, usize),
    dst_x0: isize,
    dst_y0: isize,
    rgb: [u8; 3],
    op_mul: f32,
    gamma: f32,
) {
    let (sx0, sy0, sx1, sy1) = bbox;
    for sy in sy0..sy1 {
        let dy = dst_y0 + (sy - sy0) as isize;
        if dy < 0 || dy >= dst_h as isize {
            continue;
        }
        let s_row = sy * mw;
        let d_row = dy as usize * dst_w;
        for sx in sx0..sx1 {
            let dx = dst_x0 + (sx - sx0) as isize;
            if dx < 0 || dx >= dst_w as isize {
                continue;
            }
            let raw_a = mask[s_row + sx];
            if raw_a == 0 {
                continue;
            }
            let a = ((raw_a as f32 / 255.0).powf(gamma) * op_mul).clamp(0.0, 1.0);
            let inv = 1.0 - a;
            let idx = (d_row + dx as usize) * 4;
            dst[idx] = (rgb[0] as f32 * a + dst[idx] as f32 * inv).round() as u8;
            dst[idx + 1] = (rgb[1] as f32 * a + dst[idx + 1] as f32 * inv).round() as u8;
            dst[idx + 2] = (rgb[2] as f32 * a + dst[idx + 2] as f32 * inv).round() as u8;
            dst[idx + 3] = (255.0 * a + dst[idx + 3] as f32 * inv).round() as u8;
        }
    }
}

/// Builds a compact torn-paper note whose silhouette hugs each line's actual ink width.
#[allow(clippy::too_many_arguments)]
fn synthesize_contoured_note(
    bw: usize,
    bh: usize,
    sw: usize,
    sh: usize,
    unit_px: f32,
    seed: u64,
    dark: bool,
    row_boxes: &[(f32, f32, f32, f32)],
    edge_pad: f32,
) -> Pixmap {
    let mut g_min_x = bw as f32;
    let mut g_max_x = 0.0_f32;
    let mut g_min_y = bh as f32;
    let mut g_max_y = 0.0_f32;
    for &(lx, ty, rx, by) in row_boxes {
        g_min_x = g_min_x.min(lx);
        g_max_x = g_max_x.max(rx);
        g_min_y = g_min_y.min(ty);
        g_max_y = g_max_y.max(by);
    }
    if g_min_x >= g_max_x || g_min_y >= g_max_y {
        g_min_x = edge_pad;
        g_max_x = (bw as f32 - edge_pad).max(edge_pad + 8.0);
        g_min_y = edge_pad;
        g_max_y = (bh as f32 - edge_pad).max(edge_pad + 8.0);
    }

    let cx = (g_min_x + g_max_x) * 0.5;
    let shoulder = (unit_px * 0.36).max(6.0);
    let mut left_env = vec![cx; bh];
    let mut right_env = vec![cx; bh];
    for y in 0..bh {
        let fy = y as f32 + 0.5;
        let mut l = cx;
        let mut r = cx;
        let mut covered = false;
        for &(rl, rt, rr, rb) in row_boxes {
            if fy >= rt && fy <= rb {
                if !covered {
                    l = rl;
                    r = rr;
                    covered = true;
                } else {
                    l = l.min(rl);
                    r = r.max(rr);
                }
            } else {
                let d = if fy < rt { rt - fy } else { fy - rb };
                if d < shoulder {
                    let t = 1.0 - d / shoulder;
                    let e = t * t * (3.0 - 2.0 * t);
                    let sl = cx + (rl - cx) * e;
                    let sr = cx + (rr - cx) * e;
                    if !covered {
                        l = sl;
                        r = sr;
                        covered = true;
                    } else {
                        l = l.min(sl);
                        r = r.max(sr);
                    }
                }
            }
        }
        left_env[y] = l.clamp(3.0, bw as f32 - 6.0);
        right_env[y] = r.clamp(left_env[y] + 4.0, bw as f32 - 3.0);
    }

    let wave_unit = (unit_px * 1.35).clamp(18.0, 92.0);
    let top_d = build_wave_profile(bw, wave_unit, seed ^ 0x1111_2222);
    let bot_d = build_wave_profile(bw, wave_unit, seed ^ 0x3333_4444);
    let left_d = build_wave_profile(bh, wave_unit, seed ^ 0x5555_6666);
    let right_d = build_wave_profile(bh, wave_unit, seed ^ 0x7777_8888);
    let corner_r = (unit_px * 0.16).clamp(2.5, 7.0);

    let mut grain_seed = seed ^ 0xA5A5_5A5A;
    let mut noise = vec![0u8; sw * sh];
    for v in &mut noise {
        grain_seed = grain_seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *v = (grain_seed >> 56) as u8;
    }
    let small_unit = (unit_px * sw as f32 / bw.max(1) as f32).max(12.0);
    let rough_r = ((small_unit * 0.04).round() as usize).max(1);
    let rough = box_blur_3pass(&noise, sw, sh, rough_r);

    let mut small_a = vec![0u8; sw * sh];
    let sx_to_full = bw as f32 / sw.max(1) as f32;
    let sy_to_full = bh as f32 / sh.max(1) as f32;
    for sy in 0..sh {
        let fy = (sy as f32 + 0.5) * sy_to_full;
        let iy = (fy as usize).min(bh.saturating_sub(1));
        let l = left_env[iy] - left_d[iy];
        let r = right_env[iy] + right_d[iy];
        let row = sy * sw;
        for sx in 0..sw {
            let fx = (sx as f32 + 0.5) * sx_to_full;
            let ix = (fx as usize).min(bw.saturating_sub(1));
            if fx >= l && fx <= r && fy >= (g_min_y - top_d[ix]) && fy <= (g_max_y + bot_d[ix]) {
                small_a[row + sx] = 255;
            }
        }
    }
    let drop_blur = box_blur_3pass(
        &small_a,
        sw,
        sh,
        ((small_unit * 0.08).round() as usize).max(1),
    );
    let dx = (unit_px * 0.04).round().max(1.0);
    let dy = (unit_px * 0.08).round().max(1.0);
    let base_tint = if dark {
        [34.0_f32, 33.0, 40.0]
    } else {
        [246.0_f32, 242.0, 234.0]
    };

    let mut out_pm = Pixmap::new(bw as u32, bh as u32).expect("valid note paper");
    let data = out_pm.data_mut();
    let full_to_sx = sw as f32 / bw.max(1) as f32;
    let full_to_sy = sh as f32 / bh.max(1) as f32;
    for y in 0..bh {
        let fy = y as f32 + 0.5;
        let l = left_env[y] - left_d[y];
        let r = right_env[y] + right_d[y];
        let gy = ((y as f32 * full_to_sy) as usize).min(sh.saturating_sub(1));
        let s_fy = (fy - dy) * full_to_sy;
        let s_y = s_fy.floor() as isize;
        let s_ty = (s_fy - s_y as f32).clamp(0.0, 1.0);
        let row_idx = y * bw;
        for x in 0..bw {
            let fx = x as f32 + 0.5;
            let t = g_min_y - top_d[x];
            let b = g_max_y + bot_d[x];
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

            let a = (p + (1.0 - p) * drop * 0.40).clamp(0.0, 1.0);
            if a <= 0.002 {
                continue;
            }
            let gx = ((x as f32 * full_to_sx) as usize).min(sw.saturating_sub(1));
            let rf = (rough[gy * sw + gx] as f32 / 255.0 - 0.5) * 2.0;
            let rim = (1.0 - (sd / 3.4).clamp(0.0, 1.0)).max(0.0);
            let tone = if dark {
                (0.96 + 0.03 * rf + 0.22 * rim).clamp(0.84, 1.28)
            } else {
                (0.988 + 0.024 * rf - 0.052 * rim).clamp(0.86, 1.08)
            };
            let idx = (row_idx + x) * 4;
            data[idx] = (p * tone * base_tint[0]).round().clamp(0.0, 255.0) as u8;
            data[idx + 1] = (p * tone * base_tint[1]).round().clamp(0.0, 255.0) as u8;
            data[idx + 2] = (p * tone * base_tint[2]).round().clamp(0.0, 255.0) as u8;
            data[idx + 3] = (a * 255.0).round() as u8;
        }
    }
    out_pm
}

#[allow(clippy::too_many_arguments)]
fn get_or_build_strip(
    renderer: &mut TemplateRenderer,
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    spec: &StripSpec,
    font: &str,
    bold: bool,
    italic: bool,
    dark: bool,
    is_romaji: bool,
    washi_rgb: [u8; 3],
    ink_opacity: f32,
    outline_w: f32,
    outline_rgb: [u8; 3],
) -> StripSprite {
    let out_w = if outline_w >= 0.2 {
        outline_w.clamp(0.2, 4.0)
    } else {
        0.0
    };
    let weight = if bold {
        Weight::SEMIBOLD
    } else {
        Weight::NORMAL
    };
    renderer.lru_clock = renderer.lru_clock.wrapping_add(1);
    let key = StripKey {
        text: spec.rows.join("\n"),
        font: font.to_owned(),
        px_q: (spec.font_px * 2.0).round() as u32,
        w_q: spec.strip_w.round() as u32,
        h_q: spec.strip_h.round() as u32,
        bold,
        italic,
        dark,
        is_romaji,
        is_note: spec.is_note,
        washi_rgb: if is_romaji && (dark || !spec.is_note) {
            rgb_arr_u32(washi_rgb)
        } else {
            0
        },
        op_x100: (ink_opacity.clamp(0.0, 1.0) * 100.0).round() as u8,
        outline_w_x10: (out_w * 10.0).round() as u8,
        outline_rgb: if out_w > 0.0 {
            rgb_arr_u32(outline_rgb)
        } else {
            0
        },
    };
    if let Some(hit) = renderer.paper_strips.get_mut(&key) {
        hit.last_used = renderer.lru_clock;
        return hit.clone();
    }

    // Render Torn Note at 2x SSAA so rotated small text and wavy edges stay razor-sharp.
    let ssaa = if spec.is_note { 2.0_f32 } else { 1.0_f32 };
    let out_pad = (out_w * ssaa).ceil();
    let edge_pad = if spec.is_note {
        SHADOW_PAD * ssaa + out_pad
    } else {
        4.0 + out_pad
    };
    let sw_f = spec.strip_w * ssaa;
    let sh_f = spec.strip_h * ssaa;
    let fpx = spec.font_px * ssaa;
    let pad_x = spec.pad_x * ssaa;
    let pad_y = spec.pad_y * ssaa;
    let line_h = spec.line_h * ssaa;
    const MAX_SPRITE_DIM: usize = 4096;
    const MAX_SPRITE_PIXELS: usize = 4 * 1024 * 1024;
    let bh = (sh_f.ceil() + edge_pad * 2.0 + 4.0).clamp(16.0, MAX_SPRITE_DIM as f32) as usize;
    let max_bw = (MAX_SPRITE_PIXELS / bh).clamp(16, MAX_SPRITE_DIM);
    let bw = (sw_f.ceil() + edge_pad * 2.0 + 4.0).clamp(16.0, max_bw as f32) as usize;
    let pad = (fpx * 0.25).ceil().max(4.0);

    let mut rendered = Vec::with_capacity(spec.rows.len());
    for line in &spec.rows {
        let (mask, mw, mh, _, _) =
            rasterize_text_mask(fs, sw, line, font, fpx, weight, italic, 1.0, 1.0, pad);
        if let Some(bb) = mask_ink_bbox(&mask, mw, mh) {
            rendered.push((mask, mw, bb));
        }
    }

    let mut pm = if spec.is_note {
        let small_unit = (sh_f * 0.45).clamp(24.0, NOTE_DETAIL);
        let sw_m = ((bw as f32 * small_unit / sh_f.max(1.0)).ceil() as usize).clamp(32, bw.max(32));
        let sh_m = ((bh as f32 * small_unit / sh_f.max(1.0)).ceil() as usize).clamp(16, bh.max(16));
        let row_cx = edge_pad + sw_f * 0.5;
        let row_pad_x = (pad_x * 0.90).max(fpx * 0.34);
        let row_pad_y = (pad_y * 0.85).max(fpx * 0.20);
        let mut row_boxes = Vec::with_capacity(rendered.len());
        for (ri, (_, _, bb)) in rendered.iter().enumerate() {
            let iw = (bb.2 - bb.0) as f32;
            let ih = (bb.3 - bb.1) as f32;
            let row_cy = edge_pad + pad_y + (ri as f32 + 0.5) * line_h;
            row_boxes.push((
                row_cx - iw * 0.5 - row_pad_x,
                row_cy - ih * 0.5 - row_pad_y,
                row_cx + iw * 0.5 + row_pad_x,
                row_cy + ih * 0.5 + row_pad_y,
            ));
        }
        synthesize_contoured_note(
            bw, bh, sw_m, sh_m, fpx, spec.seed, dark, &row_boxes, edge_pad,
        )
    } else {
        Pixmap::new(bw as u32, bh as u32).expect("valid clean text pixmap")
    };

    let ink_rgb = if spec.is_note {
        if dark {
            if is_romaji {
                mix_rgb(washi_rgb, [242, 238, 232], 0.58)
            } else {
                [244, 240, 234]
            }
        } else if is_romaji {
            [72, 62, 56]
        } else {
            [20, 19, 23]
        }
    } else if is_romaji {
        mix_rgb(washi_rgb, [248, 245, 240], 0.55)
    } else {
        [248, 245, 240]
    };
    let ink_mul = if spec.is_note {
        (0.78 + 0.22 * ink_opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    } else {
        (0.62 + 0.38 * ink_opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    };
    let data = pm.data_mut();
    for (ri, (mask, mw, bb)) in rendered.iter().enumerate() {
        let iw = bb.2 - bb.0;
        let ih = bb.3 - bb.1;
        let row_cx = edge_pad + sw_f * 0.5;
        let row_cy = edge_pad + pad_y + (ri as f32 + 0.5) * line_h;
        let dx0 = (row_cx - iw as f32 * 0.5).round() as isize;
        let dy0 = (row_cy - ih as f32 * 0.5).round() as isize;
        if !spec.is_note {
            paint_mask_into(
                data,
                bw,
                bh,
                mask,
                *mw,
                *bb,
                dx0 + 1,
                dy0 + 1,
                [0, 0, 0],
                0.78,
                1.0,
            );
        }
        if out_w > 0.0 {
            let rad = (out_w * ssaa).round().clamp(1.0, 8.0) as i32;
            let ring = dilate_mask(mask, *mw, mask.len() / (*mw).max(1), rad);
            let ring_bb = (
                bb.0.saturating_sub(rad as usize),
                bb.1.saturating_sub(rad as usize),
                (bb.2 + rad as usize).min(*mw),
                (bb.3 + rad as usize).min(mask.len() / (*mw).max(1)),
            );
            let rdx = dx0 - (bb.0 - ring_bb.0) as isize;
            let rdy = dy0 - (bb.1 - ring_bb.1) as isize;
            paint_mask_into(
                data,
                bw,
                bh,
                &ring,
                *mw,
                ring_bb,
                rdx,
                rdy,
                outline_rgb,
                1.0,
                1.0,
            );
        }
        paint_mask_into(
            data, bw, bh, mask, *mw, *bb, dx0, dy0, ink_rgb, ink_mul, 0.80,
        );
    }

    let sp = StripSprite {
        pixmap: Arc::new(pm),
        last_used: renderer.lru_clock,
    };
    if renderer.paper_strips.len() >= STRIP_CACHE_CAP
        && let Some(oldest) = renderer
            .paper_strips
            .iter()
            .min_by_key(|(_, v)| v.last_used)
            .map(|(k, _)| k.clone())
    {
        renderer.paper_strips.remove(&oldest);
    }
    renderer.paper_strips.insert(key, sp.clone());
    sp
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_paper_strip(
    renderer: &mut TemplateRenderer,
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    pixmap: &mut Pixmap,
    origin: (f32, f32),
    center: (f32, f32),
    spec: &StripSpec,
    cfg: &Config,
    album_palette: [[u8; 3]; 3],
    is_romaji: bool,
    pos_secs: f64,
    reveal_at: f64,
    gone: f64,
    eff_alpha: f32,
) {
    let setting_op = if is_romaji {
        cfg.romaji.opacity
    } else {
        cfg.translation.opacity
    };
    if setting_op <= 0.01 {
        return;
    }
    let dt = (pos_secs - reveal_at) as f32;
    if spec.is_note && dt < 0.0 && gone <= 0.0 {
        return;
    }
    let in_k = if spec.is_note {
        ease_out_cubic(clamp01(dt / 0.24))
    } else {
        ease_out_cubic(clamp01((dt + 0.05) / 0.24))
    };
    let out_k = if gone > 0.0 {
        clamp01(gone as f32 / 0.28)
    } else {
        0.0
    };
    if out_k >= 1.0 {
        return;
    }
    let alpha = (eff_alpha * in_k * (1.0 - out_k).powf(0.8)).clamp(0.0, 1.0);
    if alpha <= 0.004 {
        return;
    }
    let washi_rgb = if cfg.color == ColorMode::Custom {
        [cfg.text_color.r, cfg.text_color.g, cfg.text_color.b]
    } else {
        album_palette[0]
    };
    let bold = if is_romaji {
        cfg.romaji.bold
    } else {
        cfg.translation.bold
    };
    let italic = if is_romaji {
        cfg.romaji.italic
    } else {
        cfg.translation.italic
    };
    let (outline_w, outline_rgb) = if is_romaji {
        (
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
        )
    } else {
        (
            if cfg.translation.outline {
                cfg.translation.outline_width
            } else {
                0.0
            },
            [
                cfg.translation.outline_color.r,
                cfg.translation.outline_color.g,
                cfg.translation.outline_color.b,
            ],
        )
    };
    let sprite = get_or_build_strip(
        renderer,
        fs,
        sw,
        spec,
        &cfg.font,
        bold,
        italic,
        cfg.paper_dark,
        is_romaji,
        washi_rgb,
        setting_op,
        outline_w,
        outline_rgb,
    );
    let dy = (1.0 - in_k) * 6.0 + out_k * out_k * 8.0;
    let ssaa_inv = if spec.is_note { 0.5_f32 } else { 1.0_f32 };
    let sc = if spec.is_note {
        (1.0 + 0.05 * (1.0 - in_k)) * ssaa_inv
    } else {
        1.0
    };
    let hw = sprite.pixmap.width() as f32 * 0.5;
    let hh = sprite.pixmap.height() as f32 * 0.5;
    let tx = if spec.is_note {
        center.0 - origin.0
    } else {
        (center.0 - origin.0).round()
    };
    let ty = if spec.is_note {
        center.1 + dy - origin.1
    } else {
        (center.1 + dy - origin.1).round()
    };
    let tr = Transform::identity()
        .pre_translate(tx, ty)
        .pre_rotate(spec.angle_deg)
        .pre_scale(sc, sc)
        .pre_translate(-hw, -hh);
    let quality = if spec.is_note {
        FilterQuality::Bilinear
    } else {
        FilterQuality::Nearest
    };
    pixmap.draw_pixmap(
        0,
        0,
        (*sprite.pixmap).as_ref(),
        &PixmapPaint {
            opacity: alpha,
            quality,
            ..Default::default()
        },
        tr,
        None,
    );
}

pub(super) fn paper_is_note(cfg: &Config) -> bool {
    cfg.paper_translation_style == PaperTranslationStyle::Note
}
