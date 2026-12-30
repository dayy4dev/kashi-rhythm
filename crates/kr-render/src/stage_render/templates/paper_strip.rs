use std::sync::Arc;

use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::{clamp01, ease_out_cubic};
use kr_core::config::{ColorMode, Config, PaperTranslationStyle};
use kr_core::stage::edit_template::TemplatePlan;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

use super::super::helpers::rgb_arr_u32;
use super::bounds::SAFE_PAD;
use super::paper::{mask_ink_bbox, synthesize_torn_paper};
use super::raster::rasterize_text_mask;
use super::{STRIP_CACHE_CAP, StripKey, StripSprite, TemplateRenderer};
use crate::colors::mix_rgb;

const MAX_STRIP_ROWS: usize = 3;
const SHADOW_PAD: f32 = 10.0;
const NOTE_DETAIL: f32 = 64.0;

#[derive(Debug, Clone)]
pub(super) struct StripSpec {
    pub(super) rows: Vec<String>,
    pub(super) font_px: f32,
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
    italic: bool,
    max_text_w: f32,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in token.chars() {
        let mut cand = cur.clone();
        cand.push(ch);
        let w = renderer.measure_px_dyn(fs, sw, &cand, font, Weight::SEMIBOLD, italic, px);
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
fn wrap_strip_lines(
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    renderer: &mut TemplateRenderer,
    text: &str,
    font: &str,
    px: f32,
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
        let cw = renderer.measure_px_dyn(fs, sw, &cand, font, Weight::SEMIBOLD, italic, px);
        if cw <= max_text_w {
            cur = cand;
            continue;
        }
        if !cur.is_empty() {
            rows.push(cur);
            cur = String::new();
        }
        let ww = renderer.measure_px_dyn(fs, sw, word, font, Weight::SEMIBOLD, italic, px);
        if ww <= max_text_w {
            cur = word.to_owned();
        } else {
            let mut parts = split_long_token(fs, sw, renderer, word, font, px, italic, max_text_w);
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
            && renderer.measure_px_dyn(
                fs,
                sw,
                &format!("{tail}..."),
                font,
                Weight::SEMIBOLD,
                italic,
                px,
            ) > max_text_w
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
    italic: bool,
    max_strip_w: f32,
    pad_x: f32,
    pad_y: f32,
    angle_deg: f32,
    is_note: bool,
    seed: u64,
) -> Option<StripSpec> {
    let min_w = (font_px * 3.0 + pad_x * 2.0).max(56.0);
    let clamped_max = max_strip_w.max(min_w);
    let max_text_w = (clamped_max - pad_x * 2.0).max(24.0);
    let rows = wrap_strip_lines(fs, sw, renderer, text, font, font_px, italic, max_text_w);
    if rows.is_empty() {
        return None;
    }
    let widest = rows
        .iter()
        .map(|r| renderer.measure_px_dyn(fs, sw, r, font, Weight::SEMIBOLD, italic, font_px))
        .fold(0.0_f32, f32::max);
    let strip_w = (widest + pad_x * 2.0).min(clamped_max).max(min_w);
    let line_h = (font_px * 1.28).ceil();
    let strip_h = pad_y * 2.0 + rows.len() as f32 * line_h;
    let eff_angle = if is_note { angle_deg } else { 0.0 };
    let (rot_hw, rot_hh) = rotated_half_extents(strip_w, strip_h, eff_angle, is_note);
    Some(StripSpec {
        rows,
        font_px,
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
fn paint_mask_into(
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

#[allow(clippy::too_many_arguments)]
fn get_or_build_strip(
    renderer: &mut TemplateRenderer,
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    spec: &StripSpec,
    font: &str,
    italic: bool,
    dark: bool,
    is_romaji: bool,
    washi_rgb: [u8; 3],
    ink_opacity: f32,
) -> StripSprite {
    renderer.lru_clock = renderer.lru_clock.wrapping_add(1);
    let key = StripKey {
        text: spec.rows.join("\n"),
        font: font.to_owned(),
        px_q: (spec.font_px * 2.0).round() as u32,
        w_q: spec.strip_w.round() as u32,
        h_q: spec.strip_h.round() as u32,
        italic,
        dark,
        is_romaji,
        is_note: spec.is_note,
        washi_rgb: rgb_arr_u32(washi_rgb),
        op_x100: (ink_opacity.clamp(0.0, 1.0) * 100.0).round() as u8,
    };
    if let Some(hit) = renderer.paper_strips.get_mut(&key) {
        hit.last_used = renderer.lru_clock;
        return hit.clone();
    }

    let edge_pad = if spec.is_note { SHADOW_PAD } else { 4.0 };
    let bw = (spec.strip_w.ceil() + edge_pad * 2.0 + 2.0).max(8.0) as usize;
    let bh = (spec.strip_h.ceil() + edge_pad * 2.0 + 2.0).max(8.0) as usize;
    let pad = (spec.font_px * 0.25).ceil().max(4.0);

    let mut rendered = Vec::with_capacity(spec.rows.len());
    for line in &spec.rows {
        let (mask, mw, mh, _, _) = rasterize_text_mask(
            fs,
            sw,
            line,
            font,
            spec.font_px,
            Weight::SEMIBOLD,
            italic,
            1.0,
            1.0,
            pad,
        );
        if let Some(bb) = mask_ink_bbox(&mask, mw, mh) {
            rendered.push((mask, mw, bb));
        }
    }

    let mut pm = if spec.is_note {
        let mut union = vec![0u8; bw * bh];
        let small_unit = (spec.strip_h * 0.82).clamp(28.0, NOTE_DETAIL);
        let sw_m = ((bw as f32 * small_unit / spec.strip_h.max(1.0)).ceil() as usize)
            .clamp(32, bw.max(32));
        let sh_m = ((bh as f32 * small_unit / spec.strip_h.max(1.0)).ceil() as usize)
            .clamp(16, bh.max(16));
        let pad_x_px = ((0.125 * small_unit) * bw as f32 / sw_m as f32).ceil() as usize;
        let pad_y_px = ((0.105 * small_unit) * bh as f32 / sh_m as f32).ceil() as usize;
        let x0 = (edge_pad as usize + pad_x_px.min(10)).min(bw / 2);
        let x1 = ((edge_pad + spec.strip_w).ceil() as usize)
            .saturating_sub(pad_x_px.min(10))
            .clamp(x0 + 1, bw);
        let y0 = (edge_pad as usize + pad_y_px.min(8)).min(bh / 2);
        let y1 = ((edge_pad + spec.strip_h).ceil() as usize)
            .saturating_sub(pad_y_px.min(8))
            .clamp(y0 + 1, bh);
        for y in y0..y1 {
            let row = y * bw;
            for x in x0..x1 {
                union[row + x] = 255;
            }
        }
        let (note_pm, _) =
            synthesize_torn_paper(&union, bw, bh, sw_m, sh_m, small_unit, spec.seed, dark);
        note_pm
    } else {
        Pixmap::new(bw as u32, bh as u32).expect("valid clean text pixmap")
    };

    let ink_rgb = if spec.is_note {
        if dark {
            if is_romaji {
                mix_rgb(washi_rgb, [242, 238, 232], 0.58)
            } else {
                [242, 238, 232]
            }
        } else if is_romaji {
            [84, 72, 66]
        } else {
            [24, 23, 27]
        }
    } else if is_romaji {
        mix_rgb(washi_rgb, [248, 245, 240], 0.55)
    } else {
        [248, 245, 240]
    };
    let ink_mul = if spec.is_note {
        (0.42 + 0.58 * ink_opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    } else {
        (0.50 + 0.50 * ink_opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    };
    let data = pm.data_mut();
    for (ri, (mask, mw, bb)) in rendered.iter().enumerate() {
        let iw = bb.2 - bb.0;
        let ih = bb.3 - bb.1;
        let row_cx = edge_pad + spec.strip_w * 0.5;
        let row_cy = edge_pad + spec.pad_y + (ri as f32 + 0.5) * spec.line_h;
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
                0.68,
                1.0,
            );
        }
        paint_mask_into(
            data, bw, bh, mask, *mw, *bb, dx0, dy0, ink_rgb, ink_mul, 0.86,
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
    let italic = if is_romaji {
        cfg.romaji.italic
    } else {
        cfg.translation.italic
    };
    let sprite = get_or_build_strip(
        renderer,
        fs,
        sw,
        spec,
        &cfg.font,
        italic,
        cfg.paper_dark,
        is_romaji,
        washi_rgb,
        setting_op,
    );
    let dy = (1.0 - in_k) * 6.0 + out_k * out_k * 8.0;
    let sc = if spec.is_note {
        1.0 + 0.05 * (1.0 - in_k)
    } else {
        1.0
    };
    let hw = sprite.pixmap.width() as f32 * 0.5;
    let hh = sprite.pixmap.height() as f32 * 0.5;
    let tr = Transform::identity()
        .pre_translate(center.0 - origin.0, center.1 + dy - origin.1)
        .pre_rotate(spec.angle_deg)
        .pre_scale(sc, sc)
        .pre_translate(-hw, -hh);
    let quality = if spec.angle_deg.abs() < 0.01 {
        FilterQuality::Nearest
    } else {
        FilterQuality::Bilinear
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
