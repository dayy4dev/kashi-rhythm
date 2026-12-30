//! Low-frequency (40-150 Hz) spectral-flux beat detector.

use std::collections::VecDeque;
use std::f32::consts::TAU;

pub const BLOCK: usize = 1024;
pub const BAND_MIN_HZ: f32 = 40.0;
pub const BAND_MAX_HZ: f32 = 105.0;
pub const MIN_BEAT_GAP_SECS: f64 = 0.36;
pub const SILENCE_LEVEL: f32 = 0.002;

struct DftBin {
    cos: Vec<f32>,
    sin: Vec<f32>,
}

pub struct BeatDetector {
    window: [f32; BLOCK],
    bins: Vec<DftBin>,
    prev_energy: f32,
    flux_hist: VecDeque<f32>,
    energy_hist: VecDeque<f32>,
    hist_cap: usize,
    last_beat_secs: f64,
}

impl BeatDetector {
    pub fn new(sample_rate_hz: u32) -> Self {
        let rate = sample_rate_hz.max(8_000) as f32;
        let mut window = [0.0_f32; BLOCK];
        let denom = (BLOCK - 1) as f32;
        for (n, w) in window.iter_mut().enumerate() {
            *w = 0.5 * (1.0 - (TAU * n as f32 / denom).cos());
        }

        let mut bins = Vec::new();
        for k in 1..=(BLOCK / 2) {
            let freq = k as f32 * rate / BLOCK as f32;
            if (BAND_MIN_HZ..=BAND_MAX_HZ).contains(&freq) {
                let mut cos = Vec::with_capacity(BLOCK);
                let mut sin = Vec::with_capacity(BLOCK);
                for n in 0..BLOCK {
                    let phase = TAU * k as f32 * n as f32 / BLOCK as f32;
                    cos.push(phase.cos());
                    sin.push(phase.sin());
                }
                bins.push(DftBin { cos, sin });
            }
        }
        // Fallback when no bin falls inside BAND_MIN_HZ..=BAND_MAX_HZ (e.g. 192 kHz -> pick k=1).
        if bins.is_empty() {
            let k = if rate / BLOCK as f32 > 105.0 {
                1.0
            } else {
                2.0
            };
            let mut cos = Vec::with_capacity(BLOCK);
            let mut sin = Vec::with_capacity(BLOCK);
            for n in 0..BLOCK {
                let phase = TAU * k * n as f32 / BLOCK as f32;
                cos.push(phase.cos());
                sin.push(phase.sin());
            }
            bins.push(DftBin { cos, sin });
        }

        let hist_cap = ((1.5 * rate / BLOCK as f32).round() as usize).max(16);
        Self {
            window,
            bins,
            prev_energy: 0.0,
            flux_hist: VecDeque::with_capacity(hist_cap),
            energy_hist: VecDeque::with_capacity(hist_cap),
            hist_cap,
            last_beat_secs: -1.0,
        }
    }

