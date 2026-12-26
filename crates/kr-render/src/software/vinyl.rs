use std::f32::consts::TAU;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap};
use kr_core::config::Config;
use kr_core::lyrics::model::Line;
use tiny_skia::{
    FillRule, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, PixmapPaint, SpreadMode, Stroke,
    Transform,
};

use crate::software::raster::stamp_buffer;

const TARGET_SPIN_RAD_PER_SEC: f32 = 0.85;
const INERTIA_RATE: f32 = 2.4;

#[derive(Default)]
pub(super) struct VinylCache {
    disc_key: Option<(u32, u64, [u8; 3])>,
    disc_pixmap: Option<Pixmap>,
    angle_rad: f32,
    velocity: f32,
    last_now: Option<f64>,
    last_pos: Option<f64>,
}

impl VinylCache {
    pub(super) fn tick(&mut self, now_secs: f64, pos_secs: f64) {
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
    }

    pub(super) fn ensure_disc(
        &mut self,
        diameter: u32,
        cover_rev: u64,
        accent: [u8; 3],
        cover: Option<&Pixmap>,
    ) -> Option<&Pixmap> {
        let d = diameter.max(64);
        let key = (d, cover_rev, accent);
        if self.disc_key != Some(key) || self.disc_pixmap.is_none() {
            self.disc_pixmap = build_vinyl_disc(d, accent, cover);
            self.disc_key = Some(key);
        }
        self.disc_pixmap.as_ref()
    }

