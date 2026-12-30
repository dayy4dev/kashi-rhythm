//! Playback metadata and smoothed playback clock interpolation.

use std::collections::VecDeque;

pub const MAX_SPEED: f32 = 16.0;
const ARTIST_SUFFIXES: &[&str] = &[" - Topic", " - Sujet", "VEVO"];

const DEADBAND: f64 = 0.15;
const SETTLE: f64 = 0.3;
const SETTLE_SECONDS: f64 = 2.0;
const STALL_SECONDS: f64 = 1.0;
const QUICK_STALL_SECONDS: f64 = 0.5;
const UPDATE_MARGIN: f64 = 1.25;
const MOVES_BEFORE_TRUST: usize = 5;
const RECENT_GAPS: usize = 8;
const LOOP_MARGIN: f64 = 2.0;
const CONFIRM_SECONDS: f64 = 1.0;
const STILL: f64 = 0.01;
const JUMP: f64 = 1.0;
const MAX_SKEW: f64 = 0.05;
const SLEW_SECONDS: f64 = 2.0;

#[derive(Debug, Clone, PartialEq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: f64,
    pub position_secs: f64,
    pub playing: bool,
    pub app_id: String,
    pub site: String,
    pub speed: f32,
}

impl NowPlaying {
    pub fn cache_key(&self) -> String {
        format!(
            "{}|{}",
            self.title.to_lowercase(),
            self.artist.to_lowercase()
        )
    }
}

pub fn sanitize_speed(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 && value <= MAX_SPEED {
        value
    } else {
        1.0
    }
}

