use std::collections::HashMap;
use std::f32::consts::TAU;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap};
use kr_core::config::{Config, Position};
use kr_core::lyrics::model::Line;
use tiny_skia::{
    FillRule, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, PixmapPaint, SpreadMode, Stroke,
    Transform,
};

use crate::software::raster::stamp_buffer;
use crate::stage_render::interlude::draw_interlude;

const TARGET_SPIN_RAD_PER_SEC: f32 = 0.85;
const INERTIA_RATE: f32 = 2.4;
const SCROLL_RATE: f32 = 8.5;
const LINE_CACHE_CAP: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct LineCacheKey {
    idx: usize,
    text: String,
    px_x10: u32,
    max_w: u32,
    blur_r: u32,
}

struct CachedVinylLine {
    alpha: Vec<u8>,
    w: usize,
    h: usize,
    main_h: f32,
    rows: Vec<(usize, usize, f32)>,
    total_w: f32,
}

#[derive(Default)]
pub(super) struct VinylCache {
    disc_key: Option<(u32, u64, [u8; 3])>,
    disc_pixmap: Option<Pixmap>,
    overlay_key: Option<u32>,
    shadow_pixmap: Option<Pixmap>,
    sheen_pixmap: Option<Pixmap>,
    work_pixmap: Option<Pixmap>,
    line_cache: HashMap<LineCacheKey, CachedVinylLine>,
    wipe_scratch: Vec<u8>,
    angle_rad: f32,
    velocity: f32,
    scroll_idx: Option<f32>,
    last_now: Option<f64>,
    last_pos: Option<f64>,
}

impl VinylCache {
    pub(super) fn tick(&mut self, now_secs: f64, pos_secs: f64, active_idx: Option<usize>) {
        let dt = self
            .last_now
            .map(|prev| (now_secs - prev).clamp(0.0, 0.1) as f32)
            .unwrap_or(0.0);
        let playing = self
            .last_pos
            .is_some_and(|prev| (pos_secs - prev).abs() > 0.0005);
        self.last_now = Some(now_secs);
        self.last_pos = Some(pos_secs);

        let target = if playing {
            TARGET_SPIN_RAD_PER_SEC
        } else {
            0.0
        };
        let blend = (dt * INERTIA_RATE).clamp(0.0, 1.0);
        self.velocity += (target - self.velocity) * blend;
        if self.velocity < 0.002 && !playing {
            self.velocity = 0.0;
        }
        self.angle_rad = (self.angle_rad + self.velocity * dt) % TAU;

        if let Some(cur) = active_idx {
            let target_s = cur as f32;
            match self.scroll_idx {
                Some(ref mut s) => {
                    if (target_s - *s).abs() > 3.5 {
                        *s = target_s;
                    } else {
                        let k = 1.0 - (-dt * SCROLL_RATE).exp();
                        *s += (target_s - *s) * k;
                        if (target_s - *s).abs() < 0.002 {
                            *s = target_s;
                        }
                    }
                }
                None => self.scroll_idx = Some(target_s),
            }
        }
    }

