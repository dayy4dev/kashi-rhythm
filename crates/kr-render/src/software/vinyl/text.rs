use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap};
use kr_core::lyrics::model::Line;

use crate::software::raster::stamp_buffer;

pub(super) struct CachedVinylLine {
    pub(super) alpha: Vec<u8>,
    pub(super) w: usize,
    pub(super) h: usize,
    pub(super) main_h: f32,
    pub(super) ink_top: usize,
    pub(super) ink_bottom: usize,
    pub(super) rows: Vec<(usize, usize, f32)>,
    pub(super) total_w: f32,
}

pub(super) fn rasterize_vinyl_line(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    text: &str,
    px: f32,
    weight: Weight,
    max_w: f32,
    blur_r: u32,
) -> CachedVinylLine {
    let lh = px * 1.24;
    let mut buf = Buffer::new(font_system, Metrics::new(px, lh));
    buf.set_wrap(Wrap::WordOrGlyph);
    buf.set_size(Some(max_w), Some(lh * 2.5));
    buf.set_text(
        text,
        &Attrs::new().family(Family::SansSerif).weight(weight),
        Shaping::Advanced,
        None,
    );
    buf.shape_until_scroll(font_system, false);

    let mut rows = Vec::new();
    let mut total_w = 0.0_f32;
    for run in buf.layout_runs() {
        let y0 = (run.line_top - px * 0.15).max(0.0).floor() as usize;
        let y1 = (run.line_top + lh + px * 0.25).ceil() as usize;
        rows.push((y0, y1, run.line_w.max(1.0)));
        total_w += run.line_w.max(1.0);
    }
    if rows.is_empty() {
        rows.push((0, (lh * 1.3).ceil() as usize, 1.0));
        total_w = 1.0;
    }
    let main_h = rows.len() as f32 * lh;
    let pad = (blur_r * 2) as usize;
    let row_w = max_w.ceil() as usize + pad * 2;
    let row_h = (main_h + px * 0.6).ceil() as usize + pad * 2;
    let mut alpha = vec![0u8; row_w * row_h];
    let mut rgba_tmp = vec![0u8; row_w * row_h * 4];
    stamp_buffer(
        font_system,
        swash_cache,
        &buf,
        pad as i32,
        pad as i32,
        row_w,
        row_h,
        [255, 255, 255],
        1.0,
        Some(&mut alpha),
        &mut rgba_tmp,
    );
    let (ink_top, ink_bottom) = alpha_ink_bounds(&alpha, row_w, row_h);
    if blur_r > 0 {
        box_blur_alpha(&mut alpha, row_w, row_h, blur_r as usize);
    }
    let shifted_rows = rows
        .into_iter()
        .map(|(y0, y1, w)| ((y0 + pad).min(row_h), (y1 + pad).min(row_h), w))
        .collect();
    CachedVinylLine {
        alpha,
        w: row_w,
        h: row_h,
        main_h,
        ink_top,
        ink_bottom,
        rows: shifted_rows,
        total_w: total_w.max(1.0),
    }
}

fn box_blur_alpha(alpha: &mut [u8], w: usize, h: usize, r: usize) {
    if r == 0 || w == 0 || h == 0 {
        return;
    }
    let mut tmp = vec![0u8; w * h];
    let win = (r * 2 + 1) as u32;
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut sum = 0u32;
            let x0 = x.saturating_sub(r);
            let x1 = (x + r).min(w - 1);
            for xx in x0..=x1 {
                sum += alpha[row + xx] as u32;
            }
            tmp[row + x] = (sum / win) as u8;
        }
    }
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut sum = 0u32;
            let y0 = y.saturating_sub(r);
            let y1 = (y + r).min(h - 1);
            for yy in y0..=y1 {
                sum += tmp[yy * w + x] as u32;
            }
            alpha[row + x] = (sum / win) as u8;
        }
    }
}

pub(super) fn apply_multiline_wipe_mask(
    alpha: &mut [u8],
    w: usize,
    h: usize,
    rows: &[(usize, usize, f32)],
    cur_dist: f32,
    feather: f32,
) {
    let half = feather * 0.5;
    let inv_f = 1.0 / feather.max(1.0);
    let mut acc = 0.0_f32;
    let mut last_y = 0usize;

    for &(y0, y1, lw) in rows {
        let start_y = y0.max(last_y).min(h);
        let end_y = y1.min(h);
        let row_start = acc;
        let row_end = acc + lw;
        acc = row_end;
        last_y = end_y;

        if cur_dist >= row_end + half {
            continue;
        }
        if cur_dist <= row_start - half {
            for y in start_y..end_y {
                let row = y * w;
                alpha[row..row + w].fill(0);
            }
            continue;
        }
        let local_cut = cur_dist - row_start;
        let left = local_cut - half;
        let right = local_cut + half;
        for y in start_y..end_y {
            let row = y * w;
            for x in 0..w {
                let xf = x as f32;
                let k = if xf <= left {
                    1.0
                } else if xf >= right {
                    0.0
                } else {
                    1.0 - (xf - left) * inv_f
                };
                if k >= 0.999 {
                    continue;
                }
                let i = row + x;
                alpha[i] = if k <= 0.001 {
                    0
                } else {
                    (alpha[i] as f32 * k).round() as u8
                };
            }
        }
    }
    if last_y < h && cur_dist < acc + half {
        alpha[last_y * w..h * w].fill(0);
    }
}

