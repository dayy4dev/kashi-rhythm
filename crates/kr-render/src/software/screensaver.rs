use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping};
use kr_core::config::{Config, ScreensaverBgMode};
use kr_core::lyrics::model::Line;
use kr_core::stage::Stage;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::software::SoftwareRenderer;
use crate::software::raster::stamp_buffer;
use crate::software::vinyl::{VinylCache, apply_vinyl_vignette};

const TITLE_BAR_H: f32 = 38.0;
const DOT_D: f32 = 12.0;
const DOT_GAP: f32 = 8.0;
const RIGHT_PAD: f32 = 16.0;

#[derive(Debug, PartialEq, Eq)]
struct BgCacheKey {
    w: u32,
    h: u32,
    mode: ScreensaverBgMode,
    bg_rgb: [u8; 3],
    cover_rev: u64,
    blur_radius: i32,
    p0: [u8; 3],
    p1: [u8; 3],
}

#[derive(Debug, PartialEq, Eq)]
struct TitleBarCacheKey {
    w: u32,
    bar_h: u32,
    scale_x100: u32,
    is_maximized: bool,
    hover_button: u8,
}

#[derive(Default)]
pub(super) struct ScreensaverCache {
    bg_key: Option<BgCacheKey>,
    bg_base: Vec<u8>,
    frame_buf: Vec<u8>,
    clock_key: (String, u32),
    clock_img: Option<(u32, u32, u32, Vec<u8>)>,
    track_key: (String, String, u32, u32),
    track_img: Option<(u32, u32, Vec<u8>)>,
    title_key: Option<TitleBarCacheKey>,
    title_text_img: Option<(i32, i32, u32, u32, Vec<u8>)>,
    lights_img: Option<(u32, u32, Vec<u8>)>,
    lyric_cfg: Option<Config>,
    vinyl: VinylCache,
}

impl ScreensaverCache {
    pub(super) fn clear_text_caches(&mut self) {
        self.clock_key.0.clear();
        self.clock_img = None;
        self.track_key.0.clear();
        self.track_img = None;
        self.title_key = None;
        self.title_text_img = None;
        self.vinyl.clear_text();
    }

    pub(super) fn clear_vinyl(&mut self) {
        self.vinyl.clear();
    }

    pub(super) fn clear_all(&mut self) {
        *self = Self::default();
    }
}