    pub(super) fn angle_deg(&self) -> f32 {
        self.angle_rad.to_degrees()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &mut self,
        bgra: &mut [u8],
        frame_w: u32,
        frame_h: u32,
        diameter: u32,
        cover_rev: u64,
        accent: [u8; 3],
        cover: Option<&Pixmap>,
        cx: f32,
        cy: f32,
        beat_pulse: f32,
    ) {
        let d = diameter.max(64);
        let disc_key = (d, cover_rev, accent);
        if self.disc_key != Some(disc_key) || self.disc_pixmap.is_none() {
            self.disc_pixmap = build_vinyl_disc(d, accent, cover);
            self.disc_key = Some(disc_key);
        }
        let pad = (d as f32 * 0.10).ceil() as u32;
        let box_sz = d.saturating_add(pad * 2).max(1);
        if self.overlay_key != Some(box_sz)
            || self.shadow_pixmap.is_none()
            || self.sheen_pixmap.is_none()
            || self.work_pixmap.is_none()
        {
            self.shadow_pixmap = build_shadow_pixmap(box_sz, d as f32);
            self.sheen_pixmap = build_sheen_pixmap(box_sz, d as f32);
            self.work_pixmap = Pixmap::new(box_sz, box_sz);
            self.overlay_key = Some(box_sz);
        }

        let angle_deg = self.angle_deg();
        let (Some(disc), Some(shadow), Some(sheen), Some(work)) = (
            self.disc_pixmap.as_ref(),
            self.shadow_pixmap.as_ref(),
            self.sheen_pixmap.as_ref(),
            self.work_pixmap.as_mut(),
        ) else {
            return;
        };

        let half = d as f32 * 0.5;
        let bc = box_sz as f32 * 0.5;
        let scale = 1.0 + 0.018 * beat_pulse.clamp(0.0, 1.0);

        work.fill(tiny_skia::Color::TRANSPARENT);

        let identity_paint = PixmapPaint {
            opacity: 1.0,
            quality: FilterQuality::Nearest,
            ..Default::default()
        };
        work.draw_pixmap(
            0,
            0,
            shadow.as_ref(),
            &identity_paint,
            Transform::identity(),
            None,
        );

        let tr = Transform::from_translate(-half, -half)
            .post_scale(scale, scale)
            .post_rotate(angle_deg)
            .post_translate(bc, bc);
        let disc_paint = PixmapPaint {
            opacity: 1.0,
            quality: FilterQuality::Bilinear,
            ..Default::default()
        };
        work.draw_pixmap(0, 0, disc.as_ref(), &disc_paint, tr, None);
        work.draw_pixmap(
            0,
            0,
            sheen.as_ref(),
            &identity_paint,
            Transform::identity(),
            None,
        );

        composite_rgba_bgra(
            bgra,
            frame_w,
            frame_h,
            work.data(),
            box_sz as usize,
            box_sz as usize,
            (cx - bc).round() as i32,
            (cy - bc).round() as i32,
            1.0,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_lyrics(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        bgra: &mut [u8],
        frame_w: u32,
        frame_h: u32,
        cfg: &Config,
        lines: &[Line],
        active_idx: Option<usize>,
        scale: f32,
        drift_x: i32,
        drift_y: i32,
        palette: [[u8; 3]; 3],
        now_secs: f64,
        pos_secs: f64,
        beat_pulse: f32,
    ) {
        let Some(cur) = active_idx.filter(|i| *i < lines.len()) else {
            return;
        };
        let scroll = self.scroll_idx.unwrap_or(cur as f32);
        let scroll_shift = (cur as f32 - scroll) * 68.0 * scale.max(0.8);
        let col_x = (frame_w as f32 * 0.515).round() as i32 + drift_x;
        let max_w = (frame_w as f32 * 0.37).max(240.0);
        let max_w_u32 = max_w.ceil() as u32;
        let center_y = frame_h as f32 * 0.50 + drift_y as f32 + scroll_shift;
        let s = (scale * cfg.screensaver.font_scale).clamp(0.65, 2.2);
        let gap_active = 30.0 * s;
        let gap_normal = 22.0 * s;

        if self.line_cache.len() > LINE_CACHE_CAP {
            self.line_cache.retain(|k, _| k.idx.abs_diff(cur) <= 5);
        }

        // First ensure active slot key/height is known so neighbors stack with real clearance.
        let active_half_h: f32;
        let mut sub_h = 0.0_f32;
        let cur_line = &lines[cur];
        let sub_text = if cfg.romaji.enabled && !cur_line.romaji.trim().is_empty() {
            Some((&cur_line.romaji, [215, 220, 232], 0.76_f32))
        } else if cfg.translation.enabled && !cur_line.translation.trim().is_empty() {
            Some((&cur_line.translation, [210, 214, 224], 0.68_f32))
        } else {
            None
        };
        if sub_text.is_some() && !cur_line.text.trim().is_empty() {
            sub_h = 24.0 * s;
        }

        if cur_line.text.trim().is_empty() {
            let iw = (140.0 * s).ceil() as u32;
            let ih = (64.0 * s).ceil() as u32;
            active_half_h = ih as f32 * 0.5;
            if let Some(mut ipm) = Pixmap::new(iw, ih) {
                draw_interlude(
                    &mut ipm,
                    Transform::from_translate(8.0 * s, ih as f32 * 0.5),
                    cfg.interlude_style,
                    Position::Left,
                    lines,
                    cur,
                    cur_line,
                    palette,
                    now_secs,
                    pos_secs,
                    beat_pulse,
                    s * 1.15,
                    0.95,
                );
                composite_rgba_bgra(
                    bgra,
                    frame_w,
                    frame_h,
                    ipm.data(),
                    iw as usize,
                    ih as usize,
                    col_x,
                    (center_y - active_half_h).round() as i32,
                    1.0,
                );
            }
        } else {
            let px = 38.0 * s;
            let key = LineCacheKey {
                idx: cur,
                text: cur_line.text.clone(),
                px_x10: (px * 10.0).round() as u32,
                max_w: max_w_u32,
                blur_r: 0,
            };
            let cached = self.line_cache.entry(key.clone()).or_insert_with(|| {
                rasterize_vinyl_line(
                    font_system,
                    swash_cache,
                    &cur_line.text,
                    px.max(13.0),
                    Weight::BOLD,
                    max_w,
                    0,
                )
            });
            active_half_h = cached.main_h * 0.5;
            let y0 = (center_y - active_half_h).round() as i32;
            let progress = line_wipe_progress(lines, cur, cur_line, pos_secs);

            composite_mask_bgra(
                bgra,
                frame_w,
                frame_h,
                &cached.alpha,
                cached.w,
                cached.h,
                col_x,
                y0,
                [255, 255, 255],
                0.42,
            );

            self.wipe_scratch.resize(cached.alpha.len(), 0);
            self.wipe_scratch.copy_from_slice(&cached.alpha);
            let feather = (px * 0.9).max(16.0);
            apply_multiline_wipe_mask(
                &mut self.wipe_scratch,
                cached.w,
                cached.h,
                &cached.rows,
                cached.total_w * progress,
                feather,
            );
            composite_mask_bgra(
                bgra,
                frame_w,
                frame_h,
                &self.wipe_scratch,
                cached.w,
                cached.h,
                col_x,
                y0,
                [255, 255, 255],
                1.0,
            );

            if let Some((txt, rgb, op)) = sub_text {
                draw_sub_line(
                    font_system,
                    swash_cache,
                    bgra,
                    frame_w,
                    frame_h,
                    txt,
                    (17.0 * s).max(11.0),
                    max_w,
                    col_x,
                    y0 + cached.main_h.round() as i32 + (3.0 * s).round() as i32,
                    rgb,
                    op,
                );
            }
        }
        // Stack lines above active line upward using real measured heights.
        let mut top_edge = center_y - active_half_h - gap_active;
        for step in 1usize..=3 {
            let Some(idx) = cur.checked_sub(step) else {
                break;
            };
            let Some(line) = lines.get(idx) else {
                continue;
            };
            if line.text.trim().is_empty() {
                continue;
            }
            let (px, weight, alpha, blur_r) = match step {
                1 => (27.0 * s, Weight::MEDIUM, 0.48_f32, 1u32),
                2 => (24.0 * s, Weight::MEDIUM, 0.30_f32, 2u32),
                _ => (21.0 * s, Weight::NORMAL, 0.17_f32, 2u32),
            };
            let key = LineCacheKey {
                idx,
                text: line.text.clone(),
                px_x10: (px * 10.0).round() as u32,
                max_w: max_w_u32,
                blur_r,
            };
            let cached = self.line_cache.entry(key).or_insert_with(|| {
                rasterize_vinyl_line(
                    font_system,
                    swash_cache,
                    &line.text,
                    px.max(13.0),
                    weight,
                    max_w,
                    blur_r,
                )
            });
            let y0 = (top_edge - cached.main_h).round() as i32;
            composite_mask_bgra(
                bgra,
                frame_w,
                frame_h,
                &cached.alpha,
                cached.w,
                cached.h,
                col_x,
                y0,
                [238, 240, 246],
                alpha,
            );
            top_edge -= cached.main_h + gap_normal;
        }

        // Stack lines below active line downward using real measured heights.
        let mut bottom_edge = center_y + active_half_h + sub_h + gap_active;
        for step in 1usize..=3 {
            let idx = cur + step;
            let Some(line) = lines.get(idx) else {
                break;
            };
            if line.text.trim().is_empty() {
                continue;
            }
            let (px, weight, alpha, blur_r) = match step {
                1 => (27.0 * s, Weight::MEDIUM, 0.48_f32, 1u32),
                2 => (24.0 * s, Weight::MEDIUM, 0.30_f32, 2u32),
                _ => (21.0 * s, Weight::NORMAL, 0.17_f32, 2u32),
            };
            let key = LineCacheKey {
                idx,
                text: line.text.clone(),
                px_x10: (px * 10.0).round() as u32,
                max_w: max_w_u32,
                blur_r,
            };
            let cached = self.line_cache.entry(key).or_insert_with(|| {
                rasterize_vinyl_line(
                    font_system,
                    swash_cache,
                    &line.text,
                    px.max(13.0),
                    weight,
                    max_w,
                    blur_r,
                )
            });
            let y0 = bottom_edge.round() as i32;
            composite_mask_bgra(
                bgra,
                frame_w,
                frame_h,
                &cached.alpha,
                cached.w,
                cached.h,
                col_x,
                y0,
                [238, 240, 246],
                alpha,
            );
            bottom_edge += cached.main_h + gap_normal;
        }
    }
}

fn rasterize_vinyl_line(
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

fn apply_multiline_wipe_mask(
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

fn build_shadow_pixmap(box_sz: u32, disc_sz: f32) -> Option<Pixmap> {
    let mut pm = Pixmap::new(box_sz, box_sz)?;
    let bc = box_sz as f32 * 0.5;
    let half = disc_sz * 0.5;
    for (expand, alpha) in [(1.06, 28u8), (1.03, 42u8), (1.0, 62u8)] {
        let mut pb = PathBuilder::new();
        pb.push_circle(bc, bc + disc_sz * 0.022, half * expand);
        if let Some(sh) = pb.finish() {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(0, 0, 0, alpha);
            pm.fill_path(&sh, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
    Some(pm)
}

fn build_sheen_pixmap(box_sz: u32, disc_sz: f32) -> Option<Pixmap> {
    let mut pm = Pixmap::new(box_sz, box_sz)?;
    let bw = box_sz as usize;
    let bc = box_sz as f32 * 0.5;
    let half = disc_sz * 0.5;
    let outer_r = half * 0.965;
    let inner_r = half * 0.41;
    let data = pm.data_mut();
    for y in 0..bw {
        let dy = y as f32 - bc;
        for x in 0..bw {
            let dx = x as f32 - bc;
            let r = (dx * dx + dy * dy).sqrt();
            if r < inner_r || r > outer_r {
                continue;
            }
            let ang = dy.atan2(dx);
            let lobe = (2.0 * (ang + 0.72)).cos().max(0.0).powf(5.0);
            if lobe <= 0.01 {
                continue;
            }
            let edge_fade = ((r - inner_r) / (outer_r * 0.08))
                .min((outer_r - r) / (outer_r * 0.08))
                .clamp(0.0, 1.0);
            let a = (lobe * edge_fade * 0.14 * 255.0).round().clamp(0.0, 255.0) as u8;
            if a == 0 {
                continue;
            }
            let i = (y * bw + x) * 4;
            data[i] = a;
            data[i + 1] = a;
            data[i + 2] = a;
            data[i + 3] = a;
        }
    }
    Some(pm)
}

fn build_vinyl_disc(diameter: u32, accent: [u8; 3], cover: Option<&Pixmap>) -> Option<Pixmap> {
    let mut pm = Pixmap::new(diameter, diameter)?;
    let size = diameter as f32;
    let c = size * 0.5;
    let r = c - 2.0;

    let mut pb = PathBuilder::new();
    pb.push_circle(c, c, r);
    if let Some(circle) = pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(12, 12, 16, 255);
        pm.fill_path(
            &circle,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    let groove_count = 40usize;
    let r_inner = r * 0.43;
    let r_outer = r * 0.965;
    for i in 0..groove_count {
        let t = i as f32 / groove_count as f32;
        let gr = r_inner + (r_outer - r_inner) * t;
        let mut gpb = PathBuilder::new();
        gpb.push_circle(c, c, gr);
        if let Some(path) = gpb.finish() {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            let lum = if i % 4 == 0 { 42u8 } else { 25u8 };
            let alpha = if i % 4 == 0 { 88u8 } else { 58u8 };
            paint.set_color_rgba8(lum, lum, lum.saturating_add(5), alpha);
            let stroke = Stroke {
                width: (size / 540.0).max(0.75),
                ..Default::default()
            };
            pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    let mut rim_pb = PathBuilder::new();
    rim_pb.push_circle(c, c, r - 1.0);
    if let Some(rim) = rim_pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(220, 224, 236, 44);
        let stroke = Stroke {
            width: 1.4,
            ..Default::default()
        };
        pm.stroke_path(&rim, &paint, &stroke, Transform::identity(), None);
    }

    let label_r = r * 0.39;
    let mut label_pb = PathBuilder::new();
    label_pb.push_circle(c, c, label_r);
    if let Some(label_path) = label_pb.finish() {
        if let Some(cov) = cover {
            let label_d = label_r * 2.0;
            let sx = label_d / cov.width().max(1) as f32;
            let sy = label_d / cov.height().max(1) as f32;
            let s = sx.max(sy);
            let tx = c - (cov.width() as f32 * s) * 0.5;
            let ty = c - (cov.height() as f32 * s) * 0.5;
            let pat = Pattern::new(
                cov.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bilinear,
                1.0,
                Transform::from_scale(s, s).post_translate(tx, ty),
            );
            let paint = Paint {
                shader: pat,
                anti_alias: true,
                ..Default::default()
            };
            pm.fill_path(
                &label_path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        } else {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(accent[0], accent[1], accent[2], 240);
            pm.fill_path(
                &label_path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    let mut border_pb = PathBuilder::new();
    border_pb.push_circle(c, c, label_r);
    if let Some(border) = border_pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(18, 18, 22, 190);
        let stroke = Stroke {
            width: 2.0,
            ..Default::default()
        };
        pm.stroke_path(&border, &paint, &stroke, Transform::identity(), None);
    }

    let mut collar_pb = PathBuilder::new();
    collar_pb.push_circle(c, c, (label_r * 0.14).max(5.0));
    if let Some(collar) = collar_pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(232, 234, 240, 225);
        pm.fill_path(
            &collar,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    let mut hole_pb = PathBuilder::new();
    hole_pb.push_circle(c, c, (label_r * 0.065).max(2.5));
    if let Some(hole) = hole_pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(12, 12, 16, 255);
        pm.fill_path(
            &hole,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    Some(pm)
}

pub(super) fn apply_vinyl_vignette(bgra: &mut [u8], w: u32, h: u32) {
    let wf = w.max(1) as f32;
    let hf = h.max(1) as f32;
    for y in 0..h {
        let ny = (y as f32 / hf) * 2.0 - 1.0;
        let row = (y as usize) * (w as usize) * 4;
        for x in 0..w {
            let nx = (x as f32 / wf) * 2.0 - 1.0;
            let d2 = (nx * nx * 0.72 + ny * ny * 0.85).clamp(0.0, 1.4);
            let dim = (0.62 - d2 * 0.28).clamp(0.24, 0.62);
            let i = row + (x as usize) * 4;
            bgra[i] = (bgra[i] as f32 * dim) as u8;
            bgra[i + 1] = (bgra[i + 1] as f32 * dim) as u8;
            bgra[i + 2] = (bgra[i + 2] as f32 * dim) as u8;
        }
    }
}

fn line_wipe_progress(lines: &[Line], idx: usize, line: &Line, pos_secs: f64) -> f32 {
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

#[allow(clippy::too_many_arguments)]
fn draw_sub_line(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    bgra: &mut [u8],
    frame_w: u32,
    frame_h: u32,
    text: &str,
    px: f32,
    max_w: f32,
    x: i32,
    y: i32,
    rgb: [u8; 3],
    opacity: f32,
) {
    let lh = px * 1.25;
    let mut buf = Buffer::new(font_system, Metrics::new(px, lh));
    buf.set_wrap(Wrap::WordOrGlyph);
    buf.set_size(Some(max_w), Some(lh * 1.5));
    buf.set_text(
        text,
        &Attrs::new().family(Family::SansSerif),
        Shaping::Advanced,
        None,
    );
    buf.shape_until_scroll(font_system, false);
    let rw = max_w.ceil() as usize;
    let rh = (lh * 1.5).ceil() as usize;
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
    composite_rgba_bgra(bgra, frame_w, frame_h, &rgba, rw, rh, x, y, 1.0);
}

#[allow(clippy::too_many_arguments)]
fn composite_mask_bgra(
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
fn composite_rgba_bgra(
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
