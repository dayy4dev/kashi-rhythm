use std::sync::Arc;

use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::{clamp01, ease_out_cubic};
use kr_core::config::{ColorMode, Config};
use tiny_skia::{FillRule, FilterQuality, Paint, Pixmap, PixmapPaint, Stroke, Transform};

use super::super::helpers::{rgb_arr_u32, round_rect_path};
use super::bounds::SAFE_PAD;
use super::paper::mask_ink_bbox;
use super::raster::rasterize_text_mask;
use super::{STRIP_CACHE_CAP, StripKey, StripSprite, TemplateRenderer};
use crate::colors::mix_rgb;

const MAX_STRIP_ROWS: usize = 3;
const SHADOW_DX: f32 = 2.0;
const SHADOW_DY: f32 = 3.0;
const SHADOW_PAD: f32 = 4.0;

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
}

fn rotated_half_extents(w: f32, h: f32, angle_deg: f32) -> (f32, f32) {
    let rad = angle_deg.to_radians();
    let c = rad.cos().abs();
    let s = rad.sin().abs();
    (
        (w * c + h * s) * 0.5 + SHADOW_PAD,
        (w * s + h * c) * 0.5 + SHADOW_PAD,
    )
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
    let (rot_hw, rot_hh) = rotated_half_extents(strip_w, strip_h, angle_deg);
    Some(StripSpec {
        rows,
        font_px,
        pad_y,
        line_h,
        strip_w,
        strip_h,
        angle_deg,
        rot_hw,
        rot_hh,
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
        washi_rgb: rgb_arr_u32(washi_rgb),
        op_x100: (ink_opacity.clamp(0.0, 1.0) * 100.0).round() as u8,
    };
    if let Some(hit) = renderer.paper_strips.get_mut(&key) {
        hit.last_used = renderer.lru_clock;
        return hit.clone();
    }

    let bw = (spec.strip_w.ceil() + SHADOW_PAD * 2.0 + 2.0).max(8.0) as u32;
    let bh = (spec.strip_h.ceil() + SHADOW_PAD * 2.0 + 2.0).max(8.0) as u32;
    let mut pm = Pixmap::new(bw, bh).expect("valid strip pixmap");
    let sx = SHADOW_PAD;
    let sy = SHADOW_PAD;
    let corner = 2.5_f32;

    if let Some(shadow_path) = round_rect_path(
        sx + SHADOW_DX,
        sy + SHADOW_DY,
        spec.strip_w,
        spec.strip_h,
        corner,
    ) {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(0, 0, 0, if dark { 88 } else { 68 });
        pm.fill_path(
            &shadow_path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    if let Some(card_path) = round_rect_path(sx, sy, spec.strip_w, spec.strip_h, corner) {
        let mut fill = Paint {
            anti_alias: true,
            ..Default::default()
        };
        if dark {
            fill.set_color_rgba8(36, 35, 42, 240);
        } else {
            fill.set_color_rgba8(245, 241, 233, 244);
        }
        pm.fill_path(
            &card_path,
            &fill,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
        let mut border = Paint {
            anti_alias: true,
            ..Default::default()
        };
        if dark {
            border.set_color_rgba8(255, 255, 255, 48);
        } else {
            border.set_color_rgba8(208, 198, 184, 158);
        }
        pm.stroke_path(
            &card_path,
            &border,
            &Stroke {
                width: 1.0,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }

    let ink_rgb = if dark {
        if is_romaji {
            mix_rgb(washi_rgb, [242, 238, 232], 0.58)
        } else {
            [242, 238, 232]
        }
    } else if is_romaji {
        [84, 72, 66]
    } else {
        [26, 25, 29]
    };
    let ink_mul = (0.42 + 0.58 * ink_opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let pad = (spec.font_px * 0.25).ceil().max(4.0);
    let pm_w = pm.width() as usize;
    let pm_h = pm.height() as usize;
    let data = pm.data_mut();

    for (ri, line) in spec.rows.iter().enumerate() {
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
        let Some((min_x, min_y, max_x, max_y)) = mask_ink_bbox(&mask, mw, mh) else {
            continue;
        };
        let iw = max_x - min_x;
        let ih = max_y - min_y;
        let row_cx = sx + spec.strip_w * 0.5;
        let row_cy = sy + spec.pad_y + (ri as f32 + 0.5) * spec.line_h;
        let dst_x0 = (row_cx - iw as f32 * 0.5).round() as isize;
        let dst_y0 = (row_cy - ih as f32 * 0.5).round() as isize;
        for ly in 0..ih {
            let py = dst_y0 + ly as isize;
            if py < 0 || py >= pm_h as isize {
                continue;
            }
            for lx in 0..iw {
                let px = dst_x0 + lx as isize;
                if px < 0 || px >= pm_w as isize {
                    continue;
                }
                let raw_a = mask[(min_y + ly) * mw + (min_x + lx)];
                if raw_a == 0 {
                    continue;
                }
                let a = ((raw_a as f32 / 255.0).powf(0.88) * ink_mul).clamp(0.0, 1.0);
                let inv = 1.0 - a;
                let idx = (py as usize * pm_w + px as usize) * 4;
                data[idx] = (ink_rgb[0] as f32 * a + data[idx] as f32 * inv).round() as u8;
                data[idx + 1] = (ink_rgb[1] as f32 * a + data[idx + 1] as f32 * inv).round() as u8;
                data[idx + 2] = (ink_rgb[2] as f32 * a + data[idx + 2] as f32 * inv).round() as u8;
                data[idx + 3] = (255.0 * a + data[idx + 3] as f32 * inv).round() as u8;
            }
        }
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
    age: f32,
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
    let in_k = ease_out_cubic(clamp01((age + 0.05) / 0.24));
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
    let dy = (1.0 - in_k) * 4.0 + out_k * out_k * 8.0;
    let hw = sprite.pixmap.width() as f32 * 0.5;
    let hh = sprite.pixmap.height() as f32 * 0.5;
    let tr = Transform::identity()
        .pre_translate(center.0 - origin.0, center.1 + dy - origin.1)
        .pre_rotate(spec.angle_deg)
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
