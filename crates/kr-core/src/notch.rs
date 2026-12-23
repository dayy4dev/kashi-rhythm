//! Pure math for the Dynamic Island notch cover card.

pub const ENTER_DURATION_SECS: f32 = 0.42;
pub const EXIT_DURATION_SECS: f32 = 0.46;
pub const WAVEFORM_BARS: usize = 5;
const WAVEFORM_BASE_HEIGHTS: [f32; WAVEFORM_BARS] = [0.35, 0.62, 0.95, 0.70, 0.42];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotchFrame {
    pub x: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub ear: f32,
    pub opacity: f32,
    pub content_opacity: f32,
}

fn ease_out(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Computes the morphed notch bounds for elapsed time `elapsed_secs` since card show.
pub fn compute_notch_frame(
    viewport_width: f32,
    scale: f32,
    duration_secs: f32,
    always_show: bool,
    elapsed_secs: f32,
) -> NotchFrame {
    let target_w = (350.0 * scale).min((viewport_width - 40.0 * scale).max(220.0 * scale));
    let target_h = 108.0 * scale;
    let pill_w = (132.0 * scale).min(target_w);
    let pill_h = 26.0 * scale;
    let center_x = viewport_width * 0.5;

    let (morph, content_opacity, opacity) = if elapsed_secs < ENTER_DURATION_SECS {
        let u = (elapsed_secs / ENTER_DURATION_SECS).clamp(0.0, 1.0);
        let c = 0.72_f32;
        let morph = 1.0 + (c + 1.0) * (u - 1.0).powi(3) + c * (u - 1.0).powi(2);
        let content = ease_out((elapsed_secs - 0.12) / 0.25);
        let alpha = ease_out(elapsed_secs / 0.12);
        (morph, content, alpha)
    } else if !always_show && elapsed_secs > duration_secs - EXIT_DURATION_SECS {
        let left = ((duration_secs - elapsed_secs) / EXIT_DURATION_SECS).clamp(0.0, 1.0);
        (
            ease_out(left),
            ease_out((left - 0.42) / 0.40),
            ease_out(left / 0.30),
        )
    } else {
        (1.0, 1.0, 1.0)
    };

    let width = lerp(pill_w, target_w, morph).max(pill_w * 0.85);
    let height = lerp(pill_h, target_h, morph).max(pill_h * 0.85);
    let radius = lerp(13.0 * scale, 22.0 * scale, morph).min(height * 0.5);
    let ear = (14.0 * scale).min(height * 0.45) * morph.clamp(0.35, 1.0);

    NotchFrame {
        x: center_x - width * 0.5,
        width,
        height,
        radius,
        ear,
        opacity,
        content_opacity,
    }
}

/// Computes normalized heights (`0.0..=1.0`) for the 5-bar mini waveform.
pub fn waveform_levels(now_secs: f32, playing: bool, beat_pulse: f32) -> [f32; WAVEFORM_BARS] {
    let mut out = [0.0; WAVEFORM_BARS];
    for (i, base) in WAVEFORM_BASE_HEIGHTS.iter().copied().enumerate() {
        out[i] = if playing {
            let wave = 0.5 + 0.5 * (now_secs * 7.2 + i as f32 * 1.15).sin();
            (base * (0.48 + 0.42 * wave) + beat_pulse * 0.25).clamp(0.0, 1.0)
        } else {
            base * 0.35
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notch_settles_at_full_size() {
        let frame = compute_notch_frame(1920.0, 1.0, 5.0, false, 2.0);
        assert!((frame.width - 350.0).abs() < 0.01);
        assert!((frame.height - 108.0).abs() < 0.01);
        assert_eq!(frame.opacity, 1.0);
        assert_eq!(frame.content_opacity, 1.0);
    }

    #[test]
    fn always_show_skips_exit_morph() {
        let frame = compute_notch_frame(1920.0, 1.0, 5.0, true, 12.0);
        assert!((frame.width - 350.0).abs() < 0.01);
        assert_eq!(frame.opacity, 1.0);
    }

    #[test]
    fn waveform_levels_stay_normalized() {
        let active = waveform_levels(1.5, true, 0.4);
        assert!(active.iter().all(|v| (0.0..=1.0).contains(v)));
        let paused = waveform_levels(1.5, false, 1.0);
        assert!((paused[2] - 0.95 * 0.35).abs() < 0.001);
    }
}
