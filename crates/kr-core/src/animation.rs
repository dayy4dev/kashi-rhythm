//! Pure animation curves and state math for lyric transitions.

use crate::config::{AnimationStyle, DisplayMode, HeldStyle};
use crate::lyrics::model::Line;

pub const LINE_ENTER_SECS: f32 = 0.36;
pub const TYPEWRITER_CHARS_PER_SEC: f32 = 28.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineMotion {
    pub opacity: f32,
    pub offset_y_px: f32,
    /// Number of visible Unicode scalar values for `DisplayMode::Typewriter`, if active.
    pub revealed_chars: Option<usize>,
    /// Number of sung Unicode scalar values for `AnimationStyle::Karaoke`, if active.
    pub sung_chars: Option<usize>,
    /// `true` while another animation frame is still needed.
    pub animating: bool,
}

pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

pub fn ease_out_back(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0) - 1.0;
    let c = 1.9_f32;
    1.0 + (c + 1.0) * u * u * u + c * u * u
}

pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// Held-note visual modulation.
/// Returns `(scale, dx, dy, glow_k, scale_x)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeldFx {
    pub scale: f32,
    pub dx: f32,
    pub dy: f32,
    pub glow_k: f32,
    pub scale_x: f32,
    pub rot_deg: f32,
    pub shimmer: f32,
}

impl Default for HeldFx {
    fn default() -> Self {
        Self {
            scale: 1.0,
            dx: 0.0,
            dy: 0.0,
            glow_k: 0.0,
            scale_x: 1.0,
            rot_deg: 0.0,
            shimmer: -1.0,
        }
    }
}

pub fn held_fx(meta: Option<crate::lyrics::model::WordMeta>, pos_secs: f64) -> HeldFx {
    held_fx_with_style(meta, pos_secs, HeldStyle::Kinetic)
}