pub(super) fn line_wipe_progress(lines: &[Line], idx: usize, line: &Line, pos_secs: f64) -> f32 {
    if let Some(chars) = line.chars.as_ref()
        && !chars.is_empty()
    {
        let total = chars.len() as f32;
        if pos_secs <= chars[0].start {
            return 0.0;
        }
        if let Some(last) = chars.last()
            && pos_secs >= last.end
        {
            return 1.0;
        }
        for (i, ct) in chars.iter().enumerate() {
            if pos_secs < ct.end {
                let dur = (ct.end - ct.start).max(0.001);
                let frac = ((pos_secs - ct.start) / dur).clamp(0.0, 1.0) as f32;
                return ((i as f32 + frac) / total).clamp(0.0, 1.0);
            }
        }
        return 1.0;
    }

    let start = line.time_secs;
    let end = line
        .end_secs
        .or_else(|| lines.get(idx + 1).map(|l| l.time_secs))
        .unwrap_or(start + 5.0)
        .max(start + 0.5);
    ((pos_secs - start) / (end - start)).clamp(0.0, 1.0) as f32
}

pub(super) struct CachedVinylSub {
    pub(super) rgba: Vec<u8>,
    pub(super) w: usize,
    pub(super) h: usize,
    pub(super) ink_top: usize,
    pub(super) ink_bottom: usize,
}

const INK_ALPHA_THRESHOLD: u8 = 12;

fn alpha_ink_bounds(alpha: &[u8], w: usize, h: usize) -> (usize, usize) {
    let mut top = None;
    let mut bottom = 0usize;
    for y in 0..h {
        let row = &alpha[y * w..(y + 1) * w];
        if row.iter().any(|&a| a > INK_ALPHA_THRESHOLD) {
            if top.is_none() {
                top = Some(y);
            }
            bottom = y + 1;
        }
    }
    match top {
        Some(t) => (t, bottom),
        None => (0, h),
    }
}

fn rgba_ink_bounds(rgba: &[u8], w: usize, h: usize) -> (usize, usize) {
    let mut top = None;
    let mut bottom = 0usize;
    let stride = w * 4;
    for y in 0..h {
        let row = &rgba[y * stride..(y + 1) * stride];
        if row.chunks_exact(4).any(|p| p[3] > INK_ALPHA_THRESHOLD) {
            if top.is_none() {
                top = Some(y);
            }
            bottom = y + 1;
        }
    }
    match top {
        Some(t) => (t, bottom),
        None => (0, h),
    }
}

fn shape_sub_buffer(
    font_system: &mut FontSystem,
    text: &str,
    px: f32,
    lh: f32,
    max_w: f32,
) -> (Buffer, usize, f32) {
    let mut buf = Buffer::new(font_system, Metrics::new(px, lh));
    buf.set_wrap(Wrap::WordOrGlyph);
    buf.set_size(Some(max_w), None);
    buf.set_text(
        text,
        &Attrs::new().family(Family::SansSerif),
        Shaping::Advanced,
        None,
    );
    buf.shape_until_scroll(font_system, false);
    let mut rows = 0usize;
    let mut max_line_w = 0.0_f32;
    for run in buf.layout_runs() {
        rows += 1;
        max_line_w = max_line_w.max(run.line_w);
    }
    (buf, rows.max(1), max_line_w)
}

fn sub_block_height(rows: usize, lh: f32) -> i32 {
    (rows as f32 * lh).ceil() as i32
}

