mod disc;
mod text;

use std::collections::HashMap;
use std::f32::consts::TAU;

use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::config::{Config, Position};
use kr_core::lyrics::model::Line;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

use crate::stage_render::interlude::draw_interlude;
pub(super) use disc::apply_vinyl_vignette;
use disc::{build_shadow_pixmap, build_sheen_pixmap, build_vinyl_disc};
use text::{
    CachedVinylLine, CachedVinylSub, apply_multiline_wipe_mask, composite_mask_bgra,
    composite_rgba_bgra, line_wipe_progress, rasterize_vinyl_line, rasterize_vinyl_text,
};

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

#[derive(Debug, Clone, PartialEq, Eq)]
struct SubTextKey {
    text: String,
    px_x10: u32,
    max_w: u32,
}

#[derive(Default)]
pub(super) struct VinylCache {
    disc_key: Option<(u32, u64, [u8; 3])>,
    disc_pixmap: Option<Pixmap>,
    overlay_key: Option<u32>,
    shadow_pixmap: Option<Pixmap>,
    sheen_pixmap: Option<Pixmap>,
    work_pixmap: Option<Pixmap>,
    interlude_pixmap: Option<Pixmap>,
    last_layout_sig: Option<(usize, u32, u32, u64)>,
    line_cache: HashMap<LineCacheKey, CachedVinylLine>,
    romaji_cache: Option<(SubTextKey, CachedVinylSub)>,
    tr_cache: Option<(SubTextKey, CachedVinylSub)>,
    wipe_scratch: Vec<u8>,
    angle_rad: f32,
    velocity: f32,
    scroll_idx: Option<f32>,
    last_now: Option<f64>,
    last_pos: Option<f64>,
}

impl VinylCache {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn clear_text(&mut self) {
        self.last_layout_sig = None;
        self.line_cache.clear();
        self.romaji_cache = None;
        self.tr_cache = None;
    }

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
        track_duration_secs: Option<f64>,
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
        let gap_active = 34.0 * s;
        let gap_normal = 22.0 * s;

        let mut sig_hash = 0xcbf2_9ce4_8422_2325_u64;
        if let Some(first) = lines.first() {
            for b in first
                .text
                .bytes()
                .chain(first.time_secs.to_bits().to_le_bytes())
            {
                sig_hash = (sig_hash ^ b as u64).wrapping_mul(0x0100_0000_01b3);
            }
        }
        if let Some(last) = lines.last() {
            for b in last
                .text
                .bytes()
                .chain(last.time_secs.to_bits().to_le_bytes())
            {
                sig_hash = (sig_hash ^ b as u64).wrapping_mul(0x0100_0000_01b3);
            }
        }
        let layout_sig = (lines.len(), max_w_u32, (s * 100.0).round() as u32, sig_hash);
        if self.last_layout_sig != Some(layout_sig) {
            self.line_cache.clear();
            self.last_layout_sig = Some(layout_sig);
        }

        if self.line_cache.len() > LINE_CACHE_CAP {
            self.line_cache.retain(|k, _| k.idx.abs_diff(cur) <= 5);
            while self.line_cache.len() > LINE_CACHE_CAP {
                let Some(furthest) = self
                    .line_cache
                    .keys()
                    .max_by_key(|k| k.idx.abs_diff(cur))
                    .cloned()
                else {
                    break;
                };
                self.line_cache.remove(&furthest);
            }
        }

        let active_ink_top: i32;
        let active_ink_bottom: i32;
        let cur_line = &lines[cur];
        let sub_gap = (14.0 * s).round() as i32;
        let sub_px = (17.0 * s).max(11.0);
        let sub_px_x10 = (sub_px * 10.0).round() as u32;
        let line_has_text = !cur_line.text.trim().is_empty();
        let romaji_text = if line_has_text && cfg.romaji.enabled {
            cur_line.romaji.trim()
        } else {
            ""
        };
        let tr_text = if line_has_text && cfg.translation.enabled {
            cur_line.translation.trim()
        } else {
            ""
        };
        let romaji_h = update_sub_cache(
            &mut self.romaji_cache,
            font_system,
            swash_cache,
            romaji_text,
            sub_px,
            sub_px_x10,
            max_w,
            max_w_u32,
            [215, 220, 232],
            0.76,
            sub_gap,
        );
        let tr_h = update_sub_cache(
            &mut self.tr_cache,
            font_system,
            swash_cache,
            tr_text,
            sub_px,
            sub_px_x10,
            max_w,
            max_w_u32,
            [210, 214, 224],
            0.68,
            sub_gap,
        );

