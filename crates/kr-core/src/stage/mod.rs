pub mod edit_template;
mod layout;
mod motion;
mod types;

use std::collections::HashMap;

use crate::animation::clamp01;
use crate::config::{Config, DisplayMode};
use crate::lyrics::model::Line;

pub use motion::{typed_times, word_fill};
pub use types::{
    EXIT_LIFETIME_SECS, EnterKind, EntryTransform, FlashState, HIDE_AFTER_SECS, MAX_PARTICLES,
    PREV_ALPHA, Particle, Placement, REWIND_TOLERANCE_SECS, RectF, SimpleRng, StageEntry,
    UPPER_FRAC,
};

pub struct Stage {
    pub cur: Option<StageEntry>,
    pub prev: Option<StageEntry>,
    pub exiting: Vec<(StageEntry, f64)>,
    pub flash: Option<FlashState>,
    pub particles: Vec<Particle>,
    pub toast_text: String,
    pub toast_until: f64,
    pub beat_t: f64,
    pub beat_k: f32,
    pub word_lines: HashMap<String, usize>,
    pub zones: Vec<RectF>,
    pub screensaver: bool,
    pub track_duration_secs: Option<f64>,
    pub(crate) places: HashMap<usize, Placement>,
    pub(crate) hero_cache: HashMap<(u64, usize), usize>,
    pub(crate) band_cache: Option<(types::BandCacheKey, RectF)>,
    pub rng: SimpleRng,
}

impl Default for Stage {
    fn default() -> Self {
        Self::new(0xF711_5EED_CAFE_BABE)
    }
}

impl Stage {
    pub fn new(seed: u64) -> Self {
        Self {
            cur: None,
            prev: None,
            exiting: Vec::new(),
            flash: None,
            particles: Vec::new(),
            toast_text: String::new(),
            toast_until: -99.0,
            beat_t: -99.0,
            beat_k: 0.0,
            word_lines: HashMap::new(),
            zones: Vec::new(),
            screensaver: false,
            track_duration_secs: None,
            places: HashMap::new(),
            hero_cache: HashMap::new(),
            band_cache: None,
            rng: SimpleRng::new(seed),
        }
    }

    pub fn reset_track(&mut self, word_lines: HashMap<String, usize>) {
        self.cur = None;
        self.prev = None;
        self.exiting.clear();
        self.flash = None;
        self.particles.clear();
        self.places.clear();
        self.hero_cache.clear();
        self.track_duration_secs = None;
        self.word_lines = word_lines;
    }

    pub fn reset_layout(&mut self) {
        self.cur = None;
        self.prev = None;
        self.exiting.clear();
        self.flash = None;
        self.places.clear();
        self.band_cache = None;
    }

    pub fn toast(&mut self, text: impl Into<String>, now_secs: f64) {
        self.toast_text = text.into();
        self.toast_until = now_secs + 2.0;
    }

    pub fn toast_active(&self, now_secs: f64) -> bool {
        now_secs < self.toast_until && !self.toast_text.is_empty()
    }

    pub fn trigger_beat(&mut self, strength: f32, now_secs: f64, enabled: bool) {
        if enabled {
            self.beat_t = now_secs;
            self.beat_k = strength.clamp(0.0, 1.0);
        }
    }

    pub fn beat_pulse(&self, now_secs: f64) -> f32 {
        let dt = (now_secs - self.beat_t).max(0.0);
        self.beat_k * (-dt * 7.0).exp() as f32
    }

    pub fn beat_scale(&self, chorus: bool, now_secs: f64, enabled: bool) -> f32 {
        if !enabled {
            return 1.0;
        }
        1.0 + (if chorus { 0.035 } else { 0.02 }) * self.beat_pulse(now_secs)
    }

    pub fn line_to_show(&self, lines: &[Line], pos_secs: f64) -> Option<usize> {
        if lines.is_empty() {
            return None;
        }
        let idx = lines
            .partition_point(|l| l.time_secs <= pos_secs)
            .checked_sub(1);
        if let (Some(shown), Some(next_idx)) = (self.cur.as_ref().map(|e| e.idx), idx)
            && next_idx < shown
            && shown < lines.len()
            && pos_secs > lines[shown].time_secs - REWIND_TOLERANCE_SECS
        {
            return Some(shown);
        }
        idx
    }

