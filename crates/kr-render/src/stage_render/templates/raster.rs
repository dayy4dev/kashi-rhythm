use std::sync::Arc;

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, SwashCache, SwashContent, Weight,
};
use kr_core::stage::{RectF, StageEntry};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

use super::super::StageRenderInput;
use super::super::helpers::{compute_toast_rect, draw_toast, rgb_arr_u32};
use super::{SPRITE_CACHE_CAP, TemplateRenderer, TplSprite, TplSpriteKey};
use crate::LayerFrame;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_interlude_only(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    input: &mut StageRenderInput<'_>,
    cur: &StageEntry,
    cols: [[u8; 3]; 3],
    s: f32,
    toast_on: bool,
) -> Option<LayerFrame> {
    let sw = input.screen_w.max(1) as f32;
    let sh = input.screen_h.max(1) as f32;
    let pad = 72.0 * s.max(0.5);
    let mut u = RectF::new(cur.place.ax - pad, cur.place.cy - pad, pad * 2.0, pad * 2.0);
    let toast_rect = toast_on.then(|| {
        compute_toast_rect(
            font_system,
            &input.stage.toast_text,
            input.cfg,
            input.cfg.scale * input.scale_factor,
            sw,
            input.card_rect,
        )
    });
    if let Some(tr) = toast_rect {
        u = u.union(tr.adjusted(-6.0, -6.0, 6.0, 6.0));
    }
    let x0 = u.x.floor().max(0.0) as i32;
    let y0 = u.y.floor().max(0.0) as i32;
    let x1 = u.right().ceil().min(sw) as i32;
    let y1 = u.bottom().ceil().min(sh) as i32;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let mut pixmap = Pixmap::new((x1 - x0) as u32, (y1 - y0) as u32)?;
    let origin = (x0 as f32, y0 as f32);
    if let Some(line) = input.lines.get(cur.idx) {
        super::super::interlude::draw_interlude(
            &mut pixmap,
            Transform::from_translate(cur.place.ax - origin.0, cur.place.cy - origin.1),
            input.cfg.interlude_style,
            cur.place.align,
            input.lines,
            cur.idx,
            line,
            cols,
            input.now_secs,
            input.pos_secs,
            input.stage.track_duration_secs,
            input.stage.beat_pulse(input.now_secs),
            s.max(0.55),
            input.overlay_alpha,
        );
    }
    if let Some(tr) = toast_rect {
        draw_toast(
            font_system,
            swash_cache,
            &mut pixmap,
            origin,
            &input.stage.toast_text,
            tr,
            input.cfg,
            input.cfg.scale * input.scale_factor,
        );
    }
    let mut bgra = pixmap.take();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Some(LayerFrame {
        x: x0,
        y: y0,
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
        bgra_premul: bgra,
        global_alpha: 255,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn rasterize_text_mask(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    text: &str,
    family: &'static str,
    px: f32,
    weight: Weight,
    italic: bool,
    tracking: f32,
    stretch_x: f32,
    pad: f32,
) -> (Vec<u8>, usize, usize, f32, f32) {
    let mut buf = Buffer::new(font_system, Metrics::new(px, px * 1.25));
    buf.set_size(None, None);
    let attrs = Attrs::new()
        .family(Family::Name(family))
        .weight(weight)
        .style(if italic { Style::Italic } else { Style::Normal });
    buf.set_text(text, &attrs, Shaping::Advanced, None);
    buf.shape_until_scroll(font_system, false);

    let mut raw_w = 0.0_f32;
    let mut glyph_count = 0usize;
    if let Some(run) = buf.layout_runs().next() {
        raw_w = run.line_w;
        glyph_count = run.glyphs.len();
    }
    let step_extra = if tracking > 1.0 && glyph_count > 1 {
        (tracking - 1.0) * px * 0.45
    } else {
        0.0
    };
    let text_w = ((raw_w + step_extra * glyph_count.saturating_sub(1) as f32) * stretch_x).max(2.0);
    let ascent = px * 0.86;
    const MAX_SPRITE_DIM: usize = 4096;
    const MAX_SPRITE_PIXELS: usize = 4 * 1024 * 1024;
    let bh = ((px * 1.30).ceil() + pad * 2.0 + 6.0).clamp(1.0, MAX_SPRITE_DIM as f32) as usize;
    let max_bw = (MAX_SPRITE_PIXELS / bh).clamp(1, MAX_SPRITE_DIM);
    let bw = (text_w.ceil() + pad * 2.0 + 6.0).clamp(1.0, max_bw as f32) as usize;
    let mut mask = vec![0u8; bw * bh];

    if let Some(run) = buf.layout_runs().next() {
        let line_y = run.line_y;
        for (gi, glyph) in run.glyphs.iter().enumerate() {
            let physical = glyph.physical((0.0, 0.0), 1.0);
            let Some(img) = swash_cache.get_image(font_system, physical.cache_key) else {
                continue;
            };
            if img.content != SwashContent::Mask && img.content != SwashContent::SubpixelMask {
                continue;
            }
            let base_gx = (physical.x as f32 + step_extra * gi as f32) * stretch_x;
            let gx0 = pad.round() as i32
                + base_gx.round() as i32
                + (img.placement.left as f32 * stretch_x).round() as i32;
            let gy0 = (pad + ascent - line_y).round() as i32 + line_y.round() as i32 + physical.y
                - img.placement.top;
            let iw = img.placement.width as usize;
            let ih = img.placement.height as usize;
            let out_iw = ((iw as f32 * stretch_x).round() as usize).max(1);
            for py in 0..ih {
                let dy = gy0 + py as i32;
                if dy < 0 || dy >= bh as i32 {
                    continue;
                }
                for ox in 0..out_iw {
                    let dx = gx0 + ox as i32;
                    if dx < 0 || dx >= bw as i32 {
                        continue;
                    }
                    let sf = (ox as f32 + 0.5) / stretch_x - 0.5;
                    let s0 = sf.floor().max(0.0) as usize;
                    let s1 = (s0 + 1).min(iw.saturating_sub(1));
                    let frac = (sf - s0 as f32).clamp(0.0, 1.0);
                    let sample = |sx: usize| -> f32 {
                        let sx = sx.min(iw.saturating_sub(1));
                        if img.content == SwashContent::Mask {
                            img.data[py * iw + sx] as f32
                        } else {
                            let base = (py * iw + sx) * 4;
                            (img.data[base] as u32
                                + img.data[base + 1] as u32
                                + img.data[base + 2] as u32) as f32
                                / 3.0
                        }
                    };
                    let cov = (sample(s0) * (1.0 - frac) + sample(s1) * frac)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    let idx = dy as usize * bw + dx as usize;
                    if cov > mask[idx] {
                        mask[idx] = cov;
                    }
                }
            }
        }
    }

    (mask, bw, bh, ascent, text_w)
}

pub(super) fn draw_tpl_sprite(
    pixmap: &mut Pixmap,
    sprite: &TplSprite,
    transform: Transform,
    alpha: f32,
) {
    draw_tpl_sprite_q(pixmap, sprite, transform, alpha, FilterQuality::Bilinear);
}

pub(super) fn draw_tpl_sprite_q(
    pixmap: &mut Pixmap,
    sprite: &TplSprite,
    transform: Transform,
    alpha: f32,
    fallback_quality: FilterQuality,
) {
    let op = alpha.clamp(0.0, 1.0);
    if op <= 0.004 {
        return;
    }
    let final_t = transform.pre_translate(-sprite.pad, -sprite.ascent - sprite.pad);
    // Snap near-1:1 unrotated text onto integer pixels to avoid resampling softness.
    let axis_aligned_1to1 = final_t.kx.abs() < 0.002
        && final_t.ky.abs() < 0.002
        && (final_t.sx - 1.0).abs() < 0.008
        && (final_t.sy - 1.0).abs() < 0.008;
    let (draw_t, quality) = if axis_aligned_1to1 {
        (
            Transform::from_translate(final_t.tx.round(), final_t.ty.round()),
            FilterQuality::Nearest,
        )
    } else {
        (final_t, fallback_quality)
    };
    let paint = PixmapPaint {
        opacity: op,
        quality,
        ..Default::default()
    };
    pixmap.draw_pixmap(0, 0, (*sprite.pixmap).as_ref(), &paint, draw_t, None);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn get_or_build_tpl_sprite(
    renderer: &mut TemplateRenderer,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    text: &str,
    family: &'static str,
    px: f32,
    weight: Weight,
    italic: bool,
    tracking: f32,
    stretch_x: f32,
    fill_rgb: [u8; 3],
    grad: Option<[[u8; 3]; 3]>,
    upright: bool,
    shadow_alpha: f32,
    outline_w: f32,
    outline_rgb: [u8; 3],
) -> TplSprite {
    renderer.lru_clock = renderer.lru_clock.wrapping_add(1);
    let px_q = px.clamp(8.0, 320.0).round() as u32;
    let out_w = if outline_w >= 0.2 {
        outline_w.clamp(0.2, 6.0)
    } else {
        0.0
    };
    let key = TplSpriteKey {
        text: text.to_owned(),
        family,
        px_q,
        weight: weight.0,
        italic,
        tracking_x100: (tracking * 100.0).round() as u16,
        stretch_x100: (stretch_x * 100.0).round() as u16,
        fill_u32: rgb_arr_u32(fill_rgb),
        grad_a: grad.map_or(0, |p| rgb_arr_u32(p[0])),
        grad_b: grad.map_or(0, |p| rgb_arr_u32(p[1])),
        grad_c: grad.map_or(0, |p| rgb_arr_u32(p[2])),
        use_grad: grad.is_some(),
        upright,
        shadow_alpha_x100: (shadow_alpha.clamp(0.0, 1.0) * 100.0).round() as u8,
        outline_w_x10: (out_w * 10.0).round() as u8,
        outline_u32: if out_w > 0.0 {
            rgb_arr_u32(outline_rgb)
        } else {
            0
        },
    };
    if let Some(hit) = renderer.sprites.get_mut(&key) {
        hit.last_used = renderer.lru_clock;
        return hit.clone();
    }

    let rpx = px_q as f32;
    let cap_h =
        (rpx * renderer.cap_ratio(font_system, swash_cache, family, weight, italic)).max(6.0);
    let pad = (rpx * 0.08 + 8.0 + out_w.ceil()).ceil().clamp(10.0, 28.0);
    let (mask, bw, bh, ascent, text_w) = rasterize_text_mask(
        font_system,
        swash_cache,
        text,
        family,
        rpx,
        weight,
        italic,
        tracking,
        stretch_x,
        pad,
    );
    let mut rgba = vec![0u8; bw * bh * 4];
    if shadow_alpha > 0.01 {
        let blur_r = ((rpx * 0.045).round() as usize).clamp(2, 6);
        let sh = super::super::helpers::box_blur_3pass(&mask, bw, bh, blur_r);
        let dy = (rpx * 0.03).round() as i32;
        super::super::helpers::composite_mask_rgba(
            &mut rgba,
            bw,
            bh,
            &sh,
            0,
            dy,
            [0, 0, 0],
            shadow_alpha,
        );
    }
    if out_w > 0.0 {
        // Bake outline once into the cached sprite so per-frame draw cost stays flat.
        let rad = (out_w * (rpx / 64.0).clamp(0.65, 2.2))
            .round()
            .clamp(1.0, 8.0) as i32;
        let ring = super::super::helpers::dilate_mask(&mask, bw, bh, rad);
        super::super::helpers::composite_mask_rgba(
            &mut rgba,
            bw,
            bh,
            &ring,
            0,
            0,
            outline_rgb,
            1.0,
        );
    }
    if let Some(pal) = grad {
        let stops = build_editorial_gradient_ramp(pal);
        let (ix0, iy0, ix1, iy1) = mask_ink_bounds(&mask, bw, bh);
        let span_x = (ix1 - ix0).max(1) as f32;
        let span_y = (iy1 - iy0).max(1) as f32;
        for y in 0..bh {
            let ny = ((y as f32 - iy0 as f32) / span_y).clamp(0.0, 1.0);
            for x in 0..bw {
                let ma = mask[y * bw + x];
                if ma == 0 {
                    continue;
                }
                let nx = ((x as f32 - ix0 as f32) / span_x).clamp(0.0, 1.0);
                // Keep studio light flowing top-to-bottom on screen even for -90° upright pillars.
                let raw_t = if upright {
                    0.78 * (1.0 - nx) + 0.22 * ny
                } else {
                    0.78 * ny + 0.22 * nx
                };
                let t = (raw_t * raw_t * (3.0 - 2.0 * raw_t)).clamp(0.0, 1.0);
                let base_col = super::super::sprite::sample_ramp(&stops, t);
                let dither = (((x.wrapping_mul(19).wrapping_add(y.wrapping_mul(37))) & 3) as f32
                    - 1.5)
                    * 0.35;
                let a = ma as f32 / 255.0;
                let inv = 1.0 - a;
                let idx = (y * bw + x) * 4;
                rgba[idx] = ((base_col[0] as f32 + dither).clamp(0.0, 255.0) * a
                    + rgba[idx] as f32 * inv)
                    .round() as u8;
                rgba[idx + 1] = ((base_col[1] as f32 + dither).clamp(0.0, 255.0) * a
                    + rgba[idx + 1] as f32 * inv)
                    .round() as u8;
                rgba[idx + 2] = ((base_col[2] as f32 + dither).clamp(0.0, 255.0) * a
                    + rgba[idx + 2] as f32 * inv)
                    .round() as u8;
                rgba[idx + 3] = (255.0 * a + rgba[idx + 3] as f32 * inv).round() as u8;
            }
        }
    } else {
        super::super::helpers::composite_mask_rgba(&mut rgba, bw, bh, &mask, 0, 0, fill_rgb, 1.0);
    }

    let pixmap = tiny_skia::IntSize::from_wh(bw as u32, bh as u32)
        .and_then(|size| Pixmap::from_vec(rgba, size))
        .unwrap_or_else(|| Pixmap::new(1, 1).expect("1x1 fallback pixmap"));
    let sp = TplSprite {
        pixmap: Arc::new(pixmap),
        pad,
        cap_h,
        ascent,
        text_w,
        last_used: renderer.lru_clock,
    };
    if renderer.sprites.len() >= SPRITE_CACHE_CAP
        && let Some(oldest) = renderer
            .sprites
            .iter()
            .min_by_key(|(_, v)| v.last_used)
            .map(|(k, _)| k.clone())
    {
        renderer.sprites.remove(&oldest);
    }
    renderer.sprites.insert(key, sp.clone());
    sp
}

fn mask_ink_bounds(mask: &[u8], bw: usize, bh: usize) -> (usize, usize, usize, usize) {
    let mut min_x = bw;
    let mut max_x = 0usize;
    let mut min_y = bh;
    let mut max_y = 0usize;
    for y in 0..bh {
        let row = y * bw;
        for x in 0..bw {
            if mask[row + x] > 12 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x >= max_x || min_y >= max_y {
        (0, 0, bw.max(1), bh.max(1))
    } else {
        (min_x, min_y, max_x, max_y)
    }
}

fn signed_hue_delta(from_deg: f64, to_deg: f64) -> f64 {
    let mut d = (to_deg - from_deg).rem_euclid(360.0);
    if d > 180.0 {
        d -= 360.0;
    }
    d
}

// Cohesive satin tonal gradient derived from the primary album hue with clamped analogous drift.
fn build_editorial_gradient_ramp(pal: [[u8; 3]; 3]) -> Vec<(f32, [u8; 3])> {
    let [l0, c0, h0] = crate::colors::rgb_to_lch(pal[0]);
    if c0 < 0.035 {
        return vec![
            (0.0, crate::colors::lch_to_rgb(0.96, 0.004, 240.0)),
            (0.48, crate::colors::lch_to_rgb(0.86, 0.009, 238.0)),
            (1.0, crate::colors::lch_to_rgb(0.74, 0.013, 235.0)),
        ];
    }
    let h2 = crate::colors::rgb_to_lch(pal[2])[2];
    let dh = signed_hue_delta(h0, h2).clamp(-20.0, 20.0);
    let mid_l = l0.clamp(0.66, 0.79);
    let mid_c = (c0 * 1.12).clamp(0.09, 0.165);
    let top_l = (mid_l + 0.15).min(0.95);
    let top_c = (mid_c * 0.42).clamp(0.028, 0.075);
    let bot_l = (mid_l - 0.14).max(0.52);
    let bot_c = (mid_c * 0.96).clamp(0.08, 0.155);
    let h_top = (h0 - dh * 0.35).rem_euclid(360.0);
    let h_bot = (h0 + dh * 0.65).rem_euclid(360.0);

    let top = crate::colors::lch_to_rgb(top_l, top_c, h_top);
    let mid = crate::colors::lch_to_rgb(mid_l, mid_c, h0);
    let bot = crate::colors::lch_to_rgb(bot_l, bot_c, h_bot);
    crate::colors::palette_ramp([top, mid, bot], 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editorial_gradient_clamps_rainbow_hue_spread() {
        // Cupid-style coral pink + cream + sky blue must stay in an analogous rose family.
        let pal = [[240, 140, 165], [248, 224, 198], [130, 196, 240]];
        let stops = build_editorial_gradient_ramp(pal);
        let h_top = crate::colors::rgb_to_lch(stops.first().unwrap().1)[2];
        let h_bot = crate::colors::rgb_to_lch(stops.last().unwrap().1)[2];
        let spread = signed_hue_delta(h_top, h_bot).abs();
        assert!(spread <= 24.0, "unexpected rainbow hue spread: {spread:.1}");
        let l_top = crate::colors::rgb_to_lch(stops.first().unwrap().1)[0];
        let l_bot = crate::colors::rgb_to_lch(stops.last().unwrap().1)[0];
        assert!(l_top > l_bot + 0.18, "top={l_top:.2} bot={l_bot:.2}");
    }
}