    pub(super) fn angle_deg(&self) -> f32 {
        self.angle_rad.to_degrees()
    }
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

#[allow(clippy::too_many_arguments)]
pub(super) fn blit_vinyl_to_bgra(
    bgra: &mut [u8],
    frame_w: u32,
    frame_h: u32,
    disc: &Pixmap,
    cx: f32,
    cy: f32,
    angle_deg: f32,
    beat_pulse: f32,
) {
    let disc_sz = disc.width() as f32;
    let half = disc_sz * 0.5;
    let scale = 1.0 + 0.018 * beat_pulse.clamp(0.0, 1.0);
    let pad = (disc_sz * 0.10).ceil() as u32;
    let box_sz = (disc_sz as u32).saturating_add(pad * 2).max(1);
    let Some(mut tmp) = Pixmap::new(box_sz, box_sz) else {
        return;
    };
    let bc = box_sz as f32 * 0.5;

    // Soft concentric drop shadow beneath the record.
    for (expand, alpha) in [(1.06, 28u8), (1.03, 42u8), (1.0, 62u8)] {
        let mut sh_pb = PathBuilder::new();
        sh_pb.push_circle(bc, bc + disc_sz * 0.022, half * expand);
        if let Some(sh) = sh_pb.finish() {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(0, 0, 0, alpha);
            tmp.fill_path(&sh, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }

    let tr = Transform::from_translate(-half, -half)
        .post_scale(scale, scale)
        .post_rotate(angle_deg)
        .post_translate(bc, bc);
    let paint = PixmapPaint {
        opacity: 1.0,
        quality: FilterQuality::Bilinear,
        ..Default::default()
    };
    tmp.draw_pixmap(0, 0, disc.as_ref(), &paint, tr, None);

    // Smooth angular specular sheen across the grooves (stays stationary while disc spins).
    let bw = box_sz as usize;
    let outer_r = half * scale * 0.965;
    let inner_r = half * scale * 0.41;
    let data = tmp.data_mut();
    for y in 0..bw {
        let dy = y as f32 - bc;
        for x in 0..bw {
            let dx = x as f32 - bc;
            let r = (dx * dx + dy * dy).sqrt();
            if r < inner_r || r > outer_r {
                continue;
            }
            let ang = dy.atan2(dx);
            // Two soft opposite diagonal reflection lobes (typical vinyl room sheen).
            let lobe = (2.0 * (ang + 0.72)).cos().max(0.0).powf(5.0);
            if lobe <= 0.01 {
                continue;
            }
            let edge_fade = ((r - inner_r) / (outer_r * 0.08))
                .min((outer_r - r) / (outer_r * 0.08))
                .clamp(0.0, 1.0);
            let boost = lobe * edge_fade * 0.14;
            let i = (y * bw + x) * 4;
            let a = data[i + 3] as f32;
            if a < 1.0 {
                continue;
            }
            data[i] = (data[i] as f32 + (255.0 - data[i] as f32) * boost)
                .round()
                .min(255.0) as u8;
            data[i + 1] = (data[i + 1] as f32 + (255.0 - data[i + 1] as f32) * boost)
                .round()
                .min(255.0) as u8;
            data[i + 2] = (data[i + 2] as f32 + (255.0 - data[i + 2] as f32) * boost)
                .round()
                .min(255.0) as u8;
        }
    }

    let dst_x0 = (cx - bc).round() as i32;
    let dst_y0 = (cy - bc).round() as i32;
    let src = tmp.data();
    let fw = frame_w as usize;
    let fh = frame_h as usize;
    for sy in 0..bw {
        let dy = dst_y0 + sy as i32;
        if dy < 0 || dy >= fh as i32 {
            continue;
        }
        let row_dst = dy as usize * fw;
        let row_src = sy * bw;
        for sx in 0..bw {
            let dx = dst_x0 + sx as i32;
            if dx < 0 || dx >= fw as i32 {
                continue;
            }
            let si = (row_src + sx) * 4;
            let sa = src[si + 3] as u32;
            if sa == 0 {
                continue;
            }
            let di = (row_dst + dx as usize) * 4;
            let inv = 255 - sa;
            let r = src[si] as u32;
            let g = src[si + 1] as u32;
            let b = src[si + 2] as u32;
            bgra[di] = (b + ((bgra[di] as u32 * inv + 127) / 255)).min(255) as u8;
            bgra[di + 1] = (g + ((bgra[di + 1] as u32 * inv + 127) / 255)).min(255) as u8;
            bgra[di + 2] = (r + ((bgra[di + 2] as u32 * inv + 127) / 255)).min(255) as u8;
            bgra[di + 3] = 255;
        }
    }
}

/// Applies a soft dark vignette over the blurred cover so Vinyl Mode stays moody and legible.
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

/// Renders Vinyl Mode's own clean, un-tilted right-side lyric column independent of overlay settings.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_vinyl_lyrics(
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
    accent: [u8; 3],
    beat_pulse: f32,
) {
    let Some(cur) = active_idx.filter(|i| *i < lines.len()) else {
        return;
    };
    let col_x = (frame_w as f32 * 0.50).round() as i32 + drift_x;
    let max_w = (frame_w as f32 * 0.43).max(240.0);
    let center_y = frame_h as f32 * 0.50 + drift_y as f32;
    let s = (scale * cfg.screensaver.font_scale).clamp(0.65, 2.2);

    let offsets: [(isize, f32, f32, [u8; 3], Weight, f32); 5] = [
        (
            -2,
            -162.0 * s,
            21.0 * s,
            [220, 224, 232],
            Weight::NORMAL,
            0.22,
        ),
        (
            -1,
            -92.0 * s,
            26.0 * s,
            [235, 238, 244],
            Weight::MEDIUM,
            0.44,
        ),
        (0, 0.0, 44.0 * s, [255, 255, 255], Weight::BOLD, 1.0),
        (1, 98.0 * s, 26.0 * s, [235, 238, 244], Weight::MEDIUM, 0.42),
        (
            2,
            168.0 * s,
            21.0 * s,
            [220, 224, 232],
            Weight::NORMAL,
            0.20,
        ),
    ];

    for (rel, dy, px_size, base_col, weight, alpha) in offsets {
        let Some(idx) = cur.checked_add_signed(rel) else {
            continue;
        };
        let Some(line) = lines.get(idx) else {
            continue;
        };
        if line.text.trim().is_empty() {
            continue;
        }
        let is_active = rel == 0;
        let px = px_size.max(13.0);
        let lh = px * 1.24;
        let draw_px = if is_active {
            px * (1.0 + 0.015 * beat_pulse.clamp(0.0, 1.0))
        } else {
            px
        };

        let mut buf = Buffer::new(font_system, Metrics::new(draw_px, lh));
        buf.set_wrap(Wrap::WordOrGlyph);
        buf.set_size(Some(max_w), Some(lh * 2.4));
        buf.set_text(
            &line.text,
            &Attrs::new().family(Family::SansSerif).weight(weight),
            Shaping::Advanced,
            None,
        );
        buf.shape_until_scroll(font_system, false);

        let lines_used = buf.layout_runs().count().max(1) as f32;
        let main_h = lines_used * lh;
        let row_w = max_w.ceil() as usize;
        let row_h = (main_h + draw_px * 0.6).ceil() as usize;
        let y0 = (center_y + dy - main_h * 0.5).round() as i32;

        if is_active {
            let mut sh_rgba = vec![0u8; row_w * row_h * 4];
            stamp_buffer(
                font_system,
                swash_cache,
                &buf,
                0,
                0,
                row_w,
                row_h,
                [accent[0] / 3, accent[1] / 3, accent[2] / 3],
                0.48,
                None,
                &mut sh_rgba,
            );
            composite_rgba_bgra(
                bgra,
                frame_w,
                frame_h,
                &sh_rgba,
                row_w,
                row_h,
                col_x + 2,
                y0 + 3,
            );
        }

        let mut rgba = vec![0u8; row_w * row_h * 4];
        stamp_buffer(
            font_system,
            swash_cache,
            &buf,
            0,
            0,
            row_w,
            row_h,
            base_col,
            alpha,
            None,
            &mut rgba,
        );
        composite_rgba_bgra(bgra, frame_w, frame_h, &rgba, row_w, row_h, col_x, y0);

        if is_active && cfg.romaji.enabled && !line.romaji.trim().is_empty() {
            let rpx = (18.0 * s).max(11.0);
            let rlh = rpx * 1.25;
            let mut rbuf = Buffer::new(font_system, Metrics::new(rpx, rlh));
            rbuf.set_wrap(Wrap::WordOrGlyph);
            rbuf.set_size(Some(max_w), Some(rlh * 1.5));
            rbuf.set_text(
                &line.romaji,
                &Attrs::new().family(Family::SansSerif),
                Shaping::Advanced,
                None,
            );
            rbuf.shape_until_scroll(font_system, false);
            let rh = (rlh * 1.5).ceil() as usize;
            let mut rrgba = vec![0u8; row_w * rh * 4];
            stamp_buffer(
                font_system,
                swash_cache,
                &rbuf,
                0,
                0,
                row_w,
                rh,
                [215, 220, 232],
                0.78,
                None,
                &mut rrgba,
            );
            composite_rgba_bgra(
                bgra,
                frame_w,
                frame_h,
                &rrgba,
                row_w,
                rh,
                col_x,
                y0 + main_h.round() as i32 + (4.0 * s).round() as i32,
            );
        } else if is_active && cfg.translation.enabled && !line.translation.trim().is_empty() {
            let tpx = (18.0 * s).max(11.0);
            let tlh = tpx * 1.25;
            let mut tbuf = Buffer::new(font_system, Metrics::new(tpx, tlh));
            tbuf.set_wrap(Wrap::WordOrGlyph);
            tbuf.set_size(Some(max_w), Some(tlh * 1.6));
            tbuf.set_text(
                &line.translation,
                &Attrs::new().family(Family::SansSerif),
                Shaping::Advanced,
                None,
            );
            tbuf.shape_until_scroll(font_system, false);
            let th = (tlh * 1.6).ceil() as usize;
            let mut trgba = vec![0u8; row_w * th * 4];
            stamp_buffer(
                font_system,
                swash_cache,
                &tbuf,
                0,
                0,
                row_w,
                th,
                [210, 214, 224],
                0.70,
                None,
                &mut trgba,
            );
            composite_rgba_bgra(
                bgra,
                frame_w,
                frame_h,
                &trgba,
                row_w,
                th,
                col_x,
                y0 + main_h.round() as i32 + (4.0 * s).round() as i32,
            );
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
) {
    let fw = frame_w as usize;
    let fh = frame_h as usize;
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
            let sa = src_rgba[si + 3] as u32;
            if sa == 0 {
                continue;
            }
            let di = (drow + dx as usize) * 4;
            let inv = 255 - sa;
            let r = src_rgba[si] as u32;
            let g = src_rgba[si + 1] as u32;
            let b = src_rgba[si + 2] as u32;
            bgra[di] = (b + ((bgra[di] as u32 * inv + 127) / 255)).min(255) as u8;
            bgra[di + 1] = (g + ((bgra[di + 1] as u32 * inv + 127) / 255)).min(255) as u8;
            bgra[di + 2] = (r + ((bgra[di + 2] as u32 * inv + 127) / 255)).min(255) as u8;
            bgra[di + 3] = 255;
        }
    }
}