pub fn clean_artist(artist: &str) -> String {
    let mut out = artist;
    for suffix in ARTIST_SUFFIXES {
        if let Some(stripped) = out.strip_suffix(suffix) {
            out = stripped.trim_end();
        }
    }
    out.to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rewind {
    None,
    Doubted,
    Confirmed,
}

/// Estimates smooth playback position between coarse SMTC/MPRIS readings.
/// Tracks playback position with smooth interpolation and loop detection.
#[derive(Debug, Clone)]
pub struct PlaybackClock {
    pub playing: bool,
    pub speed: f64,
    anchor_pos: f64,
    anchor_t: f64,
    rate: f64,
    slew_until: f64,
    reading: (f64, f64),
    shift: Option<(f64, f64)>,
    doubt: Option<(f64, f64)>,
    still_since: f64,
    still_position: f64,
    gaps: VecDeque<f64>,
}

impl PlaybackClock {
    pub fn new(now: f64) -> Self {
        Self {
            playing: false,
            speed: 1.0,
            anchor_pos: 0.0,
            anchor_t: now,
            rate: 1.0,
            slew_until: now,
            reading: (0.0, now),
            shift: None,
            doubt: None,
            still_since: now,
            still_position: 0.0,
            gaps: VecDeque::with_capacity(RECENT_GAPS),
        }
    }

    pub fn position(&self, now: f64) -> f64 {
        if !self.playing {
            return self.anchor_pos;
        }
        let slewing = (now.min(self.slew_until) - self.anchor_t).max(0.0);
        let steady = (now - self.slew_until).max(0.0);
        self.anchor_pos + self.rate * slewing + self.speed * steady
    }

    pub fn reset(&mut self, position: f64, playing: bool, at: f64, speed: f64) {
        self.playing = playing;
        self.speed = speed;
        self.anchor(position, at, speed, at);
        self.reading = (position, at);
        self.shift = None;
        self.doubt = None;
        self.still_since = at;
        self.still_position = position;
        self.gaps.clear();
    }

    pub fn sync(
        &mut self,
        position: f64,
        playing: bool,
        at: f64,
        now: f64,
        speed: f64,
        duration: Option<f64>,
    ) {
        let (last_position, last_at) = self.reading;
        let elapsed = if self.playing {
            (at - last_at) * self.speed
        } else {
            0.0
        };
        let jump = position - (last_position + elapsed);
        let reported_now = position + if playing { (now - at) * speed } else { 0.0 };

        if Self::looped(last_position, position, duration) {
            self.reset(reported_now, playing, now, speed);
            return;
        }

        let rewind = self.doubts(jump, position, at, playing.then_some(speed));
        if rewind == Rewind::Doubted {
            return;
        }
        if rewind == Rewind::Confirmed || jump.abs() >= JUMP {
            self.reset(reported_now, playing, now, speed);
            return;
        }

        self.reading = (position, at);
        let shown = self.position(now);
        if !playing {
            if self.playing || (position - last_position).abs() <= DEADBAND {
                self.playing = false;
                self.shift = None;
                self.anchor(shown, now, speed, now);
            } else {
                self.reset(position, false, now, speed);
            }
            return;
        }

        let moved = (position - self.still_position).abs() >= STILL;
        if self.playing && moved {
            if self.gaps.len() == RECENT_GAPS {
                self.gaps.pop_front();
            }
            self.gaps.push_back(at - self.still_since);
        }
        if !self.playing || moved {
            self.still_since = at;
            self.still_position = position;
        }

        let stalled = at - self.still_since >= self.stall_patience();
        self.track_shift(jump, speed, at);
        let resumed = !self.playing;
        self.playing = true;
        self.speed = speed;
        let error = reported_now - shown;
        let settled = self.settled(error, at, jump.abs() <= SETTLE);
        let resumed_off = resumed && error.abs() > DEADBAND;
        self.steer(shown, error, now, stalled, settled || resumed_off);
    }

    fn stall_patience(&self) -> f64 {
        if self.gaps.len() < MOVES_BEFORE_TRUST {
            return STALL_SECONDS;
        }
        let max_gap = self.gaps.iter().copied().fold(0.0_f64, f64::max);
        (max_gap * UPDATE_MARGIN).clamp(QUICK_STALL_SECONDS, STALL_SECONDS)
    }

    fn looped(last_position: f64, position: f64, duration: Option<f64>) -> bool {
        matches!(duration, Some(d) if d > 0.0 && last_position >= d - LOOP_MARGIN && position < LOOP_MARGIN)
    }

    fn doubts(&mut self, jump: f64, position: f64, at: f64, speed: Option<f64>) -> Rewind {
        let Some(speed) = speed else {
            self.doubt = None;
            return Rewind::None;
        };
        if let Some((first_pos, first_at)) = self.doubt {
            let drift = position - (first_pos + (at - first_at) * speed);
            if drift.abs() <= SETTLE {
                if at - first_at < CONFIRM_SECONDS {
                    return Rewind::Doubted;
                }
                self.doubt = None;
                return Rewind::Confirmed;
            }
        }
        if jump > -JUMP {
            self.doubt = None;
            return Rewind::None;
        }
        self.doubt = Some((position, at));
        Rewind::Doubted
    }

    fn track_shift(&mut self, jump: f64, speed: f64, at: f64) {
        if (speed - self.speed).abs() > f64::EPSILON {
            self.shift = None;
        } else if jump.abs() > SETTLE {
            let direction = 1.0_f64.copysign(jump);
            if self.shift.is_none_or(|(_, dir)| dir != direction) {
                self.shift = Some((at, direction));
            }
        }
    }

    fn settled(&mut self, error: f64, at: f64, gradual: bool) -> bool {
        if gradual && error.abs() >= JUMP {
            return true;
        }
        let Some((since, direction)) = self.shift else {
            return false;
        };
        if at - since < SETTLE_SECONDS {
            return false;
        }
        self.shift = None;
        error.abs() > SETTLE && 1.0_f64.copysign(error) == direction
    }

    fn steer(&mut self, shown: f64, error: f64, now: f64, stalled: bool, settled: bool) {
        let speed = if self.speed.is_finite() && self.speed > 0.0 {
            self.speed
        } else {
            1.0
        };
        let holding = self.rate == 0.0 && now < self.slew_until;
        if stalled && error < 0.0 {
            self.anchor(shown, now, 0.0, f64::INFINITY);
        } else if (holding || settled) && error < 0.0 {
            self.anchor(shown, now, 0.0, now - error / speed);
        } else if settled {
            self.anchor(shown + error, now, speed, now);
        } else if error.abs() <= DEADBAND {
            self.anchor(shown, now, speed, now);
        } else {
            let skew = (error / SLEW_SECONDS).clamp(-MAX_SKEW, MAX_SKEW);
            self.anchor(
                shown,
                now,
                speed * (1.0 + skew),
                now + error / (skew * speed),
            );
        }
    }

    fn anchor(&mut self, position: f64, at: f64, rate: f64, until: f64) {
        self.anchor_pos = position;
        self.anchor_t = at;
        self.rate = rate;
        self.slew_until = until;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_interpolates_and_pauses_cleanly() {
        let mut clock = PlaybackClock::new(10.0);
        clock.reset(5.0, true, 10.0, 1.0);
        assert!((clock.position(12.5) - 7.5).abs() < 0.001);

        clock.sync(7.5, false, 12.5, 12.5, 1.0, Some(180.0));
        assert!(!clock.playing);
        assert!((clock.position(20.0) - 7.5).abs() < 0.001);
    }

    #[test]
    fn clock_detects_track_loop() {
        let mut clock = PlaybackClock::new(0.0);
        clock.reset(179.0, true, 0.0, 1.0);
        clock.sync(0.4, true, 1.5, 1.5, 1.0, Some(180.0));
        assert!((clock.position(1.5) - 0.4).abs() < 0.001);
    }
}
