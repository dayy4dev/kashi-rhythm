use tiny_skia::{
    FillRule, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, SpreadMode, Stroke, Transform,
};

pub(super) fn build_shadow_pixmap(box_sz: u32, disc_sz: f32) -> Option<Pixmap> {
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

pub(super) fn build_sheen_pixmap(box_sz: u32, disc_sz: f32) -> Option<Pixmap> {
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

pub(super) fn build_vinyl_disc(
    diameter: u32,
    accent: [u8; 3],
    cover: Option<&Pixmap>,
) -> Option<Pixmap> {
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

pub(crate) fn apply_vinyl_vignette(bgra: &mut [u8], w: u32, h: u32) {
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