impl SoftwareRenderer {
    #[allow(clippy::too_many_arguments)]
    pub fn render_screensaver_frame(
        &mut self,
        cfg: &Config,
        lines: &[Line],
        stage: &mut Stage,
        now_secs: f64,
        pos_secs: f64,
        track_title: &str,
        track_artist: &str,
        clock_text: Option<&str>,
        beat_energy: f32,
        show_title_bar: bool,
        is_maximized: bool,
        hover_button: u8,
    ) -> (u32, u32, &[u8]) {
        let w = self.screen_w.max(1);
        let h = self.screen_h.max(1);
        self.ensure_cfg_font(&cfg.font);
        self.ensure_text_fonts(track_title);
        self.ensure_text_fonts(track_artist);
        if let Some(ref cur) = stage.cur
            && let Some(line) = lines.get(cur.idx)
        {
            self.ensure_text_fonts(&line.text);
            if !line.translation.is_empty() {
                self.ensure_text_fonts(&line.translation);
            }
        }
        if cfg.screensaver.bg_mode != ScreensaverBgMode::Vinyl {
            self.ss_cache.clear_vinyl();
        }
        let pulse = if cfg.screensaver.beat_pulse {
            beat_energy.clamp(0.0, 1.0)
        } else {
            0.0
        };

        let bg_key = BgCacheKey {
            w,
            h,
            mode: cfg.screensaver.bg_mode,
            bg_rgb: [
                cfg.screensaver.bg_color.r,
                cfg.screensaver.bg_color.g,
                cfg.screensaver.bg_color.b,
            ],
            cover_rev: self.cover_rev,
            blur_radius: cfg.card.blur_radius,
            p0: self.palette[0],
            p1: self.palette[1],
        };
        if self.decoded_cover.is_some() && self.cached_blur_radius != cfg.card.blur_radius {
            if let Some(ref decoded) = self.decoded_cover {
                let frosted = decoded.frosted_rgba(cfg.card.blur_radius);
                self.frosted_pixmap = crate::software::rgba_to_premul_pixmap(
                    crate::software::FROST_SIZE,
                    crate::software::FROST_SIZE,
                    &frosted,
                );
            }
            self.cached_blur_radius = cfg.card.blur_radius;
            self.ss_cache.bg_key = None;
        }
        if self.ss_cache.bg_key.as_ref() != Some(&bg_key) {
            self.ss_cache.bg_base = build_bg_base(
                w,
                h,
                cfg.screensaver.bg_mode,
                bg_key.bg_rgb,
                self.palette,
                self.frosted_pixmap.as_ref(),
            );
            if cfg.screensaver.bg_mode == ScreensaverBgMode::Vinyl {
                apply_vinyl_vignette(&mut self.ss_cache.bg_base, w, h);
            }
            self.ss_cache.bg_key = Some(bg_key);
        }

        let needed = (w as usize) * (h as usize) * 4;
        if self.ss_cache.frame_buf.len() != needed {
            self.ss_cache.frame_buf.resize(needed, 0);
        }
        let mut bgra = std::mem::take(&mut self.ss_cache.frame_buf);
        bgra.copy_from_slice(&self.ss_cache.bg_base);

        // Apply lightweight integer brightness lift only when beat pulse is active.
        if pulse > 0.005 {
            match cfg.screensaver.bg_mode {
                ScreensaverBgMode::Solid => {
                    let lift = (pulse * 12.0).round() as u8;
                    if lift > 0 {
                        for chunk in bgra.chunks_exact_mut(4) {
                            chunk[0] = chunk[0].saturating_add(lift);
                            chunk[1] = chunk[1].saturating_add(lift);
                            chunk[2] = chunk[2].saturating_add(lift);
                        }
                    }
                }
                ScreensaverBgMode::Gradient => {
                    let gain = (256.0 * (1.0 + pulse * 0.22)).round() as u32;
                    if gain > 256 {
                        for chunk in bgra.chunks_exact_mut(4) {
                            chunk[0] = ((chunk[0] as u32 * gain) >> 8).min(255) as u8;
                            chunk[1] = ((chunk[1] as u32 * gain) >> 8).min(255) as u8;
                            chunk[2] = ((chunk[2] as u32 * gain) >> 8).min(255) as u8;
                        }
                    }
                }
                ScreensaverBgMode::Cover | ScreensaverBgMode::Vinyl => {
                    let gain = (256.0 * (1.0 + pulse * 0.19)).round() as u32;
                    if gain > 256 {
                        for chunk in bgra.chunks_exact_mut(4) {
                            chunk[0] = ((chunk[0] as u32 * gain) >> 8).min(255) as u8;
                            chunk[1] = ((chunk[1] as u32 * gain) >> 8).min(255) as u8;
                            chunk[2] = ((chunk[2] as u32 * gain) >> 8).min(255) as u8;
                        }
                    }
                }
            }
        }

        let (drift_x, drift_y) = if cfg.screensaver.oled_drift {
            (
                ((now_secs * 0.047).sin() * 14.0).round() as i32,
                ((now_secs * 0.031).cos() * 10.0).round() as i32,
            )
        } else {
            (0, 0)
        };

        let mut ss_cfg_taken = if (cfg.screensaver.font_scale - cfg.scale).abs() > 0.001 {
            let mut slot = self.ss_cache.lyric_cfg.take();
            let needs_update = match slot.as_mut() {
                Some(cached) => {
                    let prev_scale = cached.scale;
                    cached.scale = cfg.scale;
                    let same = *cached == *cfg;
                    cached.scale = prev_scale;
                    !same
                }
                None => true,
            };
            if needs_update {
                let mut copy = cfg.clone();
                copy.scale = cfg.screensaver.font_scale;
                slot = Some(copy);
            }
            slot
        } else {
            self.ss_cache.lyric_cfg = None;
            None
        };
        let lyric_cfg = ss_cfg_taken.as_ref().unwrap_or(cfg);

        let want_idx = stage.line_to_show(lines, pos_secs);
        let cur_idx = stage.cur.as_ref().map(|e| e.idx);
        if want_idx != cur_idx {
            let eff_scale = lyric_cfg.scale * self.scale_factor;
            let main_lh = (44.0 * eff_scale).max(20.0);
            stage.advance(
                lines,
                want_idx,
                now_secs,
                w as f32,
                h as f32,
                eff_scale,
                main_lh,
                lyric_cfg,
                None,
                false,
                |line, maxw| self.measure_block(lyric_cfg, eff_scale, line, maxw),
            );
        }

        let is_vinyl = cfg.screensaver.bg_mode == ScreensaverBgMode::Vinyl;
        if is_vinyl {
            self.ss_cache.vinyl.tick(now_secs, pos_secs, want_idx);
            let disc_d = ((h as f32 * 0.60).min(w as f32 * 0.33)).round().max(140.0) as u32;
            let cx = w as f32 * 0.31 + drift_x as f32 * 0.4;
            let cy = h as f32 * 0.50 + drift_y as f32 * 0.4;
            self.ss_cache.vinyl.draw(
                &mut bgra,
                w,
                h,
                disc_d,
                self.cover_rev,
                self.palette[0],
                self.cover_pixmap.as_ref(),
                cx,
                cy,
                pulse,
            );
            let scale = self.scale_factor.max(1.0);
            self.ss_cache.vinyl.render_lyrics(
                &mut self.font_system,
                &mut self.swash_cache,
                &mut bgra,
                w,
                h,
                cfg,
                lines,
                want_idx,
                scale,
                drift_x,
                drift_y,
                self.palette,
                now_secs,
                pos_secs,
                stage.track_duration_secs,
                pulse,
            );
        } else if let Some(frame) =
            self.render_stage_lyrics(lyric_cfg, lines, stage, now_secs, pos_secs, 1.0, None)
        {
            blend_premul_bgra(
                &mut bgra,
                w,
                h,
                &frame.bgra_premul,
                frame.width,
                frame.height,
                frame.x + drift_x,
                frame.y + drift_y,
                frame.global_alpha,
            );
        }
        if ss_cfg_taken.is_some() {
            self.ss_cache.lyric_cfg = ss_cfg_taken.take();
        }

        let scale = self.scale_factor.max(1.0);
        let scale_x100 = (scale * 100.0).round() as u32;

        if cfg.screensaver.show_clock
            && let Some(clock) = clock_text
            && !clock.is_empty()
        {
            if self.ss_cache.clock_key.0 != clock || self.ss_cache.clock_key.1 != scale_x100 {
                let px = (26.0 * scale).round().max(16.0);
                let mut buf = Buffer::new(&mut self.font_system, Metrics::new(px, px * 1.2));
                buf.set_size(Some(220.0 * scale), Some(px * 1.5));
                buf.set_text(
                    clock,
                    &Attrs::new().family(Family::SansSerif),
                    Shaping::Basic,
                    None,
                );
                buf.shape_until_scroll(&mut self.font_system, false);
                let cw = buf
                    .layout_runs()
                    .map(|run| run.line_w)
                    .fold(0.0_f32, f32::max)
                    .ceil() as u32;
                let tw = cw.max(1).min((220.0 * scale).ceil() as u32);
                let th = (px * 1.8).ceil() as u32;
                let (iw, ih, img) = rasterize_text_bgra(
                    &mut self.font_system,
                    &mut self.swash_cache,
                    &buf,
                    tw,
                    th,
                    [255, 255, 255],
                    0.78,
                );
                self.ss_cache.clock_img = Some((cw.min(tw), iw, ih, img));
                self.ss_cache.clock_key = (clock.to_owned(), scale_x100);
            }
            if let Some((cw, tw, th, ref img)) = self.ss_cache.clock_img {
                let x = (w as i32) - cw as i32 - (32.0 * scale).round() as i32 + drift_x;
                let y_base = if show_title_bar { 50.0 } else { 28.0 };
                let y = (y_base * scale).round() as i32 + drift_y;
                blend_premul_bgra(&mut bgra, w, h, img, tw, th, x, y, 255);
            }
        }

        if cfg.screensaver.show_track && !track_title.is_empty() {
            if self.ss_cache.track_key.0 != track_title
                || self.ss_cache.track_key.1 != track_artist
                || self.ss_cache.track_key.2 != w
                || self.ss_cache.track_key.3 != scale_x100
            {
                let label = if track_artist.is_empty() {
                    track_title.to_owned()
                } else {
                    format!("{track_title}  -  {track_artist}")
                };
                let px = (17.0 * scale).round().max(13.0);
                let max_w = (w as f32 * 0.65).max(200.0);
                let mut buf = Buffer::new(&mut self.font_system, Metrics::new(px, px * 1.3));
                buf.set_size(Some(max_w), Some(px * 1.6));
                buf.set_text(
                    &label,
                    &Attrs::new().family(Family::SansSerif),
                    Shaping::Advanced,
                    None,
                );
                buf.shape_until_scroll(&mut self.font_system, false);
                let tw = max_w.ceil().min(w as f32) as u32;
                let th = (px * 1.9).ceil() as u32;
                self.ss_cache.track_img = Some(rasterize_text_bgra(
                    &mut self.font_system,
                    &mut self.swash_cache,
                    &buf,
                    tw,
                    th,
                    [255, 255, 255],
                    0.72,
                ));
                self.ss_cache.track_key = (
                    track_title.to_owned(),
                    track_artist.to_owned(),
                    w,
                    scale_x100,
                );
            }
            if let Some((tw, th, ref img)) = self.ss_cache.track_img {
                let x = (32.0 * scale).round() as i32 + drift_x;
                let y = (h as i32) - (52.0 * scale).round() as i32 + drift_y;
                blend_premul_bgra(&mut bgra, w, h, img, tw, th, x, y, 255);
            }
        }

        if show_title_bar {
            let bar_h = (TITLE_BAR_H * scale).round().max(24.0) as u32;
            let draw_h = bar_h.min(h);
            // Subtle fading scrim so centered title and traffic lights read over bright covers.
            for y in 0..draw_h {
                let t = 1.0 - (y as f32 / draw_h.max(1) as f32);
                let alpha = (t * t * 0.22 * 255.0).round() as u32;
                if alpha == 0 {
                    continue;
                }
                let inv = 255 - alpha;
                let row = (y as usize) * (w as usize) * 4;
                for x in 0..w as usize {
                    let di = row + x * 4;
                    bgra[di] = ((bgra[di] as u32 * inv + 127) / 255) as u8;
                    bgra[di + 1] = ((bgra[di + 1] as u32 * inv + 127) / 255) as u8;
                    bgra[di + 2] = ((bgra[di + 2] as u32 * inv + 127) / 255) as u8;
                }
            }

            let tkey = TitleBarCacheKey {
                w,
                bar_h: draw_h,
                scale_x100,
                is_maximized,
                hover_button,
            };
            if self.ss_cache.title_key.as_ref() != Some(&tkey) {
                let px = (12.5 * scale).round().max(11.0);
                let mut buf = Buffer::new(&mut self.font_system, Metrics::new(px, px * 1.25));
                buf.set_size(Some((w as f32 * 0.5).max(160.0)), Some(bar_h as f32));
                buf.set_text(
                    "Kashi Rhythm Stage",
                    &Attrs::new().family(Family::SansSerif),
                    Shaping::Basic,
                    None,
                );
                buf.shape_until_scroll(&mut self.font_system, false);
                let text_w = buf
                    .layout_runs()
                    .map(|run| run.line_w)
                    .fold(0.0_f32, f32::max);
                let tw = (text_w.ceil() as u32 + 12).min(w);
                let th = draw_h;
                let (iw, ih, img) = rasterize_text_bgra(
                    &mut self.font_system,
                    &mut self.swash_cache,
                    &buf,
                    tw,
                    th,
                    [237, 237, 237],
                    0.84,
                );
                let ox = (((w as f32) - text_w) * 0.5).round() as i32;
                let oy = (((bar_h as f32) - px * 1.2) * 0.5).round() as i32;
                self.ss_cache.title_text_img = Some((ox, oy, iw, ih, img));
                self.ss_cache.lights_img =
                    build_traffic_lights_bgra(w, draw_h, scale, is_maximized, hover_button);
                self.ss_cache.title_key = Some(tkey);
            }

            if let Some((ox, oy, tw, th, ref img)) = self.ss_cache.title_text_img {
                blend_premul_bgra(&mut bgra, w, h, img, tw, th, ox, oy, 255);
            }
            if let Some((lw, lh, ref img)) = self.ss_cache.lights_img {
                blend_premul_bgra(&mut bgra, w, h, img, lw, lh, (w - lw) as i32, 0, 255);
            }
        }

        self.ss_cache.frame_buf = bgra;
        (w, h, &self.ss_cache.frame_buf)
    }
}

