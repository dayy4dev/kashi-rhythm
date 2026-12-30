use std::f32::consts::{FRAC_PI_2, PI, TAU};

use kr_core::config::{InterludeStyle, Position};
use kr_core::lyrics::model::Line;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::colors::mix_rgb;

fn gap_progress(
    lines: &[Line],
    idx: usize,
    line: &Line,
    pos_secs: f64,
    track_duration_secs: Option<f64>,
) -> (f32, Option<f64>, bool) {
    let start = line.time_secs;
    let next_start = lines
        .iter()
        .skip(idx.saturating_add(1))
        .find(|l| !l.text.trim().is_empty())
        .map(|l| l.time_secs)
        .or(line.end_secs)
        .or_else(|| track_duration_secs.filter(|d| *d > start + 0.05));

    let Some(end) = next_start.filter(|e| *e > start + 0.05) else {
        // Avoid snapping a fake countdown back to 0% when outro length is unknown.
        return (0.0, None, true);
    };

    let dur = end - start;
    let p = ((pos_secs - start) / dur).clamp(0.0, 1.0) as f32;
    (p, Some((end - pos_secs).max(0.0)), false)
}

fn anticipation_factors(remaining: Option<f64>) -> (f32, f32) {
    let Some(rem) = remaining else {
        return (1.0, 1.0);
    };
    if rem >= 1.1 {
        return (1.0, 1.0);
    }
    let scale = (0.78 + 0.22 * (rem / 1.1) as f32).clamp(0.78, 1.0);
    let fade = if rem < 0.45 {
        (rem / 0.45).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    (scale, fade)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_interlude(
    pixmap: &mut Pixmap,
    transform: Transform,
    style: InterludeStyle,
    align: Position,
    lines: &[Line],
    idx: usize,
    line: &Line,
    cols: [[u8; 3]; 3],
    now_secs: f64,
    pos_secs: f64,
    track_duration_secs: Option<f64>,
    beat: f32,
    s: f32,
    alpha: f32,
) {
    let (progress, remaining, indeterminate) =
        gap_progress(lines, idx, line, pos_secs, track_duration_secs);
    let (ant_scale, ant_fade) = anticipation_factors(remaining);
    let eff_alpha = (alpha * ant_fade).clamp(0.0, 1.0);
    if eff_alpha <= 0.01 {
        return;
    }
    let s = s * ant_scale;

    match style {
        InterludeStyle::Dots => {
            draw_dots(pixmap, transform, align, cols, now_secs, beat, s, eff_alpha)
        }
        InterludeStyle::CountdownRing => {
            draw_countdown_ring(
                pixmap,
                transform,
                align,
                cols,
                progress,
                now_secs,
                indeterminate,
                beat,
                s,
                eff_alpha,
            );
        }
        InterludeStyle::Waveform => {
            draw_waveform(pixmap, transform, align, cols, now_secs, beat, s, eff_alpha);
        }
        InterludeStyle::Spectrum => {
            draw_spectrum(pixmap, transform, align, cols, now_secs, beat, s, eff_alpha);
        }
        InterludeStyle::Spark => {
            draw_spark(pixmap, transform, align, cols, now_secs, beat, s, eff_alpha);
        }
    }
}

fn align_center_x(align: Position, half_width: f32) -> f32 {
    match align {
        Position::Left => half_width,
        Position::Right => -half_width,
        Position::Center => 0.0,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_dots(
    pixmap: &mut Pixmap,
    transform: Transform,
    align: Position,
    cols: [[u8; 3]; 3],
    now_secs: f64,
    beat: f32,
    s: f32,
    alpha: f32,
) {
    let r = 6.0 * s;
    let step = 22.0 * s;
    let total = step * 2.0;
    let x0 = match align {
        Position::Left => r,
        Position::Right => -total - r,
        Position::Center => -total * 0.5,
    };
    for (k, col) in cols.iter().enumerate() {
        let pulse = 0.5 + 0.5 * ((now_secs * 4.0 - k as f64 * 0.9).sin() as f32);
        let a = ((0.35 + 0.65 * pulse) * alpha).clamp(0.0, 1.0);
        let rr = r * (0.8 + 0.35 * pulse + 0.3 * beat);
        let mut pb = PathBuilder::new();
        pb.push_circle(x0 + k as f32 * step, -4.0 * s * pulse, rr);
        if let Some(circle) = pb.finish() {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(col[0], col[1], col[2], (a * 255.0).round() as u8);
            pixmap.fill_path(&circle, &paint, FillRule::Winding, transform, None);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_countdown_ring(
    pixmap: &mut Pixmap,
    transform: Transform,
    align: Position,
    cols: [[u8; 3]; 3],
    progress: f32,
    now_secs: f64,
    indeterminate: bool,
    beat: f32,
    s: f32,
    alpha: f32,
) {
    let radius = 15.0 * s;
    let cx = align_center_x(align, radius + 4.0 * s);
    let cy = -2.0 * s;
    let stroke_w = (3.2 * s).max(1.5);

    let mut track_pb = PathBuilder::new();
    track_pb.push_circle(cx, cy, radius);
    if let Some(track) = track_pb.finish() {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        let c = cols[0];
        paint.set_color_rgba8(c[0], c[1], c[2], (alpha * 0.24 * 255.0).round() as u8);
        let stroke = Stroke {
            width: stroke_w,
            ..Default::default()
        };
        pixmap.stroke_path(&track, &paint, &stroke, transform, None);
    }

    let (start_angle, sweep, mix_t) = if indeterminate {
        (-FRAC_PI_2 + (now_secs as f32) * 2.4, 0.30 * TAU, 0.5)
    } else {
        (-FRAC_PI_2, progress.clamp(0.02, 1.0) * TAU, progress)
    };
    let segs = ((sweep / TAU) * 48.0).ceil().max(4.0) as usize;
    let mut arc_pb = PathBuilder::new();
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let angle = start_angle + sweep * t;
        let x = cx + angle.cos() * radius;
        let y = cy + angle.sin() * radius;
        if i == 0 {
            arc_pb.move_to(x, y);
        } else {
            arc_pb.line_to(x, y);
        }
    }
    if let Some(arc) = arc_pb.finish() {
        let col = mix_rgb(cols[0], cols[1], mix_t);
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(col[0], col[1], col[2], (alpha * 0.96 * 255.0).round() as u8);
        let stroke = Stroke {
            width: stroke_w,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        pixmap.stroke_path(&arc, &paint, &stroke, transform, None);
    }

    let dot_r = (3.4 + 2.2 * beat) * s;
    let mut dot_pb = PathBuilder::new();
    dot_pb.push_circle(cx, cy, dot_r);
    if let Some(dot) = dot_pb.finish() {
        let c = cols[2];
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(
            c[0],
            c[1],
            c[2],
            (alpha * (0.65 + 0.35 * beat) * 255.0).round() as u8,
        );
        pixmap.fill_path(&dot, &paint, FillRule::Winding, transform, None);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_waveform(
    pixmap: &mut Pixmap,
    transform: Transform,
    align: Position,
    cols: [[u8; 3]; 3],
    now_secs: f64,
    beat: f32,
    s: f32,
    alpha: f32,
) {
    let half_w = 42.0 * s;
    let cx = align_center_x(align, half_w + 4.0 * s);
    let cy = -2.0 * s;
    let amp = (7.0 + 7.0 * beat) * s;
    let steps = 40usize;
    let phase = now_secs as f32 * 5.2;

    let build_wave = |freq: f32, ph_off: f32, amp_mul: f32| -> Option<tiny_skia::Path> {
        let mut pb = PathBuilder::new();
        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let x = cx - half_w + u * (half_w * 2.0);
            let env = (u * PI).sin().max(0.0).powf(1.25);
            let y = cy + (u * TAU * freq - phase + ph_off).sin() * amp * amp_mul * env;
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        pb.finish()
    };

    if let Some(halo) = build_wave(1.6, 1.1, 0.72) {
        let c = cols[1];
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(c[0], c[1], c[2], (alpha * 0.42 * 255.0).round() as u8);
        let stroke = Stroke {
            width: (5.2 * s).max(2.0),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        pixmap.stroke_path(&halo, &paint, &stroke, transform, None);
    }

    if let Some(core) = build_wave(2.0, 0.0, 1.0) {
        let c = cols[0];
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(c[0], c[1], c[2], (alpha * 0.95 * 255.0).round() as u8);
        let stroke = Stroke {
            width: (2.8 * s).max(1.4),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        pixmap.stroke_path(&core, &paint, &stroke, transform, None);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_spectrum(
    pixmap: &mut Pixmap,
    transform: Transform,
    align: Position,
    cols: [[u8; 3]; 3],
    now_secs: f64,
    beat: f32,
    s: f32,
    alpha: f32,
) {
    let bars = 7usize;
    let gap = 9.0 * s;
    let width = (4.2 * s).max(2.0);
    let total_w = gap * (bars - 1) as f32;
    let cx = align_center_x(align, total_w * 0.5 + width);
    let x0 = cx - total_w * 0.5;
    let cy = -2.0 * s;

    for i in 0..bars {
        let u = i as f32 / (bars - 1) as f32;
        let center_bias = 1.0 - (u * 2.0 - 1.0).abs() * 0.45;
        let w1 = 0.5 + 0.5 * ((now_secs * 5.8 + i as f64 * 0.85).sin() as f32);
        let w2 = 0.5 + 0.5 * ((now_secs * 3.1 - i as f64 * 1.4).cos() as f32);
        let level = (0.25 + (0.45 * w1 + 0.30 * w2) * center_bias + 0.38 * beat * center_bias)
            .clamp(0.18, 1.25);
        let half_h = (11.5 * level) * s;
        let x = x0 + i as f32 * gap;

        let mut pb = PathBuilder::new();
        pb.move_to(x, cy - half_h);
        pb.line_to(x, cy + half_h);
        if let Some(path) = pb.finish() {
            let col = if u < 0.5 {
                mix_rgb(cols[0], cols[1], u * 2.0)
            } else {
                mix_rgb(cols[1], cols[2], (u - 0.5) * 2.0)
            };
            let a = (alpha * (0.55 + 0.45 * level.min(1.0))).clamp(0.0, 1.0);
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(col[0], col[1], col[2], (a * 255.0).round() as u8);
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                ..Default::default()
            };
            pixmap.stroke_path(&path, &paint, &stroke, transform, None);
        }
    }
}

pub(crate) fn push_kashi_star(pb: &mut PathBuilder, cx: f32, cy: f32, scale: f32, rot: f32) {
    const VERTS: [(f32, f32); 8] = [
        (0.0, -1.00),
        (0.26, -0.25),
        (0.82, 0.0),
        (0.26, 0.27),
        (0.0, 1.18),
        (-0.26, 0.27),
        (-0.82, 0.0),
        (-0.26, -0.25),
    ];
    let (sin_r, cos_r) = rot.sin_cos();
    for (i, (vx, vy)) in VERTS.iter().enumerate() {
        let rx = vx * cos_r - vy * sin_r;
        let ry = vx * sin_r + vy * cos_r;
        let x = cx + rx * scale;
        let y = cy + ry * scale;
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
}

#[allow(clippy::too_many_arguments)]
fn draw_spark(
    pixmap: &mut Pixmap,
    transform: Transform,
    align: Position,
    cols: [[u8; 3]; 3],
    now_secs: f64,
    beat: f32,
    s: f32,
    alpha: f32,
) {
    let cx = align_center_x(align, 22.0 * s);
    let cy = -2.0 * s;
    let breath = 0.5 + 0.5 * ((now_secs * 2.8).sin() as f32);
    let beat = beat.clamp(0.0, 1.0);
    let scale = (14.5 + 2.0 * breath + 6.5 * beat) * s;
    let rot = (now_secs * 0.65).sin() as f32 * 0.16;

    if beat > 0.03 {
        let ring_r = (14.0 + (1.0 - beat) * 18.0) * s;
        let mut ring_pb = PathBuilder::new();
        ring_pb.push_circle(cx, cy, ring_r);
        if let Some(ring) = ring_pb.finish() {
            let c = mix_rgb(cols[0], [255, 255, 255], 0.35);
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(
                c[0],
                c[1],
                c[2],
                (alpha * beat * 0.44 * 255.0).round() as u8,
            );
            let stroke = Stroke {
                width: (1.8 * s).max(1.0),
                ..Default::default()
            };
            pixmap.stroke_path(&ring, &paint, &stroke, transform, None);
        }
    }

    let mut halo_pb = PathBuilder::new();
    push_kashi_star(&mut halo_pb, cx, cy, scale * (1.24 + 0.28 * beat), rot);
    if let Some(halo) = halo_pb.finish() {
        let c = cols[1];
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(
            c[0],
            c[1],
            c[2],
            (alpha * (0.22 + 0.34 * beat) * 255.0).round() as u8,
        );
        pixmap.fill_path(&halo, &paint, FillRule::Winding, transform, None);
    }

    let mut core_pb = PathBuilder::new();
    push_kashi_star(&mut core_pb, cx, cy, scale, rot);
    if let Some(core) = core_pb.finish() {
        let base_col = mix_rgb(cols[0], cols[2], breath);
        let col = mix_rgb(base_col, [255, 255, 255], beat * 0.45);
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(col[0], col[1], col[2], (alpha * 0.96 * 255.0).round() as u8);
        pixmap.fill_path(&core, &paint, FillRule::Winding, transform, None);
    }

    let mut inner_pb = PathBuilder::new();
    push_kashi_star(&mut inner_pb, cx, cy, scale * 0.66, rot);
    if let Some(inner) = inner_pb.finish() {
        let col = mix_rgb(cols[2], [255, 255, 255], 0.45 + 0.35 * beat);
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(
            col[0],
            col[1],
            col[2],
            (alpha * (0.45 + 0.35 * beat) * 255.0).round() as u8,
        );
        let stroke = Stroke {
            width: (1.2 * s).max(0.8),
            line_join: LineJoin::Miter,
            ..Default::default()
        };
        pixmap.stroke_path(&inner, &paint, &stroke, transform, None);
    }

    for k in 0..2 {
        let angle = now_secs as f32 * 1.9 + k as f32 * PI;
        let ox = cx + angle.cos() * ((22.0 + 6.5 * beat) * s);
        let oy = cy + angle.sin() * ((8.5 + 2.8 * beat) * s);
        let mini_scale = (3.8 + 2.5 * beat) * s;
        let mut mini_pb = PathBuilder::new();
        push_kashi_star(&mut mini_pb, ox, oy, mini_scale, -rot);
        if let Some(mini) = mini_pb.finish() {
            let c = cols[(k + 1) % cols.len()];
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(
                c[0],
                c[1],
                c[2],
                (alpha * (0.72 + 0.28 * beat).min(1.0) * 255.0).round() as u8,
            );
            pixmap.fill_path(&mini, &paint, FillRule::Winding, transform, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_interlude_styles_render_visible_pixels() {
        let cols = [[255, 180, 120], [120, 200, 255], [255, 255, 255]];
        let line = Line::new(1.0, "");
        let next = Line::new(10.0, "hello");
        let lines = [line.clone(), next];
        let styles = [
            InterludeStyle::Dots,
            InterludeStyle::CountdownRing,
            InterludeStyle::Waveform,
            InterludeStyle::Spectrum,
            InterludeStyle::Spark,
        ];

        for style in styles {
            let mut pm = Pixmap::new(160, 80).expect("pixmap");
            let tr = Transform::from_translate(80.0, 40.0);
            draw_interlude(
                &mut pm,
                tr,
                style,
                Position::Center,
                &lines,
                0,
                &line,
                cols,
                2.0,
                3.0,
                None,
                0.5,
                1.0,
                1.0,
            );
            let drawn = pm.pixels().iter().any(|p| p.alpha() > 0);
            assert!(drawn, "style {style:?} rendered no visible pixels");
        }
    }

    #[test]
    fn outro_uses_track_duration_instead_of_looping() {
        let outro = Line::new(100.0, "");
        let lines = [Line::new(90.0, "last"), outro.clone()];

        let (p1, rem1, ind1) = gap_progress(&lines, 1, &outro, 105.0, Some(120.0));
        let (p2, rem2, ind2) = gap_progress(&lines, 1, &outro, 110.0, Some(120.0));
        assert!(!ind1 && !ind2);
        assert!((p1 - 0.25).abs() < 0.001);
        assert!((p2 - 0.50).abs() < 0.001);
        assert!(rem1.unwrap() > rem2.unwrap());

        let (_, rem_unknown, ind_unknown) = gap_progress(&lines, 1, &outro, 110.0, None);
        assert!(ind_unknown);
        assert!(rem_unknown.is_none());
    }
}