    pub fn sung_end(lines: &[Line], idx: usize) -> f64 {
        let line = &lines[idx];
        if let Some(end) = line.end_secs {
            return end;
        }
        let next = lines.get(idx + 1);
        let nxt = next.map_or(line.time_secs + 6.0, |l| l.time_secs);
        let max_hold = if next.is_some_and(|l| l.text.is_empty()) {
            20.0
        } else {
            18.0
        };
        if nxt - line.time_secs > max_hold {
            let est = (line.text.chars().count() as f64 * 0.12).clamp(4.5, 9.0);
            line.time_secs + est
        } else {
            nxt
        }
    }

    pub fn done_fade(lines: &[Line], idx: usize, pos_secs: f64) -> f32 {
        let Some(line) = lines.get(idx) else {
            return 1.0;
        };
        if line.text.is_empty() {
            return 1.0;
        }
        let end = Self::sung_end(lines, idx);
        let hide_after = if line.end_secs.is_some() {
            HIDE_AFTER_SECS
        } else {
            0.0
        };
        clamp01((1.0 - (pos_secs - end - hide_after) / 0.5) as f32)
    }

    pub fn column_mode(cfg: &Config) -> bool {
        matches!(cfg.mode, DisplayMode::Classic | DisplayMode::Typewriter)
    }

    pub fn stacked(cfg: &Config) -> bool {
        cfg.mode == DisplayMode::Edit
            && cfg.edit_template == crate::config::EditTemplate::Original
            && cfg.stack
    }