    /// Feeds exactly `BLOCK` mono float32 samples (`-1.0..=1.0`) and returns
    /// normalized beat strength (`0.0` if no beat, otherwise `0.45..=1.0`).
    pub fn feed_block(&mut self, mono: &[f32; BLOCK], now_secs: f64) -> f32 {
        let mut energy_sq = 0.0_f32;
        for bin in &self.bins {
            let mut re = 0.0_f32;
            let mut im = 0.0_f32;
            for ((&sample, &w), (&c, &s)) in mono
                .iter()
                .zip(self.window.iter())
                .zip(bin.cos.iter().zip(bin.sin.iter()))
            {
                let x = sample * w;
                re += x * c;
                im -= x * s;
            }
            energy_sq += re * re + im * im;
        }
        let energy = energy_sq.sqrt();
        let flux = (energy - self.prev_energy).max(0.0);
        self.prev_energy = energy;

        let mut strength = 0.0_f32;
        if self.flux_hist.len() >= 10 && energy > 0.25 {
            let n = self.flux_hist.len() as f32;
            let mean = self.flux_hist.iter().copied().sum::<f32>() / n;
            let var = self
                .flux_hist
                .iter()
                .map(|&v| {
                    let d = v - mean;
                    d * d
                })
                .sum::<f32>()
                / n;
            let en = self.energy_hist.len().max(1) as f32;
            let mean_energy = self.energy_hist.iter().copied().sum::<f32>() / en;
            let thr = mean + 2.2 * var.sqrt() + 0.08;
            if flux > thr
                && energy > mean_energy * 1.28
                && (now_secs - self.last_beat_secs) > MIN_BEAT_GAP_SECS
            {
                self.last_beat_secs = now_secs;
                strength = (0.45 + 0.55 * (flux - thr) / (thr + 1e-6)).min(1.0);
            }
        }

        if self.flux_hist.len() == self.hist_cap {
            self.flux_hist.pop_front();
        }
        self.flux_hist.push_back(flux);
        if self.energy_hist.len() == self.hist_cap {
            self.energy_hist.pop_front();
        }
        self.energy_hist.push_back(energy);
        strength
    }
}

pub struct BeatStream {
    detector: BeatDetector,
    pending: Vec<f32>,
}

impl BeatStream {
    pub fn new(sample_rate_hz: u32) -> Self {
        Self {
            detector: BeatDetector::new(sample_rate_hz),
            pending: Vec::with_capacity(BLOCK * 2),
        }
    }

    pub fn push(&mut self, samples: &[f32], now_secs: f64) -> f32 {
        if samples.is_empty() {
            return 0.0;
        }
        self.pending.extend_from_slice(samples);
        let mut strongest = 0.0_f32;
        let mut block = [0.0_f32; BLOCK];
        let mut offset = 0usize;
        while offset + BLOCK <= self.pending.len() {
            block.copy_from_slice(&self.pending[offset..offset + BLOCK]);
            offset += BLOCK;
            let s = self.detector.feed_block(&block, now_secs);
            if s > strongest {
                strongest = s;
            }
        }
        if offset > 0 {
            self.pending.drain(..offset);
        }
        strongest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_low_frequency_kick_pulse() {
        let rate = 48_000u32;
        let mut det = BeatDetector::new(rate);
        let quiet = [0.001_f32; BLOCK];
        for i in 0..20 {
            let s = det.feed_block(&quiet, i as f64 * 0.02);
            assert_eq!(s, 0.0);
        }
        let mut kick = [0.0_f32; BLOCK];
        for (i, out) in kick.iter_mut().enumerate() {
            *out = 0.8 * (TAU * 90.0 * i as f32 / rate as f32).sin();
        }
        let hit = det.feed_block(&kick, 1.0);
        assert!(
            (0.45..=1.0).contains(&hit),
            "expected beat strength, got {hit}"
        );
    }

    #[test]
    fn respects_refractory_period() {
        let rate = 48_000u32;
        let mut det = BeatDetector::new(rate);
        let quiet = [0.001_f32; BLOCK];
        for i in 0..16 {
            det.feed_block(&quiet, i as f64 * 0.02);
        }
        let mut kick = [0.0_f32; BLOCK];
        for (i, out) in kick.iter_mut().enumerate() {
            *out = 0.8 * (TAU * 95.0 * i as f32 / rate as f32).sin();
        }
        let first = det.feed_block(&kick, 1.0);
        let too_soon = det.feed_block(&kick, 1.1);
        assert!(first > 0.0);
        assert_eq!(too_soon, 0.0);
    }

    #[test]
    fn beat_stream_handles_partial_chunks() {
        let mut stream = BeatStream::new(48_000);
        let part = vec![0.0_f32; 512];
        assert_eq!(stream.push(&part, 0.0), 0.0);
        assert_eq!(stream.pending.len(), 512);
        assert_eq!(stream.push(&part, 0.02), 0.0);
        assert_eq!(stream.pending.len(), 0);
    }
}