pub(super) fn rasterize_vinyl_text(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    text: &str,
    px: f32,
    max_w: f32,
    rgb: [u8; 3],
    opacity: f32,
) -> CachedVinylSub {
    let lh = px * 1.25;
    let tail_pad = (px * 0.28).ceil() as usize;
    let max_rw = max_w.ceil().max(1.0) as usize + 8;
    let (buf, rows, content_w) = shape_sub_buffer(font_system, text, px, lh, max_w);
    let rw = (content_w.ceil() as usize + 8).clamp(1, max_rw);
    let rh = (sub_block_height(rows, lh).max(0) as usize + tail_pad).max(1);
    let mut rgba = vec![0u8; rw * rh * 4];
    stamp_buffer(
        font_system,
        swash_cache,
        &buf,
        0,
        0,
        rw,
        rh,
        rgb,
        opacity,
        None,
        &mut rgba,
    );
    let (ink_top, ink_bottom) = rgba_ink_bounds(&rgba, rw, rh);
    CachedVinylSub {
        rgba,
        w: rw,
        h: rh,
        ink_top,
        ink_bottom,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn composite_mask_bgra(
    bgra: &mut [u8],
    frame_w: u32,
    frame_h: u32,
    mask: &[u8],
    mw: usize,
    mh: usize,
    x0: i32,
    y0: i32,
    rgb: [u8; 3],
    opacity: f32,
) {
    let fw = frame_w as usize;
    let fh = frame_h as usize;
    let op = (opacity.clamp(0.0, 1.0) * 256.0).round() as u32;
    if op == 0 {
        return;
    }
    for sy in 0..mh {
        let dy = y0 + sy as i32;
        if dy < 0 || dy >= fh as i32 {
            continue;
        }
        let drow = dy as usize * fw;
        let srow = sy * mw;
        for sx in 0..mw {
            let dx = x0 + sx as i32;
            if dx < 0 || dx >= fw as i32 {
                continue;
            }
            let raw_a = mask[srow + sx] as u32;
            if raw_a == 0 {
                continue;
            }
            let a = (raw_a * op) >> 8;
            if a == 0 {
                continue;
            }
            let di = (drow + dx as usize) * 4;
            let inv = 255 - a;
            bgra[di] = ((rgb[2] as u32 * a + bgra[di] as u32 * inv + 127) / 255).min(255) as u8;
            bgra[di + 1] =
                ((rgb[1] as u32 * a + bgra[di + 1] as u32 * inv + 127) / 255).min(255) as u8;
            bgra[di + 2] =
                ((rgb[0] as u32 * a + bgra[di + 2] as u32 * inv + 127) / 255).min(255) as u8;
            bgra[di + 3] = 255;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn composite_rgba_bgra(
    bgra: &mut [u8],
    frame_w: u32,
    frame_h: u32,
    src_rgba: &[u8],
    sw: usize,
    sh: usize,
    x0: i32,
    y0: i32,
    opacity: f32,
) {
    let fw = frame_w as usize;
    let fh = frame_h as usize;
    let op = (opacity.clamp(0.0, 1.0) * 256.0).round() as u32;
    if op == 0 {
        return;
    }
    for sy in 0..sh {
        let dy = y0 + sy as i32;
        if dy < 0 || dy >= fh as i32 {
            continue;
        }
        let drow = dy as usize * fw;
        let srow = sy * sw;
        for sx in 0..sw {
            let dx = x0 + sx as i32;
            if dx < 0 || dx >= fw as i32 {
                continue;
            }
            let si = (srow + sx) * 4;
            let raw_a = src_rgba[si + 3] as u32;
            if raw_a == 0 {
                continue;
            }
            let sa = (raw_a * op) >> 8;
            if sa == 0 {
                continue;
            }
            let di = (drow + dx as usize) * 4;
            let inv = 255 - sa;
            let r = (src_rgba[si] as u32 * op) >> 8;
            let g = (src_rgba[si + 1] as u32 * op) >> 8;
            let b = (src_rgba[si + 2] as u32 * op) >> 8;
            bgra[di] = (b + ((bgra[di] as u32 * inv + 127) / 255)).min(255) as u8;
            bgra[di + 1] = (g + ((bgra[di + 1] as u32 * inv + 127) / 255)).min(255) as u8;
            bgra[di + 2] = (r + ((bgra[di + 2] as u32 * inv + 127) / 255)).min(255) as u8;
            bgra[di + 3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vinyl_text_keeps_multiline_translation_without_clipping() {
        let mut fs = FontSystem::new();
        let mut swash = SwashCache::new();
        let px = 17.0_f32;
        let lh = px * 1.25;
        let long_tr = "Dan aku tahu saat aku membutuhkannya, aku bisa mengandalkanmu seperti empat, tiga, dua";

        let single = rasterize_vinyl_text(
            &mut fs,
            &mut swash,
            "go toubun ja iya da kara",
            px,
            420.0,
            [215, 220, 232],
            0.76,
        );
        let two_line = rasterize_vinyl_text(
            &mut fs,
            &mut swash,
            long_tr,
            px,
            360.0,
            [210, 214, 224],
            0.68,
        );

        assert!(single.w < 360);
        assert!(two_line.h > (lh * 1.8).ceil() as usize);

        let bottom_band_start = (lh * 1.15).floor() as usize * two_line.w * 4;
        assert!(
            two_line.rgba[bottom_band_start..]
                .chunks_exact(4)
                .any(|p| p[3] > 0),
            "second wrapped line must contain visible pixels"
        );

        let main = rasterize_vinyl_line(
            &mut fs,
            &mut swash,
            "五等分なんです",
            38.0,
            Weight::BOLD,
            420.0,
            0,
        );
        let gap = 9i32;
        let main_y0 = 100i32;
        let active_top = main_y0 + main.ink_top as i32;
        let active_bottom = main_y0 + main.ink_bottom as i32;
        let ry = active_top - gap - single.ink_bottom as i32;
        let ty = active_bottom + gap - two_line.ink_top as i32;

        assert_eq!(active_top - (ry + single.ink_bottom as i32), gap);
        assert_eq!((ty + two_line.ink_top as i32) - active_bottom, gap);
        assert!(main.ink_top < main.ink_bottom && main.ink_bottom <= main.h);
        assert!(single.ink_top < single.ink_bottom && single.ink_bottom <= single.h);
        assert!(two_line.ink_top < two_line.ink_bottom && two_line.ink_bottom <= two_line.h);
    }
}