fn build_bg_base(
    w: u32,
    h: u32,
    mode: ScreensaverBgMode,
    bg_rgb: [u8; 3],
    palette: [[u8; 3]; 3],
    frosted: Option<&Pixmap>,
) -> Vec<u8> {
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    match mode {
        ScreensaverBgMode::Solid => {
            let px = [bg_rgb[2], bg_rgb[1], bg_rgb[0], 255u8];
            for chunk in bgra.chunks_exact_mut(4) {
                chunk.copy_from_slice(&px);
            }
        }
        ScreensaverBgMode::Gradient => {
            let p0 = palette[0];
            let p1 = palette[1];
            let c0 = [
                p0[0] as f32 * 0.30,
                p0[1] as f32 * 0.30,
                p0[2] as f32 * 0.30,
            ];
            let c1 = [
                p1[0] as f32 * 0.22,
                p1[1] as f32 * 0.22,
                p1[2] as f32 * 0.22,
            ];
            let wf = (w - 1).max(1) as f32;
            let hf = (h - 1).max(1) as f32;
            for y in 0..h {
                let ty = y as f32 / hf;
                let row_off = (y as usize) * (w as usize) * 4;
                for x in 0..w {
                    let t = (x as f32 / wf * 0.45 + ty * 0.55).clamp(0.0, 1.0);
                    let r = (c0[0] + (c1[0] - c0[0]) * t).round().clamp(0.0, 255.0) as u8;
                    let g = (c0[1] + (c1[1] - c0[1]) * t).round().clamp(0.0, 255.0) as u8;
                    let b = (c0[2] + (c1[2] - c0[2]) * t).round().clamp(0.0, 255.0) as u8;
                    let i = row_off + (x as usize) * 4;
                    bgra[i] = b;
                    bgra[i + 1] = g;
                    bgra[i + 2] = r;
                    bgra[i + 3] = 255;
                }
            }
        }
        ScreensaverBgMode::Cover | ScreensaverBgMode::Vinyl => {
            if let Some(frost) = frosted {
                let fw = frost.width() as usize;
                let fh = frost.height() as usize;
                let src = frost.data();
                let sx_step = (fw.saturating_sub(1) as f32) / (w.saturating_sub(1).max(1) as f32);
                let sy_step = (fh.saturating_sub(1) as f32) / (h.saturating_sub(1).max(1) as f32);
                // Bilinear cover-fit with dark scrim so lyrics keep smooth contrast.
                let cover_gain = 0.42_f32;
                for y in 0..h {
                    let fy = (y as f32) * sy_step;
                    let y0 = (fy.floor() as usize).min(fh.saturating_sub(1));
                    let y1 = (y0 + 1).min(fh.saturating_sub(1));
                    let ty = fy - y0 as f32;
                    let row0 = y0 * fw * 4;
                    let row1 = y1 * fw * 4;
                    let drow = (y as usize) * (w as usize) * 4;
                    for x in 0..w {
                        let fx = (x as f32) * sx_step;
                        let x0 = (fx.floor() as usize).min(fw.saturating_sub(1));
                        let x1 = (x0 + 1).min(fw.saturating_sub(1));
                        let tx = fx - x0 as f32;
                        let i00 = row0 + x0 * 4;
                        let i10 = row0 + x1 * 4;
                        let i01 = row1 + x0 * 4;
                        let i11 = row1 + x1 * 4;
                        let w00 = (1.0 - tx) * (1.0 - ty);
                        let w10 = tx * (1.0 - ty);
                        let w01 = (1.0 - tx) * ty;
                        let w11 = tx * ty;
                        let r = (src[i00] as f32 * w00
                            + src[i10] as f32 * w10
                            + src[i01] as f32 * w01
                            + src[i11] as f32 * w11)
                            * cover_gain;
                        let g = (src[i00 + 1] as f32 * w00
                            + src[i10 + 1] as f32 * w10
                            + src[i01 + 1] as f32 * w01
                            + src[i11 + 1] as f32 * w11)
                            * cover_gain;
                        let b = (src[i00 + 2] as f32 * w00
                            + src[i10 + 2] as f32 * w10
                            + src[i01 + 2] as f32 * w01
                            + src[i11 + 2] as f32 * w11)
                            * cover_gain;
                        let di = drow + (x as usize) * 4;
                        bgra[di] = b.round().clamp(0.0, 255.0) as u8;
                        bgra[di + 1] = g.round().clamp(0.0, 255.0) as u8;
                        bgra[di + 2] = r.round().clamp(0.0, 255.0) as u8;
                        bgra[di + 3] = 255;
                    }
                }
            } else {
                let px = [bg_rgb[2], bg_rgb[1], bg_rgb[0], 255u8];
                for chunk in bgra.chunks_exact_mut(4) {
                    chunk.copy_from_slice(&px);
                }
            }
        }
    }
    bgra
}

