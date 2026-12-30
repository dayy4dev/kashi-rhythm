use crate::animation::{clamp01, ease_out_back, ease_out_cubic, lerp};
use crate::config::{Config, DisplayMode};
use crate::lyrics::model::Line;

use super::Stage;
use super::types::{
    EXIT_LIFETIME_SECS, EnterKind, EntryTransform, MAX_PARTICLES, PREV_ALPHA, Particle, RectF,
    StageEntry,
};

impl Stage {
    pub fn spawn_particles(&mut self, x: f32, y: f32, w: f32, h: f32, glow_k: f32, scale: f32) {
        if self.particles.len() > MAX_PARTICLES || self.rng.f32() > 0.35 + 0.5 * glow_k {
            return;
        }
        let count = 1 + (glow_k * 2.0) as usize;
        for _ in 0..count {
            let max_life = self.rng.range(0.5, 1.0);
            self.particles.push(Particle {
                x: x + self.rng.f32() * w,
                y: y + self.rng.f32() * h,
                vx: self.rng.range(-40.0, 40.0),
                vy: self.rng.range(-70.0, -20.0),
                life: max_life,
                max_life: 1.0,
                color_idx: (self.rng.next_u64() as usize) % 3,
                size: self.rng.range(1.5, 3.5) * scale,
            });
        }
    }

    pub fn tick_particles(&mut self, dt: f32, pos_secs: f64, now_secs: f64) {
        self.tick_particles_with_exit(dt, pos_secs, now_secs, EXIT_LIFETIME_SECS);
    }

