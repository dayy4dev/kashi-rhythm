use std::sync::Arc;

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, SwashCache, SwashContent, Weight,
};
use kr_core::config::Config;
use kr_core::stage::EntryTransform;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

use super::CachedSprite;
use super::helpers::{box_blur_3pass, composite_mask_rgba, dilate_mask};
use crate::colors::{NEUTRAL_PALETTE, mix_rgb, palette_ramp};

pub(crate) fn entry_matrix(
    origin: (f32, f32),
    tr: EntryTransform,
    block_w: f32,
    tilt_strength: f32,
) -> Transform {
    let mut t = Transform::identity().pre_translate(tr.x - origin.0, tr.y - origin.1);
    let strength = tilt_strength.clamp(0.0, 2.0);
    if tr.tilt_deg.abs() > 0.1 && strength > 0.01 {
        let ang = tr.tilt_deg.abs().to_radians();
        let sin_a = ang.sin();
        let w_norm = (320.0 / block_w.max(180.0)).clamp(0.7, 1.15);
        let sx = (1.0 - (1.0 - ang.cos()) * strength).clamp(0.68, 1.0);
        let kx = (sin_a * 0.16 * strength).copysign(tr.tilt_deg);
        let ky = (sin_a * 0.09 * strength * w_norm).copysign(tr.tilt_deg);
        t = t.pre_concat(Transform::from_row(sx, ky, kx, 1.0, 0.0, 0.0));
    }
    t.pre_rotate(tr.rot_deg)
        .pre_scale(tr.mul * tr.scale_k, tr.mul * tr.scale_k)
}

pub(crate) fn blit_sprite(
    pixmap: &mut Pixmap,
    sprite: &CachedSprite,
    transform: Transform,
    alpha: f32,
) {
    let op = alpha.clamp(0.0, 1.0);
    if op <= 0.004 {
        return;
    }
    let paint = PixmapPaint {
        opacity: op,
        quality: FilterQuality::Bilinear,
        ..Default::default()
    };
    pixmap.draw_pixmap(
        0,
        0,
        (*sprite.pixmap).as_ref(),
        &paint,
        transform
            .pre_scale(sprite.inv_scale, sprite.inv_scale)
            .pre_translate(-sprite.pad, -sprite.ascent - sprite.pad),
        None,
    );
}

