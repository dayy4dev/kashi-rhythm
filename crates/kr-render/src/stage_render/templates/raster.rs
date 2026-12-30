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
    let bw = (text_w.ceil() + pad * 2.0 + 6.0) as usize;
    let bh = ((px * 1.30).ceil() + pad * 2.0 + 6.0) as usize;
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
        (final_t, FilterQuality::Bicubic)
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
    shadow_alpha: f32,
) -> TplSprite {
    renderer.lru_clock = renderer.lru_clock.wrapping_add(1);
    let px_q = px.clamp(8.0, 320.0).round() as u32;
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
        shadow_alpha_x100: (shadow_alpha.clamp(0.0, 1.0) * 100.0).round() as u8,
    };
    if let Some(hit) = renderer.sprites.get_mut(&key) {
        hit.last_used = renderer.lru_clock;
        return hit.clone();
    }

    let rpx = px_q as f32;
    let cap_h =
        (rpx * renderer.cap_ratio(font_system, swash_cache, family, weight, italic)).max(6.0);
    let pad = (rpx * 0.22 + 8.0).ceil().clamp(10.0, 32.0);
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
    if let Some(pal) = grad {
        let stops = crate::colors::palette_ramp(pal, 5);
        let inv_w = 1.0 / text_w.max(1.0);
        for y in 0..bh {
            for x in 0..bw {
                let ma = mask[y * bw + x];
                if ma == 0 {
                    continue;
                }
                let t = ((x as f32 - pad) * inv_w).clamp(0.0, 1.0);
                let col = super::super::sprite::sample_ramp(&stops, t);
                let a = ma as f32 / 255.0;
                let inv = 1.0 - a;
                let idx = (y * bw + x) * 4;
                rgba[idx] = (col[0] as f32 * a + rgba[idx] as f32 * inv).round() as u8;
                rgba[idx + 1] = (col[1] as f32 * a + rgba[idx + 1] as f32 * inv).round() as u8;
                rgba[idx + 2] = (col[2] as f32 * a + rgba[idx + 2] as f32 * inv).round() as u8;
                rgba[idx + 3] = (255.0 * a + rgba[idx + 3] as f32 * inv).round() as u8;
            }
        }
    } else {
        super::super::helpers::composite_mask_rgba(&mut rgba, bw, bh, &mask, 0, 0, fill_rgb, 1.0);
    }

    let pixmap = Pixmap::from_vec(
        rgba,
        tiny_skia::IntSize::from_wh(bw as u32, bh as u32).expect("valid template sprite"),
    )
    .expect("valid template pixmap");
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