pub fn held_fx_with_style(
    meta: Option<crate::lyrics::model::WordMeta>,
    pos_secs: f64,
    style: HeldStyle,
) -> HeldFx {
    if style == HeldStyle::Off {
        return HeldFx::default();
    }
    let Some(meta) = meta else {
        return HeldFx::default();
    };
    if meta.intensity <= 0.0 || pos_secs < meta.start {
        return HeldFx::default();
    }
    let amp = 0.10 + 0.24 * meta.intensity;
    if pos_secs <= meta.end {
        let dur = (meta.end - meta.start).max(0.25);
        let raw_t = ((pos_secs - meta.start) / dur).clamp(0.0, 1.0) as f32;
        let k = ease_out_cubic(raw_t);
        match style {
            HeldStyle::Off => HeldFx::default(),
            HeldStyle::Kinetic => {
                let shake = if (meta.end - meta.start) > 0.8 {
                    (0.8 + 2.8 * meta.intensity) * k
                } else {
                    0.0
                };
                HeldFx {
                    scale: 1.0 + amp * k,
                    dx: shake * (pos_secs * 61.0 + meta.start * 13.0).sin() as f32,
                    dy: shake * (pos_secs * 47.0 + meta.start * 7.0 + 1.3).sin() as f32,
                    glow_k: k,
                    scale_x: 1.0 + 0.07 * meta.intensity * k,
                    rot_deg: 0.0,
                    shimmer: -1.0,
                }
            }
            HeldStyle::Float => {
                let breath = ((pos_secs - meta.start) * 2.6).sin() as f32;
                HeldFx {
                    scale: 1.0 + (0.04 + 0.05 * meta.intensity) * k,
                    dx: 0.0,
                    dy: -(3.5 + 3.0 * meta.intensity) * k + breath * 1.4 * k,
                    glow_k: k * 0.72,
                    scale_x: 1.0,
                    rot_deg: 0.0,
                    shimmer: -1.0,
                }
            }
            HeldStyle::Glow => HeldFx {
                scale: 1.0,
                dx: 0.0,
                dy: 0.0,
                glow_k: k * 0.95,
                scale_x: 1.0,
                rot_deg: 0.0,
                shimmer: -1.0,
            },
            HeldStyle::Stretch => HeldFx {
                scale: 1.0 + 0.03 * meta.intensity * k,
                dx: 0.0,
                dy: 0.0,
                glow_k: k * 0.65,
                scale_x: 1.0 + (0.06 + 0.11 * meta.intensity) * k,
                rot_deg: 0.0,
                shimmer: -1.0,
            },
            HeldStyle::Shimmer => HeldFx {
                scale: 1.0 + 0.015 * meta.intensity * k,
                dx: 0.0,
                dy: 0.0,
                glow_k: k * 0.48,
                scale_x: 1.0,
                rot_deg: 0.0,
                shimmer: ((pos_secs - meta.start) / (dur * 0.9)).fract() as f32,
            },
            HeldStyle::Wave => {
                let phase = ((pos_secs - meta.start) * 3.8 + meta.start * 5.0) as f32;
                HeldFx {
                    scale: 1.0 + 0.04 * meta.intensity * k,
                    dx: 0.0,
                    dy: phase.sin() * (2.2 + 1.8 * meta.intensity) * k,
                    glow_k: k * 0.7,
                    scale_x: 1.0,
                    rot_deg: (phase * 0.75).cos() * (1.2 + 1.1 * meta.intensity) * k,
                    shimmer: -1.0,
                }
            }
        }
    } else {
        let after = (pos_secs - meta.end) as f32;
        if after > 0.5 {
            return HeldFx::default();
        }
        let decay = (-after * 9.0).exp();
        let fade_glow = (1.0 - after * 3.0).max(0.0);
        match style {
            HeldStyle::Off => HeldFx::default(),
            HeldStyle::Glow | HeldStyle::Shimmer => HeldFx {
                glow_k: fade_glow * 0.65,
                ..HeldFx::default()
            },
            HeldStyle::Stretch => HeldFx {
                scale_x: 1.0 + (0.08 * meta.intensity) * decay * (after * 20.0).cos(),
                glow_k: fade_glow * 0.55,
                ..HeldFx::default()
            },
            HeldStyle::Float | HeldStyle::Wave => HeldFx {
                scale: 1.0 + (0.04 * meta.intensity) * decay,
                dy: -2.0 * decay,
                glow_k: fade_glow * 0.55,
                ..HeldFx::default()
            },
            HeldStyle::Kinetic => HeldFx {
                scale: 1.0 + amp * decay * (after * 22.0).cos(),
                glow_k: fade_glow,
                ..HeldFx::default()
            },
        }
    }
}

/// Computes per-frame opacity, vertical offset, typewriter count, and karaoke
/// highlight count for the active lyric line.
pub fn compute_line_motion(
    line: &Line,
    mode: DisplayMode,
    style: AnimationStyle,
    elapsed_since_start: f32,
    pos_secs: f64,
    playing: bool,
    scale: f32,
) -> LineMotion {
    let t_enter = (elapsed_since_start / LINE_ENTER_SECS).clamp(0.0, 1.0);
    let total_chars = line.text.chars().count();

    let (opacity, offset_y_px, enter_active) = match (mode, style) {
        (DisplayMode::Typewriter, _) => {
            let alpha = ease_out_cubic((elapsed_since_start / 0.16).clamp(0.0, 1.0));
            (alpha, 0.0, t_enter < 1.0)
        }
        (_, AnimationStyle::Simple) => {
            let alpha = ease_out_cubic((elapsed_since_start / 0.22).clamp(0.0, 1.0));
            (alpha, 0.0, elapsed_since_start < 0.22)
        }
        (DisplayMode::Edit, AnimationStyle::Kinetic) => {
            let alpha = ease_out_cubic((elapsed_since_start / 0.20).clamp(0.0, 1.0));
            let rise = (1.0 - ease_out_back(t_enter)) * 22.0 * scale;
            (alpha, rise, t_enter < 1.0)
        }
        _ => {
            let alpha = ease_out_cubic((elapsed_since_start / 0.26).clamp(0.0, 1.0));
            let rise = (1.0 - ease_out_cubic(t_enter)) * 16.0 * scale;
            (alpha, rise, t_enter < 1.0)
        }
    };

    let revealed_chars = if mode == DisplayMode::Typewriter && total_chars > 0 {
        let count = char_count_at_time(line, pos_secs, elapsed_since_start);
        Some(count.clamp(1, total_chars))
    } else {
        None
    };

    let sung_chars = if style == AnimationStyle::Karaoke && total_chars > 0 {
        Some(char_count_at_time(line, pos_secs, elapsed_since_start).min(total_chars))
    } else {
        None
    };

    let reveal_active = revealed_chars.is_some_and(|n| n < total_chars) && playing;
    let karaoke_active = sung_chars.is_some_and(|n| n < total_chars) && playing;

    LineMotion {
        opacity,
        offset_y_px,
        revealed_chars,
        sung_chars,
        animating: enter_active || reveal_active || karaoke_active,
    }
}

