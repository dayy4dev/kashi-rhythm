use std::f32::consts::TAU;

use tiny_skia::{
    FillRule, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, PixmapPaint, Stroke, Transform,
};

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

    // Glossy obsidian vinyl base.
    let mut pb = PathBuilder::new();
    pb.push_circle(c, c, r);
    if let Some(circle) = pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(14, 14, 18, 255);
        pm.fill_path(
            &circle,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    // Concentric micro-grooves.
    let groove_count = 36usize;
    let r_inner = r * 0.43;
    let r_outer = r * 0.96;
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
            let lum = if i % 3 == 0 { 44u8 } else { 28u8 };
            let alpha = if i % 3 == 0 { 95u8 } else { 65u8 };
            paint.set_color_rgba8(lum, lum, lum.saturating_add(6), alpha);
            let stroke = Stroke {
                width: (size / 520.0).max(0.8),
                ..Default::default()
            };
            pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    // Outer subtle rim highlight.
    let mut rim_pb = PathBuilder::new();
    rim_pb.push_circle(c, c, r - 1.0);
    if let Some(rim) = rim_pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(220, 224, 236, 48);
        let stroke = Stroke {
            width: 1.5,
            ..Default::default()
        };
        pm.stroke_path(&rim, &paint, &stroke, Transform::identity(), None);
    }

    // Circular center album art label.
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
                tiny_skia::SpreadMode::Pad,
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

    // Label border ring.
    let mut border_pb = PathBuilder::new();
    border_pb.push_circle(c, c, label_r);
    if let Some(border) = border_pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(20, 20, 24, 180);
        let stroke = Stroke {
            width: 2.0,
            ..Default::default()
        };
        pm.stroke_path(&border, &paint, &stroke, Transform::identity(), None);
    }

    // Center spindle collar and hole.
    let mut collar_pb = PathBuilder::new();
    collar_pb.push_circle(c, c, (label_r * 0.14).max(5.0));
    if let Some(collar) = collar_pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(230, 232, 238, 220);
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
        paint.set_color_rgba8(14, 14, 18, 255);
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
    let scale = 1.0 + 0.022 * beat_pulse.clamp(0.0, 1.0);
    let pad = (disc_sz * 0.08).ceil() as u32;
    let box_sz = (disc_sz as u32).saturating_add(pad * 2).max(1);
    let Some(mut tmp) = Pixmap::new(box_sz, box_sz) else {
        return;
    };
    let bc = box_sz as f32 * 0.5;

    // Static soft drop shadow below the record.
    let mut sh_pb = PathBuilder::new();
    sh_pb.push_circle(bc, bc + disc_sz * 0.025, half * 0.99);
    if let Some(sh) = sh_pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(0, 0, 0, 115);
        tmp.fill_path(&sh, &paint, FillRule::Winding, Transform::identity(), None);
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

    // Static diagonal room-light sheen across the vinyl grooves.
    let mut sheen_pb = PathBuilder::new();
    sheen_pb.push_circle(bc - half * 0.25, bc - half * 0.25, half * 0.85);
    if let Some(sheen) = sheen_pb.finish() {
        let mut clip_pb = PathBuilder::new();
        clip_pb.push_circle(bc, bc, half * scale * 0.97);
        if let Some(clip_path) = clip_pb.finish() {
            let mut spaint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            spaint.set_color_rgba8(255, 255, 255, 16);
            let mut mask = tiny_skia::Mask::new(box_sz, box_sz);
            if let Some(ref mut m) = mask {
                m.fill_path(&clip_path, FillRule::Winding, true, Transform::identity());
                tmp.fill_path(
                    &sheen,
                    &spaint,
                    FillRule::Winding,
                    Transform::identity(),
                    Some(m),
                );
            }
        }
    }

    // Premultiplied RGBA -> BGRA source-over composite onto frame buffer.
    let dst_x0 = (cx - bc).round() as i32;
    let dst_y0 = (cy - bc).round() as i32;
    let src = tmp.data();
    let bw = box_sz as usize;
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