        if cur_line.text.trim().is_empty() {
            let iw = (156.0 * s).ceil() as u32;
            let ih = (84.0 * s).ceil() as u32;
            let active_half_h = ih as f32 * 0.5;
            active_ink_top = (center_y - active_half_h).round() as i32;
            active_ink_bottom = (center_y + active_half_h).round() as i32;
            let needs_new = self
                .interlude_pixmap
                .as_ref()
                .is_none_or(|p| p.width() != iw || p.height() != ih);
            if needs_new {
                self.interlude_pixmap = Pixmap::new(iw, ih);
            }
            if let Some(ipm) = self.interlude_pixmap.as_mut() {
                ipm.fill(tiny_skia::Color::TRANSPARENT);
                draw_interlude(
                    ipm,
                    Transform::from_translate(18.0 * s, ih as f32 * 0.5),
                    cfg.interlude_style,
                    Position::Left,
                    lines,
                    cur,
                    cur_line,
                    palette,
                    now_secs,
                    pos_secs,
                    track_duration_secs,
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
            let active_half_h = cached.main_h * 0.5;
            let y0 = (center_y - active_half_h).round() as i32;
            active_ink_top = y0 + cached.ink_top as i32;
            active_ink_bottom = y0 + cached.ink_bottom as i32;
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

            if let Some((_, ref r)) = self.romaji_cache {
                composite_rgba_bgra(
                    bgra,
                    frame_w,
                    frame_h,
                    &r.rgba,
                    r.w,
                    r.h,
                    col_x,
                    active_ink_top - sub_gap - r.ink_bottom as i32,
                    1.0,
                );
            }
            if let Some((_, ref tr)) = self.tr_cache {
                composite_rgba_bgra(
                    bgra,
                    frame_w,
                    frame_h,
                    &tr.rgba,
                    tr.w,
                    tr.h,
                    col_x,
                    active_ink_bottom + sub_gap - tr.ink_top as i32,
                    1.0,
                );
            }
        }
        let mut top_edge = active_ink_top as f32 - romaji_h - gap_active;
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
            let y0 = if step == 1 {
                top_edge.round() as i32 - cached.ink_bottom as i32
            } else {
                (top_edge - cached.main_h).round() as i32
            };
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
            top_edge = y0 as f32 - gap_normal;
        }

        let mut bottom_edge = active_ink_bottom as f32 + tr_h + gap_active;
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
            let y0 = if step == 1 {
                bottom_edge.round() as i32 - cached.ink_top as i32
            } else {
                bottom_edge.round() as i32
            };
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
            bottom_edge = y0 as f32 + cached.main_h + gap_normal;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_sub_cache(
    slot: &mut Option<(SubTextKey, CachedVinylSub)>,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    text: &str,
    px: f32,
    px_x10: u32,
    max_w: f32,
    max_w_u32: u32,
    rgb: [u8; 3],
    opacity: f32,
    gap: i32,
) -> f32 {
    if text.is_empty() {
        *slot = None;
        return 0.0;
    }
    let needs_build = slot
        .as_ref()
        .is_none_or(|(k, _)| k.text != text || k.px_x10 != px_x10 || k.max_w != max_w_u32);
    if needs_build {
        let key = SubTextKey {
            text: text.to_owned(),
            px_x10,
            max_w: max_w_u32,
        };
        let built = rasterize_vinyl_text(font_system, swash_cache, text, px, max_w, rgb, opacity);
        *slot = Some((key, built));
    }
    slot.as_ref()
        .map_or(0.0, |(_, b)| (b.ink_bottom - b.ink_top) as f32 + gap as f32)
}