fn char_count_at_time(line: &Line, pos_secs: f64, elapsed_since_start: f32) -> usize {
    let total = line.text.chars().count();
    if let Some(ref timings) = line.chars
        && timings.len() == total
    {
        return timings.partition_point(|ct| ct.start <= pos_secs);
    }
    if let Some(end) = line.end_secs
        && end > line.time_secs
    {
        let frac = ((pos_secs - line.time_secs) / (end - line.time_secs)).clamp(0.0, 1.0);
        return (frac * total as f64).ceil() as usize;
    }
    ((elapsed_since_start.max(0.0) * TYPEWRITER_CHARS_PER_SEC).ceil() as usize).min(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::model::CharTiming;

    #[test]
    fn kinetic_edit_animates_then_settles() {
        let line = Line::new(0.0, "Hello world");
        let early = compute_line_motion(
            &line,
            DisplayMode::Edit,
            AnimationStyle::Kinetic,
            0.05,
            0.05,
            true,
            1.0,
        );
        assert!(early.animating);
        assert!(early.opacity < 1.0);
        assert!(early.offset_y_px > 0.0);

        let settled = compute_line_motion(
            &line,
            DisplayMode::Edit,
            AnimationStyle::Kinetic,
            1.0,
            1.0,
            true,
            1.0,
        );
        assert!(!settled.animating);
        assert!((settled.opacity - 1.0).abs() < 0.001);
        assert!((settled.offset_y_px).abs() < 0.001);
    }

    #[test]
    fn karaoke_uses_char_timings() {
        let mut line = Line::new(0.0, "abcd");
        line.chars = Some(vec![
            CharTiming {
                start: 0.0,
                end: 0.5,
            },
            CharTiming {
                start: 0.5,
                end: 1.0,
            },
            CharTiming {
                start: 1.0,
                end: 1.5,
            },
            CharTiming {
                start: 1.5,
                end: 2.0,
            },
        ]);
        let motion = compute_line_motion(
            &line,
            DisplayMode::Classic,
            AnimationStyle::Karaoke,
            0.8,
            0.8,
            true,
            1.0,
        );
        assert_eq!(motion.sung_chars, Some(2));
        assert!(motion.animating);
    }

    #[test]
    fn held_fx_variants_stay_distinct() {
        let meta = Some(crate::lyrics::model::WordMeta {
            start: 1.0,
            end: 2.5,
            intensity: 0.9,
        });
        assert_eq!(
            held_fx_with_style(meta, 1.5, HeldStyle::Off),
            HeldFx::default()
        );
        let glow = held_fx_with_style(meta, 1.5, HeldStyle::Glow);
        assert_eq!(glow.scale, 1.0);
        assert_eq!(glow.dx, 0.0);
        assert!(glow.glow_k > 0.0);
        let float_fx = held_fx_with_style(meta, 1.5, HeldStyle::Float);
        assert_eq!(float_fx.dx, 0.0);
        assert!(float_fx.dy < 0.0);
        let stretch = held_fx_with_style(meta, 1.5, HeldStyle::Stretch);
        assert!(stretch.scale_x > 1.05);
        let shimmer = held_fx_with_style(meta, 1.5, HeldStyle::Shimmer);
        assert!((0.0..=1.0).contains(&shimmer.shimmer));
        let wave = held_fx_with_style(meta, 1.5, HeldStyle::Wave);
        assert!(wave.rot_deg.abs() > 0.0 || wave.dy.abs() > 0.0);
    }
}
