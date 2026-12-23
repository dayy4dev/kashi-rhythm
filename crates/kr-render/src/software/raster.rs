use cosmic_text::{Buffer, FontSystem, SwashCache, SwashContent};
use tiny_skia::{PathBuilder, Pixmap};

pub(crate) fn rgba_to_bgra_in_place(buf: &mut [u8]) {
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
}

pub(crate) fn rgba_to_premul_pixmap(w: u32, h: u32, rgba: &[u8]) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w, h)?;
    let dst = pm.data_mut();
    for (d, s) in dst.chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
        let a = s[3] as u32;
        d[0] = ((s[0] as u32 * a + 127) / 255) as u8;
        d[1] = ((s[1] as u32 * a + 127) / 255) as u8;
        d[2] = ((s[2] as u32 * a + 127) / 255) as u8;
        d[3] = s[3];
    }
    Some(pm)
}

pub(crate) fn build_notch_path(
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    radius: f32,
    ear: f32,
) -> Option<tiny_skia::Path> {
    let right = left + width;
    let bottom = top + height;
    let r = radius.min(height * 0.5).min(width * 0.5);
    let mut pb = PathBuilder::new();
    pb.move_to(left - ear, top);
    pb.quad_to(left, top, left, top + ear);
    pb.line_to(left, bottom - r);
    pb.quad_to(left, bottom, left + r, bottom);
    pb.line_to(right - r, bottom);
    pb.quad_to(right, bottom, right, bottom - r);
    pb.line_to(right, top + ear);
    pb.quad_to(right, top, right + ear, top);
    pb.close();
    pb.finish()
}

pub(crate) fn round_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let right = x + w;
    let bottom = y + h;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(right - r, y);
    pb.quad_to(right, y, right, y + r);
    pb.line_to(right, bottom - r);
    pb.quad_to(right, bottom, right - r, bottom);
    pb.line_to(x + r, bottom);
    pb.quad_to(x, bottom, x, bottom - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

pub(crate) fn find_span_anchor(
    buffer: &Buffer,
    byte_start: usize,
    byte_end: usize,
) -> Option<(f32, f32)> {
    let mut best_line_top = 0.0_f32;
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            if glyph.start < byte_end && glyph.end > byte_start {
                if !min_x.is_finite() {
                    best_line_top = run.line_top;
                }
                min_x = min_x.min(glyph.x);
                max_x = max_x.max(glyph.x + glyph.w);
            }
        }
        if min_x.is_finite() {
            break;
        }
    }
    min_x
        .is_finite()
        .then_some(((min_x + max_x) * 0.5, best_line_top))
}

pub(crate) fn prefix_chars(text: &str, count: usize) -> &str {
    match text.char_indices().nth(count) {
        Some((byte_idx, _)) => &text[..byte_idx],
        None => text,
    }
}