    pub fn template_mode(cfg: &Config) -> bool {
        cfg.mode == DisplayMode::Edit && cfg.edit_template.is_templated()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_mode_places_within_upper_half() {
        let mut stage = Stage::new(42);
        let cfg = Config::default();
        let mut line = Line::new(0.0, "Golden Sky");
        line.chorus = true;
        let lines = vec![line];
        stage.advance(
            &lines,
            Some(0),
            0.0,
            1920.0,
            1080.0,
            1.0,
            44.0,
            &cfg,
            Some(RectF::new(785.0, 0.0, 350.0, 108.0)),
            false,
            |_, _| (260.0, 60.0),
        );
        let cur = stage.cur.as_ref().expect("cur placed");
        assert!(cur.place.rect.y >= 20.0);
        assert!(cur.place.rect.bottom() <= 540.0 + 1.0);
        assert_eq!(cur.place.enter, EnterKind::Pop);
    }

    #[test]
    fn line_synced_lrc_stays_visible_through_long_held_lines() {
        let lines = vec![
            Line::new(34.41, "こらえきれず 悲しみがとまらない"),
            Line::new(44.04, "I can't stop the loneliness"),
        ];
        assert_eq!(Stage::done_fade(&lines, 0, 42.5), 1.0);
        let mut timed = lines;
        timed[0].end_secs = Some(37.0);
        assert_eq!(Stage::done_fade(&timed, 0, 39.5), 1.0);
        assert_eq!(Stage::done_fade(&timed, 0, 41.0), 0.0);

        let instrumental = vec![
            Line::new(180.0, "For a lead role in a cage?"),
            Line::new(240.0, "Next verse"),
        ];
        assert_eq!(Stage::done_fade(&instrumental, 0, 181.5), 1.0);
        assert_eq!(Stage::done_fade(&instrumental, 0, 186.0), 0.0);

        // Slow line-synced lines stay visible until the next lyric or interlude marker.
        let slow_interlude = vec![
            Line::new(104.67, "Dina istimewa iki, tomoku langgeng tresna abadi!"),
            Line::new(117.41, ""),
        ];
        assert_eq!(Stage::done_fade(&slow_interlude, 0, 116.5), 1.0);
        assert_eq!(Stage::done_fade(&slow_interlude, 0, 118.0), 0.0);

        let slow_verse = vec![
            Line::new(
                24.08,
                "Aku ngarep isine panthonganmu wis tak siapi, kadonggo slirah",
            ),
            Line::new(40.15, "Next slow line"),
        ];
        assert_eq!(Stage::done_fade(&slow_verse, 0, 39.5), 1.0);
        assert_eq!(Stage::done_fade(&slow_verse, 0, 41.0), 0.0);

        let huge_empty_gap = vec![Line::new(100.0, "Short line"), Line::new(140.0, "")];
        assert_eq!(Stage::done_fade(&huge_empty_gap, 0, 106.0), 0.0);
    }

    #[test]
    fn beat_scale_respects_toggle_and_stays_subtle() {
        let mut stage = Stage::new(1);
        stage.trigger_beat(1.0, 0.0, true);
        assert_eq!(stage.beat_scale(true, 0.0, false), 1.0);
        assert_eq!(stage.beat_scale(false, 0.0, false), 1.0);
        let chorus_sc = stage.beat_scale(true, 0.0, true);
        let verse_sc = stage.beat_scale(false, 0.0, true);
        assert!((chorus_sc - 1.035).abs() < 0.001);
        assert!((verse_sc - 1.02).abs() < 0.001);
    }

    #[test]
    fn edit_mode_promotes_old_line_to_prev_and_exiting() {
        let mut stage = Stage::new(7);
        let cfg = Config::default();
        let lines = vec![
            Line::new(0.0, "First line"),
            Line::new(3.0, "Second line"),
            Line::new(6.0, "Third line"),
        ];
        stage.advance(
            &lines,
            Some(0),
            0.0,
            1920.0,
            1080.0,
            1.0,
            44.0,
            &cfg,
            None,
            false,
            |_, _| (200.0, 50.0),
        );
        stage.advance(
            &lines,
            Some(1),
            3.0,
            1920.0,
            1080.0,
            1.0,
            44.0,
            &cfg,
            None,
            false,
            |_, _| (200.0, 50.0),
        );
        assert_eq!(stage.cur.as_ref().unwrap().idx, 1);
        assert_eq!(stage.prev.as_ref().unwrap().idx, 0);
        stage.advance(
            &lines,
            Some(2),
            6.0,
            1920.0,
            1080.0,
            1.0,
            44.0,
            &cfg,
            None,
            false,
            |_, _| (200.0, 50.0),
        );
        assert_eq!(stage.cur.as_ref().unwrap().idx, 2);
        assert_eq!(stage.prev.as_ref().unwrap().idx, 1);
        assert_eq!(stage.exiting.len(), 1);
    }

    #[test]
    fn column_band_supports_custom_position_and_clamps() {
        let mut stage = Stage::default();
        let mut cfg = Config {
            mode: DisplayMode::Classic,
            column_custom: true,
            column_x: 0.5,
            column_y: 0.75,
            column_width: 0.4,
            ..Default::default()
        };
        let band = stage.column_band(1920.0, 1080.0, &cfg, 1.0, 40.0);
        assert!((band.x - 960.0).abs() < 1.0);
        assert!((band.y - 810.0).abs() < 1.0);
        assert!((band.w - 768.0).abs() < 1.0);

        cfg.column_x = 0.95;
        cfg.column_y = 0.98;
        let clamped = stage.column_band(1920.0, 1080.0, &cfg, 1.0, 40.0);
        assert!((clamped.right() - 1920.0).abs() < 1.0);
        assert!((clamped.y + clamped.h - 1080.0).abs() < 1.0);
    }

    #[test]
    fn column_modes_ignore_deadzones() {
        let lines = vec![Line::new(0.0, "Positioned manually")];
        for mode in [DisplayMode::Classic, DisplayMode::Typewriter] {
            let mut stage = Stage::new(11);
            stage.zones = vec![RectF::new(0.0, 0.0, 1920.0, 1080.0)];
            let cfg = Config {
                mode,
                column_custom: true,
                column_x: 0.25,
                column_y: 0.6,
                column_width: 0.4,
                ..Default::default()
            };
            let expected = stage.column_band(1920.0, 1080.0, &cfg, 1.0, 40.0);
            stage.advance(
                &lines,
                Some(0),
                0.0,
                1920.0,
                1080.0,
                1.0,
                40.0,
                &cfg,
                None,
                true,
                |_, _| (240.0, 50.0),
            );
            let placed = stage.cur.as_ref().expect("cur placed").place.rect;
            assert!((placed.x - expected.x).abs() < 0.5);
            assert!((placed.y - expected.y).abs() < 0.5);
        }
    }
}