pub(crate) fn blit_sprite_shimmer(
    pixmap: &mut Pixmap,
    sprite: &CachedSprite,
    transform: Transform,
    alpha: f32,
    shimmer: f32,
) {
    let op = alpha.clamp(0.0, 1.0);
    if op <= 0.004 || !(0.0..=1.0).contains(&shimmer) {
        return;
    }
    let mut tmp = (*sprite.pixmap).clone();
    let w = tmp.width() as usize;
    let h = tmp.height() as usize;
    let center = sprite.pad + sprite.text_w * sprite.raster_scale * (shimmer * 1.4 - 0.2);
    let half_w = (sprite.text_w * sprite.raster_scale * 0.22).max(14.0);
    let data = tmp.data_mut();
    for y in 0..h {
        let slant = (y as f32 - h as f32 * 0.5) * 0.28;
        let band_c = center + slant;
        for x in 0..w {
            let d = (x as f32 - band_c).abs() / half_w;
            if d >= 1.0 {
                continue;
            }
            let idx = (y * w + x) * 4;
            let a = data[idx + 3];
            if a == 0 {
                continue;
            }
            let boost = (1.0 - d) * (1.0 - d) * 0.42;
            let af = a as f32;
            data[idx] = (data[idx] as f32 + (af - data[idx] as f32) * boost)
                .round()
                .clamp(0.0, 255.0) as u8;
            data[idx + 1] = (data[idx + 1] as f32 + (af - data[idx + 1] as f32) * boost)
                .round()
                .clamp(0.0, 255.0) as u8;
            data[idx + 2] = (data[idx + 2] as f32 + (af - data[idx + 2] as f32) * boost)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
    let paint = PixmapPaint {
        opacity: op,
        quality: FilterQuality::Bilinear,
        ..Default::default()
    };
    pixmap.draw_pixmap(
        0,
        0,
        tmp.as_ref(),
        &paint,
        transform
            .pre_scale(sprite.inv_scale, sprite.inv_scale)
            .pre_translate(-sprite.pad, -sprite.ascent - sprite.pad),
        None,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_sprite(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    text: &str,
    font_name: &str,
    px_size: f32,
    raster_scale: f32,
    weight: Weight,
    italic: bool,
    cfg: &Config,
    scale: f32,
    fill_rgb: [u8; 3],
    glow_rgb: [u8; 3],
    glow_mult: f32,
    shadow_enable: bool,
    grad: Option<([[u8; 3]; 3], f32, f32)>,
    is_hero: bool,
    white_mode: bool,
    outline_override: Option<(bool, f32, [u8; 3])>,
    last_used: u64,
) -> CachedSprite {
    // Rasterize at the effective on-screen pixel size to keep Edit/scaled text crisp.
    let rs = raster_scale.clamp(0.75, 3.0);
    let px = (px_size * rs).clamp(6.0, 180.0);
    let eff_scale = scale * rs;
    let family = if font_name.is_empty() {
        Family::SansSerif
    } else {
        Family::Name(font_name)
    };
    let mut buf = Buffer::new(font_system, Metrics::new(px, px * 1.25));
    buf.set_size(None, None);
    let attrs = Attrs::new().family(family).weight(weight).style(if italic {
        Style::Italic
    } else {
        Style::Normal
    });
    buf.set_text(text, &attrs, Shaping::Advanced, None);
    buf.shape_until_scroll(font_system, false);

    let text_w = buf
        .layout_runs()
        .map(|r| r.line_w)
        .fold(0.0_f32, f32::max)
        .max(1.0);
    let ascent = px * 0.85;
    let pad = (px * 0.50 + 14.0 * eff_scale).ceil().clamp(12.0, 84.0);
    const MAX_SPRITE_DIM: usize = 4096;
    const MAX_SPRITE_PIXELS: usize = 4 * 1024 * 1024;
    let bh = ((px * 1.25).ceil() + pad * 2.0 + 4.0).clamp(1.0, MAX_SPRITE_DIM as f32) as usize;
    let max_bw = (MAX_SPRITE_PIXELS / bh).clamp(1, MAX_SPRITE_DIM);
    let bw = (text_w.ceil() + pad * 2.0 + 4.0).clamp(1.0, max_bw as f32) as usize;

    let mut mask = vec![0u8; bw * bh];
    if let Some(run) = buf.layout_runs().next() {
        let line_y = run.line_y;
        for glyph in run.glyphs {
            let physical = glyph.physical((0.0, 0.0), 1.0);
            let Some(img) = swash_cache.get_image(font_system, physical.cache_key) else {
                continue;
            };
            if img.content != SwashContent::Mask && img.content != SwashContent::SubpixelMask {
                continue;
            }
            let gx0 = pad.round() as i32 + physical.x + img.placement.left;
            let gy0 = (pad + ascent - line_y).round() as i32 + line_y.round() as i32 + physical.y
                - img.placement.top;
            let iw = img.placement.width as usize;
            let ih = img.placement.height as usize;
            for py in 0..ih {
                let dy = gy0 + py as i32;
                if dy < 0 || dy >= bh as i32 {
                    continue;
                }
                for px_i in 0..iw {
                    let dx = gx0 + px_i as i32;
                    if dx < 0 || dx >= bw as i32 {
                        continue;
                    }
                    let cov = if img.content == SwashContent::Mask {
                        img.data[py * iw + px_i]
                    } else {
                        let base = (py * iw + px_i) * 4;
                        ((img.data[base] as u32
                            + img.data[base + 1] as u32
                            + img.data[base + 2] as u32)
                            / 3) as u8
                    };
                    let idx = dy as usize * bw + dx as usize;
                    if cov > mask[idx] {
                        mask[idx] = cov;
                    }
                }
            }
        }
    }

    let mut rgba = vec![0u8; bw * bh * 4];

    let shadow_on = shadow_enable && cfg.shadow.enabled && cfg.shadow.opacity > 0.01;
    if shadow_on {
        let s_rgb = [cfg.shadow.color.r, cfg.shadow.color.g, cfg.shadow.color.b];
        let s_op = cfg.shadow.opacity;
        let s_blur = cfg.shadow.blur;
        let s_dx = (cfg.shadow.offset_x as f32 * eff_scale).round() as i32;
        let s_dy = (cfg.shadow.offset_y as f32 * eff_scale).round() as i32;
        if s_blur <= 0.05 {
            composite_mask_rgba(&mut rgba, bw, bh, &mask, s_dx, s_dy, s_rgb, s_op);
        } else {
            let wide_r = ((px * 0.24 * s_blur).round() as usize).clamp(1, 22);
            let tight_r = ((px * 0.08 * s_blur).round() as usize).clamp(1, 9);
            let wide = box_blur_3pass(&mask, bw, bh, wide_r);
            let tight = box_blur_3pass(&mask, bw, bh, tight_r);
            composite_mask_rgba(
                &mut rgba,
                bw,
                bh,
                &wide,
                s_dx,
                s_dy,
                s_rgb,
                (0.30 * s_op * 1.1).min(1.0),
            );
            composite_mask_rgba(
                &mut rgba,
                bw,
                bh,
                &tight,
                s_dx,
                s_dy,
                s_rgb,
                (0.68 * s_op * 1.8).min(1.0),
            );
        }
    }

    let g_int = glow_mult * cfg.glow.intensity;
    if cfg.glow.enabled && g_int > 0.01 {
        let wide_r = ((px * 0.34).round() as usize).clamp(2, 32);
        let tight_r = ((px * 0.12).round() as usize).clamp(1, 14);
        let wide = box_blur_3pass(&mask, bw, bh, wide_r);
        let tight = box_blur_3pass(&mask, bw, bh, tight_r);
        let core_k = if white_mode { 0.60 } else { 0.45 };
        composite_mask_rgba(
            &mut rgba,
            bw,
            bh,
            &wide,
            0,
            0,
            glow_rgb,
            (0.50 * g_int).min(1.0),
        );
        composite_mask_rgba(
            &mut rgba,
            bw,
            bh,
            &tight,
            0,
            0,
            glow_rgb,
            (core_k * g_int).min(1.0),
        );
    }

    if cfg.depth.enabled && cfg.depth.layers > 0 && weight == Weight::BLACK {
        let d_rgb = [cfg.depth.color.r, cfg.depth.color.g, cfg.depth.color.b];
        let layers = cfg.depth.layers.clamp(1, 8);
        for step in (1..=layers).rev() {
            let dx = (cfg.depth.offset_x as f32 * step as f32 * eff_scale).round() as i32;
            let dy = (cfg.depth.offset_y as f32 * step as f32 * eff_scale).round() as i32;
            composite_mask_rgba(&mut rgba, bw, bh, &mask, dx, dy, d_rgb, 1.0);
        }
    }

    let (outline_on, outline_w, o_rgb) = outline_override.unwrap_or((
        cfg.outline.enabled,
        cfg.outline.width,
        [
            cfg.outline.color.r,
            cfg.outline.color.g,
            cfg.outline.color.b,
        ],
    ));
    if outline_on && outline_w >= 0.3 {
        let rad = (outline_w * eff_scale).round().max(1.0) as i32;
        let o_mask = dilate_mask(&mask, bw, bh, rad.min(10));
        composite_mask_rgba(&mut rgba, bw, bh, &o_mask, 0, 0, o_rgb, 1.0);
    }

    if let Some((pal, gx0, gw)) = grad {
        let stops = palette_ramp(pal, 5);
        let brighten = if is_hero { 0.08 } else { 0.0 };
        let scaled_gx0 = gx0 * rs;
        let inv_gw = 1.0 / (gw * rs).max(1.0);
        for y in 0..bh {
            for x in 0..bw {
                let ma = mask[y * bw + x];
                if ma == 0 {
                    continue;
                }
                let local_x = x as f32 - pad;
                let t = ((local_x - scaled_gx0) * inv_gw).clamp(0.0, 1.0);
                let col = mix_rgb(sample_ramp(&stops, t), [255, 255, 255], brighten);
                let a = ma as f32 / 255.0;
                let inv = 1.0 - a;
                let idx = (y * bw + x) * 4;
                rgba[idx] = (col[0] as f32 * a + rgba[idx] as f32 * inv)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = (col[1] as f32 * a + rgba[idx + 1] as f32 * inv)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = (col[2] as f32 * a + rgba[idx + 2] as f32 * inv)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                rgba[idx + 3] = (255.0 * a + rgba[idx + 3] as f32 * inv)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
        }
    } else {
        composite_mask_rgba(&mut rgba, bw, bh, &mask, 0, 0, fill_rgb, 1.0);
    }

    let pixmap = tiny_skia::IntSize::from_wh(bw as u32, bh as u32)
        .and_then(|size| Pixmap::from_vec(rgba, size))
        .unwrap_or_else(|| Pixmap::new(1, 1).expect("1x1 fallback pixmap"));

    let inv_scale = 1.0 / rs;
    CachedSprite {
        pixmap: Arc::new(pixmap),
        pad,
        ascent,
        text_w: text_w * inv_scale,
        raster_scale: rs,
        inv_scale,
        last_used,
    }
}

pub(crate) fn sample_ramp(stops: &[(f32, [u8; 3])], t: f32) -> [u8; 3] {
    if stops.is_empty() {
        return NEUTRAL_PALETTE[0];
    }
    if t <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if t <= t1 {
            let k = (t - t0) / (t1 - t0).max(1e-5);
            return mix_rgb(c0, c1, k);
        }
    }
    stops.last().unwrap().1
}

pub(crate) fn apply_horizontal_feather(pixmap: &mut Pixmap, solid_end: f32, zero_end: f32) {
    let w = pixmap.width() as usize;
    let h = pixmap.height() as usize;
    let span = (zero_end - solid_end).max(1.0);
    let data = pixmap.data_mut();
    for y in 0..h {
        for x in 0..w {
            let xf = x as f32;
            if xf <= solid_end {
                continue;
            }
            let mul = if xf >= zero_end {
                0.0
            } else {
                1.0 - (xf - solid_end) / span
            };
            let idx = (y * w + x) * 4;
            data[idx] = (data[idx] as f32 * mul).round() as u8;
            data[idx + 1] = (data[idx + 1] as f32 * mul).round() as u8;
            data[idx + 2] = (data[idx + 2] as f32 * mul).round() as u8;
            data[idx + 3] = (data[idx + 3] as f32 * mul).round() as u8;
        }
    }
}