pub(crate) fn fmt_time(total_secs: i64) -> String {
    let clamped = total_secs.max(0);
    let mins = clamped / 60;
    let secs = clamped % 60;
    format!("{mins}:{secs:02}")
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn stamp_buffer(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    buffer: &Buffer,
    origin_x: i32,
    origin_y: i32,
    buf_w: usize,
    buf_h: usize,
    default_rgb: [u8; 3],
    opacity: f32,
    mut mask_out: Option<&mut [u8]>,
    rgba_out: &mut [u8],
) {
    let op = opacity.clamp(0.0, 1.0);
    for run in buffer.layout_runs() {
        let line_y = run.line_y;
        for glyph in run.glyphs {
            let physical = glyph.physical((0.0, 0.0), 1.0);
            let Some(img) = swash_cache.get_image(font_system, physical.cache_key) else {
                continue;
            };
            let gx0 = origin_x + physical.x + img.placement.left;
            let gy0 = origin_y + line_y.round() as i32 + physical.y - img.placement.top;
            let (rgb, color_a) = match glyph.color_opt {
                Some(c) => ([c.r(), c.g(), c.b()], c.a() as f32 / 255.0),
                None => (default_rgb, 1.0),
            };
            let iw = img.placement.width as usize;
            let ih = img.placement.height as usize;

            if img.content != SwashContent::Mask && img.content != SwashContent::SubpixelMask {
                continue;
            }
            for py in 0..ih {
                let dy = gy0 + py as i32;
                if dy < 0 || dy >= buf_h as i32 {
                    continue;
                }
                for px in 0..iw {
                    let dx = gx0 + px as i32;
                    if dx < 0 || dx >= buf_w as i32 {
                        continue;
                    }
                    let cov = if img.content == SwashContent::Mask {
                        img.data[py * iw + px] as f32 / 255.0
                    } else {
                        let base = (py * iw + px) * 4;
                        ((img.data[base] as u32
                            + img.data[base + 1] as u32
                            + img.data[base + 2] as u32)
                            / 3) as f32
                            / 255.0
                    };
                    let a = (cov * color_a * op).clamp(0.0, 1.0);
                    if a <= 0.002 {
                        continue;
                    }
                    let idx = dy as usize * buf_w + dx as usize;
                    if let Some(ref mut mask) = mask_out {
                        let ma = (a * 255.0).round() as u8;
                        if ma > mask[idx] {
                            mask[idx] = ma;
                        }
                    }
                    blend_premul_over_rgba(&mut rgba_out[idx * 4..idx * 4 + 4], rgb, a);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn stamp_buffer_single_line_clipped(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    buffer: &Buffer,
    origin_x: i32,
    origin_y: i32,
    clip_right: i32,
    buf_w: usize,
    buf_h: usize,
    rgb: [u8; 3],
    opacity: f32,
    rgba_out: &mut [u8],
) {
    stamp_buffer_single_line_clipped_fade(
        font_system,
        swash_cache,
        buffer,
        origin_x,
        origin_y,
        clip_right,
        0.0,
        buf_w,
        buf_h,
        rgb,
        opacity,
        rgba_out,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn stamp_buffer_single_line_clipped_fade(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    buffer: &Buffer,
    origin_x: i32,
    origin_y: i32,
    clip_right: i32,
    fade_width: f32,
    buf_w: usize,
    buf_h: usize,
    rgb: [u8; 3],
    opacity: f32,
    rgba_out: &mut [u8],
) {
    let op = opacity.clamp(0.0, 1.0);
    let Some(run) = buffer.layout_runs().next() else {
        return;
    };
    let line_y = run.line_y;
    for glyph in run.glyphs {
        let physical = glyph.physical((0.0, 0.0), 1.0);
        let Some(img) = swash_cache.get_image(font_system, physical.cache_key) else {
            continue;
        };
        if img.content != SwashContent::Mask {
            continue;
        }
        let gx0 = origin_x + physical.x + img.placement.left;
        let gy0 = origin_y + line_y.round() as i32 + physical.y - img.placement.top;
        let iw = img.placement.width as usize;
        let ih = img.placement.height as usize;
        for py in 0..ih {
            let dy = gy0 + py as i32;
            if dy < 0 || dy >= buf_h as i32 {
                continue;
            }
            for px in 0..iw {
                let dx = gx0 + px as i32;
                if dx < 0 || dx >= buf_w as i32 || dx >= clip_right {
                    continue;
                }
                let fade = if fade_width > 0.5 && (clip_right - dx) as f32 <= fade_width {
                    ((clip_right - dx) as f32 / fade_width).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let a = (img.data[py * iw + px] as f32 / 255.0) * op * fade;
                if a <= 0.002 {
                    continue;
                }
                let idx = (dy as usize * buf_w + dx as usize) * 4;
                blend_premul_over_rgba(&mut rgba_out[idx..idx + 4], rgb, a);
            }
        }
    }
}

pub(crate) fn blend_premul_over_rgba(dst: &mut [u8], rgb: [u8; 3], src_a: f32) {
    let inv = 1.0 - src_a;
    let sr = rgb[0] as f32 * src_a;
    let sg = rgb[1] as f32 * src_a;
    let sb = rgb[2] as f32 * src_a;
    let sa = 255.0 * src_a;
    dst[0] = (sr + dst[0] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    dst[1] = (sg + dst[1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    dst[2] = (sb + dst[2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    dst[3] = (sa + dst[3] as f32 * inv).round().clamp(0.0, 255.0) as u8;
}

pub(crate) fn composite_premul_rgba(dst_bgra: &mut [u8], src_rgba: &[u8]) {
    for (d, s) in dst_bgra.chunks_exact_mut(4).zip(src_rgba.chunks_exact(4)) {
        let sa = s[3];
        if sa == 0 {
            continue;
        }
        let inv = 255u32 - sa as u32;
        d[0] = (s[2] as u32 + (d[0] as u32 * inv + 127) / 255).min(255) as u8;
        d[1] = (s[1] as u32 + (d[1] as u32 * inv + 127) / 255).min(255) as u8;
        d[2] = (s[0] as u32 + (d[2] as u32 * inv + 127) / 255).min(255) as u8;
        d[3] = (sa as u32 + (d[3] as u32 * inv + 127) / 255).min(255) as u8;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn composite_tinted_mask(
    dst_bgra: &mut [u8],
    w: usize,
    h: usize,
    mask: &[u8],
    offset_x: i32,
    offset_y: i32,
    rgb: [u8; 3],
    opacity: f32,
) {
    let op = opacity.clamp(0.0, 1.0);
    if op <= 0.002 {
        return;
    }
    for y in 0..h as i32 {
        let sy = y - offset_y;
        if sy < 0 || sy >= h as i32 {
            continue;
        }
        for x in 0..w as i32 {
            let sx = x - offset_x;
            if sx < 0 || sx >= w as i32 {
                continue;
            }
            let ma = mask[sy as usize * w + sx as usize];
            if ma == 0 {
                continue;
            }
            let a = (ma as f32 / 255.0) * op;
            let inv = 1.0 - a;
            let idx = (y as usize * w + x as usize) * 4;
            dst_bgra[idx] = (rgb[2] as f32 * a + dst_bgra[idx] as f32 * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            dst_bgra[idx + 1] = (rgb[1] as f32 * a + dst_bgra[idx + 1] as f32 * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            dst_bgra[idx + 2] = (rgb[0] as f32 * a + dst_bgra[idx + 2] as f32 * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            dst_bgra[idx + 3] = (255.0 * a + dst_bgra[idx + 3] as f32 * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
}

/// Fast O(W*H) 3-pass separable box blur (approximates a smooth isotropic Gaussian).
pub(crate) fn box_blur_3pass(src: &[u8], w: usize, h: usize, radius: usize) -> Vec<u8> {
    if radius == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let mut a = src.to_vec();
    let mut b = vec![0u8; w * h];
    let r = (radius / 2).max(1);
    for _ in 0..3 {
        box_blur_h(&a, &mut b, w, h, r);
        box_blur_v(&b, &mut a, w, h, r);
    }
    a
}

pub(crate) fn box_blur_h(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let win = (r * 2 + 1) as u32;
    for y in 0..h {
        let row = y * w;
        let mut sum: u32 = src[row] as u32 * (r as u32 + 1);
        for x in 1..=r {
            sum += src[row + x.min(w - 1)] as u32;
        }
        for x in 0..w {
            dst[row + x] = (sum / win) as u8;
            let add_idx = (x + r + 1).min(w - 1);
            let sub_idx = x.saturating_sub(r);
            sum += src[row + add_idx] as u32;
            sum -= src[row + sub_idx] as u32;
        }
    }
}

pub(crate) fn box_blur_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let win = (r * 2 + 1) as u32;
    for x in 0..w {
        let mut sum: u32 = src[x] as u32 * (r as u32 + 1);
        for y in 1..=r {
            sum += src[y.min(h - 1) * w + x] as u32;
        }
        for y in 0..h {
            dst[y * w + x] = (sum / win) as u8;
            let add_idx = (y + r + 1).min(h - 1) * w + x;
            let sub_idx = y.saturating_sub(r) * w + x;
            sum += src[add_idx] as u32;
            sum -= src[sub_idx] as u32;
        }
    }
}

pub(crate) fn dilate_mask(src: &[u8], w: usize, h: usize, radius: i32) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    let r2 = radius * radius;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut m = 0u8;
            for dy in -radius..=radius {
                let sy = y + dy;
                if sy < 0 || sy >= h as i32 {
                    continue;
                }
                for dx in -radius..=radius {
                    if dx * dx + dy * dy > r2 {
                        continue;
                    }
                    let sx = x + dx;
                    if sx < 0 || sx >= w as i32 {
                        continue;
                    }
                    let v = src[sy as usize * w + sx as usize];
                    if v > m {
                        m = v;
                    }
                }
            }
            out[y as usize * w + x as usize] = m;
        }
    }
    out
}