fn rasterize_text_bgra(
    font_system: &mut cosmic_text::FontSystem,
    swash_cache: &mut cosmic_text::SwashCache,
    buf: &Buffer,
    tw: u32,
    th: u32,
    rgb: [u8; 3],
    opacity: f32,
) -> (u32, u32, Vec<u8>) {
    let mut out = vec![0u8; (tw as usize) * (th as usize) * 4];
    stamp_buffer(
        font_system,
        swash_cache,
        buf,
        0,
        0,
        tw as usize,
        th as usize,
        rgb,
        opacity,
        None,
        &mut out,
    );
    // `stamp_buffer` outputs premultiplied RGBA; convert to BGRA once when cached.
    for px in out.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    (tw, th, out)
}

fn build_traffic_lights_bgra(
    w: u32,
    bar_h: u32,
    scale: f32,
    is_maximized: bool,
    hover_button: u8,
) -> Option<(u32, u32, Vec<u8>)> {
    let dot_d = DOT_D * scale;
    let dot_gap = DOT_GAP * scale;
    let group_w = dot_d * 3.0 + dot_gap * 2.0;
    let pad_w = (group_w + RIGHT_PAD * scale + 16.0 * scale).ceil() as u32;
    if pad_w == 0 || bar_h == 0 || pad_w > w {
        return None;
    }
    let mut pm = Pixmap::new(pad_w, bar_h)?;
    let right = pad_w as f32 - RIGHT_PAD * scale;
    let cy = (bar_h as f32) * 0.5;
    let r = dot_d * 0.5;
    let min_x = right - group_w + r;
    let max_x = min_x + dot_d + dot_gap;
    let close_x = max_x + dot_d + dot_gap;

    let draw_circle = |pm: &mut Pixmap, cx: f32, fill: [u8; 3], ring: [u8; 3]| {
        if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(fill[0], fill[1], fill[2], 255));
            paint.anti_alias = true;
            pm.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
            let mut rpaint = Paint::default();
            rpaint.set_color(Color::from_rgba8(ring[0], ring[1], ring[2], 255));
            rpaint.anti_alias = true;
            let stroke = Stroke {
                width: (0.7 * scale).max(0.6),
                ..Stroke::default()
            };
            pm.stroke_path(&path, &rpaint, &stroke, Transform::identity(), None);
        }
    };

    draw_circle(&mut pm, min_x, [0xFE, 0xBC, 0x2E], [0xD8, 0x9E, 0x24]);
    if hover_button == 1 {
        let mut pb = PathBuilder::new();
        pb.move_to(min_x - 3.2 * scale, cy);
        pb.line_to(min_x + 3.2 * scale, cy);
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(0x99, 0x57, 0x00, 255));
            paint.anti_alias = true;
            let stroke = Stroke {
                width: 1.3 * scale,
                ..Stroke::default()
            };
            pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    draw_circle(&mut pm, max_x, [0x28, 0xC8, 0x40], [0x1A, 0xAB, 0x29]);
    if hover_button == 2 {
        let d = 2.6 * scale;
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(0x00, 0x65, 0x00, 255));
        paint.anti_alias = true;
        if is_maximized {
            let stroke = Stroke {
                width: 1.25 * scale,
                ..Stroke::default()
            };
            let mut pb = PathBuilder::new();
            pb.move_to(max_x - d, cy - 0.5 * scale);
            pb.line_to(max_x - 0.5 * scale, cy - d);
            pb.move_to(max_x + d, cy + 0.5 * scale);
            pb.line_to(max_x + 0.5 * scale, cy + d);
            if let Some(path) = pb.finish() {
                pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            }
        } else {
            let mut t1 = PathBuilder::new();
            t1.move_to(max_x - d, cy - d + 0.4 * scale);
            t1.line_to(max_x - d + 3.2 * scale, cy - d + 0.4 * scale);
            t1.line_to(max_x - d, cy - d + 3.6 * scale);
            t1.close();
            if let Some(path) = t1.finish() {
                pm.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
            let mut t2 = PathBuilder::new();
            t2.move_to(max_x + d, cy + d - 0.4 * scale);
            t2.line_to(max_x + d - 3.2 * scale, cy + d - 0.4 * scale);
            t2.line_to(max_x + d, cy + d - 3.6 * scale);
            t2.close();
            if let Some(path) = t2.finish() {
                pm.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
    }

    draw_circle(&mut pm, close_x, [0xFF, 0x5F, 0x57], [0xE0, 0x44, 0x3E]);
    if hover_button == 3 {
        let d = 2.5 * scale;
        let mut pb = PathBuilder::new();
        pb.move_to(close_x - d, cy - d);
        pb.line_to(close_x + d, cy + d);
        pb.move_to(close_x + d, cy - d);
        pb.line_to(close_x - d, cy + d);
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(0x4D, 0x00, 0x00, 255));
            paint.anti_alias = true;
            let stroke = Stroke {
                width: 1.3 * scale,
                ..Stroke::default()
            };
            pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    let mut bgra = pm.take();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Some((pad_w, bar_h, bgra))
}

#[allow(clippy::too_many_arguments)]
fn blend_premul_bgra(
    dst: &mut [u8],
    dw: u32,
    dh: u32,
    src: &[u8],
    sw: u32,
    sh: u32,
    ox: i32,
    oy: i32,
    global_alpha: u8,
) {
    if global_alpha == 0 {
        return;
    }
    let ga = global_alpha as u32;
    let x0 = ox.max(0);
    let y0 = oy.max(0);
    let x1 = (ox + sw as i32).min(dw as i32);
    let y1 = (oy + sh as i32).min(dh as i32);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for y in y0..y1 {
        let sy = (y - oy) as usize;
        let srow = sy * (sw as usize) * 4;
        let drow = (y as usize) * (dw as usize) * 4;
        for x in x0..x1 {
            let sx = (x - ox) as usize;
            let si = srow + sx * 4;
            let sa = (src[si + 3] as u32 * ga + 127) / 255;
            if sa == 0 {
                continue;
            }
            let sb = (src[si] as u32 * ga + 127) / 255;
            let sg = (src[si + 1] as u32 * ga + 127) / 255;
            let sr = (src[si + 2] as u32 * ga + 127) / 255;
            let inv = 255 - sa;
            let di = drow + (x as usize) * 4;
            dst[di] = (sb + (dst[di] as u32 * inv + 127) / 255).min(255) as u8;
            dst[di + 1] = (sg + (dst[di + 1] as u32 * inv + 127) / 255).min(255) as u8;
            dst[di + 2] = (sr + (dst[di + 2] as u32 * inv + 127) / 255).min(255) as u8;
            dst[di + 3] = 255;
        }
    }
}