    pub fn tick_particles_with_exit(
        &mut self,
        dt: f32,
        pos_secs: f64,
        now_secs: f64,
        exit_secs: f64,
    ) {
        let keep_secs = exit_secs.max(EXIT_LIFETIME_SECS);
        self.exiting.retain(|(_, t)| now_secs - *t < keep_secs);
        if let Some(ref f) = self.flash
            && (pos_secs > f.end || pos_secs < f.start - 6.0)
        {
            self.flash = None;
        }
        self.particles.retain_mut(|pt| {
            pt.life -= dt;
            if pt.life > 0.0 {
                pt.x += pt.vx * dt;
                pt.y += pt.vy * dt;
                pt.vy -= 20.0 * dt;
                pt.vx *= 0.97;
                true
            } else {
                false
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn current_transform(
        &self,
        e: &StageEntry,
        lines: &[Line],
        now_secs: f64,
        pos_secs: f64,
        scale: f32,
        cfg: &Config,
        band: Option<RectF>,
        cur_height: f32,
    ) -> EntryTransform {
        let pl = e.place;
        let tilt = if cfg.tilt { pl.tilt_deg } else { 0.0 };
        if Self::column_mode(cfg)
            && let Some(b) = band
        {
            let cur_y = b.y + b.h * 0.64;
            let k = ease_out_cubic(((now_secs - e.since) / 0.4) as f32);
            let tw = cfg.mode == DisplayMode::Typewriter;
            let y = cur_y + if tw { 0.0 } else { (1.0 - k) * 28.0 * scale };
            let a = (if tw { 1.0 } else { k }) * Self::done_fade(lines, e.idx, pos_secs);
            let beat_text = cfg.beat && cfg.beat_text;
            return EntryTransform {
                x: pl.ax,
                y,
                alpha: a,
                scale_k: self.beat_scale(pl.chorus, now_secs, beat_text),
                rot_deg: 0.0,
                tilt_deg: 0.0,
                mul: pl.mul,
            };
        }
        let _ = cur_height;
        let dur = if pl.chorus { 0.55 } else { 0.45 };
        let k = clamp01(((now_secs - e.since) / dur) as f32);
        let a = ease_out_cubic(k) * Self::done_fade(lines, e.idx, pos_secs);
        let (mut sc, mut ox, mut oy) = (1.0_f32, 0.0_f32, 0.0_f32);
        let d = 90.0 * scale;
        match pl.enter {
            EnterKind::Slide => {
                let rem = 1.0 - ease_out_cubic(k);
                ox = pl.dir.0 * d * rem;
                oy = pl.dir.1 * d * rem;
            }
            EnterKind::Pop => {
                let start_sc = if pl.chorus { 1.7 } else { 1.4 };
                sc = lerp(start_sc, 1.0, ease_out_back(k));
            }
            EnterKind::Drop => {
                oy = -60.0 * scale * (1.0 - ease_out_back(k));
            }
            EnterKind::Column => {}
        }
        sc *= self.beat_scale(pl.chorus, now_secs, cfg.beat && cfg.beat_text);
        EntryTransform {
            x: pl.ax + ox,
            y: pl.cy + oy,
            alpha: a,
            scale_k: sc,
            rot_deg: pl.rot_deg * cfg.tilt_rotation,
            tilt_deg: tilt,
            mul: pl.mul,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prev_transform(
        &self,
        e: &StageEntry,
        lines: &[Line],
        now_secs: f64,
        pos_secs: f64,
        scale: f32,
        cfg: &Config,
        band: Option<RectF>,
        cur_height: f32,
        prev_height: f32,
    ) -> EntryTransform {
        let pl = e.place;
        let tilt = if cfg.tilt { pl.tilt_deg } else { 0.0 };
        let since = e.prev_since.unwrap_or(now_secs);
        if Self::column_mode(cfg)
            && let Some(b) = band
        {
            let gap = 8.0 * scale;
            let cur_y = b.y + b.h * 0.64;
            let k = ease_out_cubic(((now_secs - since) / 0.4) as f32);
            let target = cur_y - cur_height * 0.5 - prev_height * 0.72 * 0.5 - gap;
            let y = lerp(cur_y, target, k);
            let a = lerp(1.0, PREV_ALPHA, k) * Self::done_fade(lines, e.idx, pos_secs);
            return EntryTransform {
                x: pl.ax,
                y,
                alpha: a,
                scale_k: lerp(1.0, 0.72, k),
                rot_deg: 0.0,
                tilt_deg: 0.0,
                mul: pl.mul,
            };
        }
        let k = ease_out_cubic(((now_secs - since) / 0.3) as f32);
        let a = lerp(1.0, PREV_ALPHA, k) * Self::done_fade(lines, e.idx, pos_secs);
        EntryTransform {
            x: pl.ax,
            y: pl.cy,
            alpha: a,
            scale_k: lerp(1.0, 0.88, k),
            rot_deg: pl.rot_deg * cfg.tilt_rotation,
            tilt_deg: tilt,
            mul: pl.mul,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn exit_transform(
        &self,
        e: &StageEntry,
        exit_since: f64,
        lines: &[Line],
        now_secs: f64,
        pos_secs: f64,
        scale: f32,
        cfg: &Config,
        band: Option<RectF>,
    ) -> EntryTransform {
        let pl = e.place;
        let tilt = if cfg.tilt { pl.tilt_deg } else { 0.0 };
        let k = clamp01(((now_secs - exit_since) / 0.4) as f32);
        let a = PREV_ALPHA * Self::done_fade(lines, e.idx, pos_secs) * (1.0 - k);
        if Self::column_mode(cfg)
            && let Some(b) = band
        {
            let y = b.y + b.h * 0.18 - 30.0 * scale * k;
            return EntryTransform {
                x: pl.ax,
                y,
                alpha: a,
                scale_k: 0.72,
                rot_deg: 0.0,
                tilt_deg: 0.0,
                mul: pl.mul,
            };
        }
        EntryTransform {
            x: pl.ax,
            y: pl.cy - 14.0 * k,
            alpha: a,
            scale_k: 0.88 - 0.06 * k,
            rot_deg: pl.rot_deg * cfg.tilt_rotation,
            tilt_deg: tilt,
            mul: pl.mul,
        }
    }

    pub fn is_animating(&self, lines: &[Line], now_secs: f64, pos_secs: f64, cfg: &Config) -> bool {
        if !self.exiting.is_empty() || !self.particles.is_empty() || self.flash.is_some() {
            return true;
        }
        if self.toast_active(now_secs)
            || (cfg.beat && cfg.beat_text && self.beat_pulse(now_secs) > 0.01)
        {
            return true;
        }
        let tw = cfg.mode == DisplayMode::Typewriter;
        for (is_cur, entry) in [(true, self.cur.as_ref()), (false, self.prev.as_ref())] {
            let Some(e) = entry else {
                continue;
            };
            if now_secs - e.since < 0.8 || e.prev_since.is_some_and(|ps| now_secs - ps < 0.8) {
                return true;
            }
            let Some(line) = lines.get(e.idx) else {
                continue;
            };
            if line.text.is_empty() {
                if is_cur {
                    return true;
                }
                continue;
            }
            let fade = Self::done_fade(lines, e.idx, pos_secs);
            if fade > 0.0 && fade < 1.0 {
                return true;
            }
            if is_cur && fade > 0.0 {
                if tw || Self::template_mode(cfg) {
                    return true;
                }
                let word_count = line.text.split_whitespace().count();
                let limit = Self::sung_end(lines, e.idx)
                    .max(line.time_secs + word_count as f64 * 0.06)
                    + 0.8;
                if pos_secs < limit {
                    return true;
                }
            }
        }
        false
    }
}

pub fn typed_times(lines: &[Line], idx: usize) -> Vec<f64> {
    let line = &lines[idx];
    let n = line.text.chars().count();
    if let Some(ref chars) = line.chars
        && chars.len() == n
    {
        return chars.iter().map(|c| c.start).collect();
    }
    let nxt = lines
        .get(idx + 1)
        .map_or(line.time_secs + 4.0, |l| l.time_secs);
    let dur = ((nxt - line.time_secs) * 0.9)
        .min(0.35 + 0.045 * n as f64)
        .max(0.1);
    (0..n)
        .map(|i| line.time_secs + dur * (i as f64) / (n.max(1) as f64))
        .collect()
}

pub fn word_fill(line: &Line, cstart: usize, wlen: usize, pos_secs: f64) -> f32 {
    let Some(ref chars) = line.chars else {
        return 1.0;
    };
    if cstart + wlen > chars.len() || wlen == 0 {
        return 1.0;
    }
    let mut done = 0.0_f64;
    for ct in &chars[cstart..cstart + wlen] {
        if pos_secs >= ct.end {
            done += 1.0;
        } else if pos_secs > ct.start {
            let span = (ct.end - ct.start).max(1e-4);
            done += (pos_secs - ct.start) / span;
        }
    }
    (done / wlen as f64).clamp(0.0, 1.0) as f32
}
