use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping};
use kr_core::config::{Config, ScreensaverBgMode};
use kr_core::lyrics::model::Line;
use kr_core::stage::Stage;

use crate::software::SoftwareRenderer;
use crate::software::raster::stamp_buffer;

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
    ) -> (u32, u32, Vec<u8>) {
        let w = self.screen_w.max(1);
        let h = self.screen_h.max(1);
        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        let pulse = if cfg.screensaver.beat_pulse {
            beat_energy.clamp(0.0, 1.0)
        } else {
            0.0
        };

        match cfg.screensaver.bg_mode {
            ScreensaverBgMode::Solid => {
                let c = cfg.screensaver.bg_color;
                let lift = (pulse * 12.0).round() as u8;
                let px = [
                    c.b.saturating_add(lift),
                    c.g.saturating_add(lift),
                    c.r.saturating_add(lift),
                    255u8,
                ];
                for chunk in bgra.chunks_exact_mut(4) {
                    chunk.copy_from_slice(&px);
                }
            }
            ScreensaverBgMode::Gradient => {
                let p0 = self.palette[0];
                let p1 = self.palette[1];
                let gain = 1.0 + pulse * 0.22;
                let c0 = [
                    p0[0] as f32 * 0.30 * gain,
                    p0[1] as f32 * 0.30 * gain,
                    p0[2] as f32 * 0.30 * gain,
                ];
                let c1 = [
                    p1[0] as f32 * 0.22 * gain,
                    p1[1] as f32 * 0.22 * gain,
                    p1[2] as f32 * 0.22 * gain,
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
            ScreensaverBgMode::Cover => {
                if let Some(ref frost) = self.frosted_pixmap {
                    let fw = frost.width();
                    let fh = frost.height();
                    let src = frost.data();
                    let scale_x = fw as f32 / w as f32;
                    let scale_y = fh as f32 / h as f32;
                    // Cover-fit with dark scrim so lyrics keep crisp contrast.
                    let cover_gain = 0.42 + pulse * 0.08;
                    for y in 0..h {
                        let sy = ((y as f32 * scale_y) as u32).min(fh.saturating_sub(1));
                        let srow = (sy as usize) * (fw as usize) * 4;
                        let drow = (y as usize) * (w as usize) * 4;
                        for x in 0..w {
                            let sx = ((x as f32 * scale_x) as u32).min(fw.saturating_sub(1));
                            let si = srow + (sx as usize) * 4;
                            let r = (src[si] as f32 * cover_gain).round().min(255.0) as u8;
                            let g = (src[si + 1] as f32 * cover_gain).round().min(255.0) as u8;
                            let b = (src[si + 2] as f32 * cover_gain).round().min(255.0) as u8;
                            let di = drow + (x as usize) * 4;
                            bgra[di] = b;
                            bgra[di + 1] = g;
                            bgra[di + 2] = r;
                            bgra[di + 3] = 255;
                        }
                    }
                } else {
                    let c = cfg.screensaver.bg_color;
                    let px = [c.b, c.g, c.r, 255u8];
                    for chunk in bgra.chunks_exact_mut(4) {
                        chunk.copy_from_slice(&px);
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

        let ss_cfg = if (cfg.screensaver.font_scale - cfg.scale).abs() > 0.001 {
            let mut copy = cfg.clone();
            copy.scale = cfg.screensaver.font_scale;
            Some(copy)
        } else {
            None
        };
        let lyric_cfg = ss_cfg.as_ref().unwrap_or(cfg);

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

        if let Some(frame) =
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

        let scale = self.scale_factor.max(1.0);
        if cfg.screensaver.show_clock
            && let Some(clock) = clock_text
            && !clock.is_empty()
        {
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
            let x = (w as i32) - (116.0 * scale).round() as i32 + drift_x;
            let y = (28.0 * scale).round() as i32 + drift_y;
            stamp_rgba_text_on_bgra(
                &mut bgra,
                w,
                h,
                &mut self.font_system,
                &mut self.swash_cache,
                &buf,
                x,
                y,
                [255, 255, 255],
                0.78,
            );
        }

        if cfg.screensaver.show_track && !track_title.is_empty() {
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
            let x = (32.0 * scale).round() as i32 + drift_x;
            let y = (h as i32) - (52.0 * scale).round() as i32 + drift_y;
            stamp_rgba_text_on_bgra(
                &mut bgra,
                w,
                h,
                &mut self.font_system,
                &mut self.swash_cache,
                &buf,
                x,
                y,
                [255, 255, 255],
                0.72,
            );
        }

        (w, h, bgra)
    }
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

#[allow(clippy::too_many_arguments)]
fn stamp_rgba_text_on_bgra(
    bgra: &mut [u8],
    dw: u32,
    dh: u32,
    font_system: &mut cosmic_text::FontSystem,
    swash_cache: &mut cosmic_text::SwashCache,
    buf: &Buffer,
    ox: i32,
    oy: i32,
    rgb: [u8; 3],
    opacity: f32,
) {
    let tw = 420u32.min(dw);
    let th = 64u32.min(dh);
    let mut tmp = vec![0u8; (tw as usize) * (th as usize) * 4];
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
        &mut tmp,
    );
    // `stamp_buffer` outputs premultiplied RGBA; swap R/B on the fly while blending into BGRA.
    let x0 = ox.max(0);
    let y0 = oy.max(0);
    let x1 = (ox + tw as i32).min(dw as i32);
    let y1 = (oy + th as i32).min(dh as i32);
    for y in y0..y1 {
        let sy = (y - oy) as usize;
        let srow = sy * (tw as usize) * 4;
        let drow = (y as usize) * (dw as usize) * 4;
        for x in x0..x1 {
            let sx = (x - ox) as usize;
            let si = srow + sx * 4;
            let sa = tmp[si + 3] as u32;
            if sa == 0 {
                continue;
            }
            let sr = tmp[si] as u32;
            let sg = tmp[si + 1] as u32;
            let sb = tmp[si + 2] as u32;
            let inv = 255 - sa;
            let di = drow + (x as usize) * 4;
            bgra[di] = (sb + (bgra[di] as u32 * inv + 127) / 255).min(255) as u8;
            bgra[di + 1] = (sg + (bgra[di + 1] as u32 * inv + 127) / 255).min(255) as u8;
            bgra[di + 2] = (sr + (bgra[di + 2] as u32 * inv + 127) / 255).min(255) as u8;
            bgra[di + 3] = 255;
        }
    }
}
