use crate::animation::clamp01;
use crate::config::{Config, DisplayMode, Position, TitleDropMode};
use crate::lyrics::analysis::{is_common_word, word_key};
use crate::lyrics::model::Line;

use super::types::{BandCacheKey, EnterKind, FlashState, Placement, RectF, StageEntry, UPPER_FRAC};
use super::{Stage, edit_template};

impl Stage {
    pub fn column_band(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        cfg: &Config,
        scale: f32,
        main_lh: f32,
    ) -> RectF {
        let pos_code = match cfg.position {
            Position::Left => 0u8,
            Position::Center => 1,
            Position::Right => 2,
        };
        let key = BandCacheKey {
            screen_w: screen_w.round() as u32,
            screen_h: screen_h.round() as u32,
            scale_x100: (scale * 100.0).round() as u32,
            pos_code,
            custom: cfg.column_custom,
            x_milli: (cfg.column_x * 1000.0).round() as u32,
            y_milli: (cfg.column_y * 1000.0).round() as u32,
            w_milli: (cfg.column_width * 1000.0).round() as u32,
        };
        if let Some((ck, rect)) = self.band_cache
            && ck == key
        {
            return rect;
        }
        let m = 36.0 * scale;
        let band_h = main_lh * 3.6;
        let rect = if cfg.column_custom {
            let mw = (screen_w * cfg.column_width.clamp(0.18, 0.90))
                .max(160.0)
                .min(screen_w);
            let max_x = (screen_w - mw).max(0.0);
            let max_y = (screen_h - band_h).max(0.0);
            let x = (screen_w * cfg.column_x.clamp(0.0, 1.0)).clamp(0.0, max_x);
            let y = (screen_h * cfg.column_y.clamp(0.0, 1.0)).clamp(0.0, max_y);
            RectF::new(x, y, mw, band_h)
        } else {
            let mw = (screen_w * 0.36).max(160.0);
            let x = match cfg.position {
                Position::Left => m,
                Position::Center => (screen_w - mw) * 0.5,
                Position::Right => screen_w - m - mw,
            };
            RectF::new(x, m, mw, band_h)
        };
        self.band_cache = Some((key, rect));
        rect
    }

    pub fn word_score(&self, line: &Line, word: &str, cstart: usize, word_index: usize) -> f32 {
        let key = word_key(word);
        let mut score = (key.len().min(12) as f32) * 0.04;
        if let Some(meta) = line.word_meta_at(cstart) {
            score += 3.0 * meta.intensity;
        }
        if let Some((ts, tn)) = line.title_span
            && word_index >= ts
            && word_index < ts + tn
        {
            score += 2.5;
        }
        if key.len() >= 4 && !is_common_word(&key) {
            let line_cnt = self.word_lines.get(&key).copied().unwrap_or(1);
            score += 1.5 * clamp01((line_cnt.saturating_sub(1) as f32) / 5.0);
        }
        score
    }

    pub fn row_scales(&mut self, line: &Line, rows: &[Vec<(String, usize)>]) -> (usize, Vec<f32>) {
        if rows.len() <= 1 {
            return (0, vec![1.0; rows.len()]);
        }
        let key = (line.time_secs.to_bits(), rows.len());
        let hero = if let Some(&cached) = self.hero_cache.get(&key) {
            cached
        } else {
            let mut best_row = 0usize;
            let mut best_score = -1.0_f32;
            let mut word_idx = 0usize;
            for (r, row) in rows.iter().enumerate() {
                for (word, cstart) in row {
                    let sc = self.word_score(line, word, *cstart, word_idx);
                    if sc > best_score + 1e-9 {
                        best_score = sc;
                        best_row = r;
                    }
                    word_idx += 1;
                }
            }
            self.hero_cache.insert(key, best_row);
            best_row
        };
        let scales = (0..rows.len())
            .map(|r| {
                if r == hero {
                    1.0
                } else {
                    let dist = r.abs_diff(hero) as f32;
                    (0.64 - 0.12 * (dist - 1.0)).max(0.46)
                }
            })
            .collect();
        (hero, scales)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn advance<F>(
        &mut self,
        lines: &[Line],
        next_idx: Option<usize>,
        now_secs: f64,
        screen_w: f32,
        screen_h: f32,
        scale: f32,
        main_lh: f32,
        cfg: &Config,
        card_rect: Option<RectF>,
        in_game: bool,
        mut measure_block: F,
    ) where
        F: FnMut(&Line, f32) -> (f32, f32),
    {
        let old = self.cur.take();
        if let Some(prev) = self.prev.take() {
            self.exiting.push((prev, now_secs));
        }
        if let Some(mut old_entry) = old {
            let old_has_text = lines.get(old_entry.idx).is_some_and(|l| !l.text.is_empty());
            if !Self::template_mode(cfg)
                && old_has_text
                && next_idx.is_some_and(|ni| ni > old_entry.idx)
            {
                old_entry.prev_since = Some(now_secs);
                self.prev = Some(old_entry);
            } else {
                self.exiting.push((old_entry, now_secs));
            }
        }
        let Some(idx) = next_idx else {
            return;
        };
        if idx >= lines.len() {
            return;
        }
        let avoid: Vec<RectF> = self.prev.iter().map(|e| e.place.rect).collect();
        let needs_new = match self.places.get(&idx) {
            None => true,
            Some(p) => {
                !Self::column_mode(cfg)
                    && !Self::template_mode(cfg)
                    && avoid.iter().any(|r| p.rect.intersects(*r))
            }
        };
        let place = if needs_new {
            let p = self.place_line(
                &lines[idx],
                &avoid,
                screen_w,
                screen_h,
                scale,
                main_lh,
                cfg,
                card_rect,
                &mut measure_block,
            );
            self.places.insert(idx, p);
            p
        } else {
            self.places[&idx]
        };
        self.cur = Some(StageEntry {
            idx,
            place,
            since: now_secs,
            prev_since: None,
        });
        self.maybe_flash(lines, idx, screen_w, screen_h, scale, cfg, in_game);
    }

    #[allow(clippy::too_many_arguments)]
    fn place_line<F>(
        &mut self,
        line: &Line,
        avoid: &[RectF],
        screen_w: f32,
        screen_h: f32,
        scale: f32,
        main_lh: f32,
        cfg: &Config,
        card_rect: Option<RectF>,
        measure_block: &mut F,
    ) -> Placement
    where
        F: FnMut(&Line, f32) -> (f32, f32),
    {
        if Self::column_mode(cfg) {
            let band = self.column_band(screen_w, screen_h, cfg, scale, main_lh);
            let chorus = line.chorus;
            let mul = if chorus && cfg.mode == DisplayMode::Classic {
                1.12
            } else {
                1.0
            };
            let ax = match cfg.position {
                Position::Left => band.x,
                Position::Center => band.center_x(),
                Position::Right => band.right(),
            };
            return Placement {
                rect: band,
                ax,
                cy: band.center_y(),
                align: cfg.position,
                mul,
                maxw: (band.w / mul).max(120.0),
                rot_deg: 0.0,
                enter: EnterKind::Column,
                dir: (0.0, 1.0),
                chorus,
                tilt_deg: 0.0,
            };
        }

        if Self::template_mode(cfg) {
            let (room_w, room_h) =
                edit_template::room_box(cfg.edit_template, screen_w, screen_h, scale);
            let custom_pos = cfg.edit_custom_pos.then_some((cfg.edit_x, cfg.edit_y));
            let (cx, cy) = edit_template::anchor_center(
                screen_w,
                screen_h,
                cfg.position,
                room_w,
                room_h,
                scale,
                self.screensaver || cfg.edit_allow_bottom,
                custom_pos,
                card_rect,
                &self.zones,
            );
            let r = RectF::new(cx - room_w * 0.5, cy - room_h * 0.5, room_w, room_h);
            return Placement {
                rect: r,
                ax: cx,
                cy,
                align: cfg.position,
                mul: 1.0,
                maxw: room_w,
                rot_deg: 0.0,
                enter: EnterKind::Column,
                dir: (0.0, 0.0),
                chorus: line.chorus,
                tilt_deg: 0.0,
            };
        }

        let margin = 26.0 * scale;
        let top_limit = screen_h
            * if self.screensaver || cfg.edit_allow_bottom {
                0.88
            } else {
                UPPER_FRAC
            };
        let chorus = line.chorus;
        let char_len = line.text.chars().count();
        let stack = Self::stacked(cfg);
        let stacked_widths = [0.11_f32, 0.14, 0.18, 0.22];
        let normal_widths = [0.18_f32, 0.24, 0.30, 0.36];

        let mut best: Option<(f32, RectF, f32, f32)> = None;
        for attempt in 0..200 {
            let (mul, maxw, bw, bh) = if !line.text.is_empty() {
                let mut mul = self.rng.range(0.95, 1.1)
                    * if char_len < 14 {
                        1.35
                    } else if char_len < 26 {
                        1.15
                    } else {
                        1.0
                    };
                if chorus {
                    mul *= 1.22;
                }
                if attempt >= 100 {
                    mul *= if attempt < 150 { 0.78 } else { 0.62 };
                }
                let frac = if stack {
                    mul *= 1.45;
                    *self.rng.choose(&stacked_widths)
                } else {
                    *self.rng.choose(&normal_widths)
                };
                let maxw = (frac * screen_w / mul).max(90.0 * scale);
                let (w, h) = measure_block(line, maxw);
                (mul, maxw, (w * mul).max(20.0), (h * mul).max(20.0))
            } else {
                (1.0, 120.0 * scale, 90.0 * scale, 34.0 * scale)
            };

            let room = top_limit - margin - bh;
            if bw > screen_w - 2.0 * margin || room < 0.0 {
                continue;
            }
            let y = margin + room * self.rng.f32().powf(1.6);
            let x = self.rng.range(margin, (screen_w - margin - bw).max(margin));
            let r = RectF::new(x, y, bw, bh);
            let padded = r.adjusted(-20.0 * scale, -14.0 * scale, 20.0 * scale, 14.0 * scale);
            let area = (bw * bh).max(1.0);
            let mut score = if self.screensaver {
                0.0
            } else {
                self.zones
                    .iter()
                    .map(|z| padded.intersection_area(*z))
                    .sum::<f32>()
                    / area
                    * 10.0
            };
            for &a in avoid {
                score += padded
                    .adjusted(-30.0 * scale, -30.0 * scale, 30.0 * scale, 30.0 * scale)
                    .intersection_area(a)
                    / area
                    * 5.0;
                if (r.center_x() - a.center_x()).abs() < screen_w * 0.18
                    && (r.center_y() - a.center_y()).abs() < screen_h * 0.15
                {
                    score += 0.6;
                }
            }
            if let Some(card) = card_rect {
                score += padded.intersection_area(card) / area * 5.0;
            }
            if best.is_none_or(|(bs, _, _, _)| score < bs) {
                best = Some((score, r, mul, maxw));
            }
            if score == 0.0 {
                break;
            }
        }

        let (r, mul, maxw) = match best {
            Some((_, r, mul, maxw)) => (r, mul, maxw),
            None => (
                RectF::new(
                    ((screen_w - 360.0 * scale) * 0.5).max(margin),
                    margin + 90.0 * scale,
                    360.0 * scale,
                    72.0 * scale,
                ),
                1.0,
                (screen_w * 0.34).max(180.0),
            ),
        };
        let cx = r.center_x();
        let align = if cx < screen_w / 3.0 {
            Position::Left
        } else if cx > 2.0 * screen_w / 3.0 {
            Position::Right
        } else {
            Position::Center
        };
        let ax = match align {
            Position::Left => r.x,
            Position::Right => r.right(),
            Position::Center => cx,
        };
        let enter_choices = [
            EnterKind::Slide,
            EnterKind::Slide,
            EnterKind::Pop,
            EnterKind::Drop,
        ];
        let enter = if chorus {
            EnterKind::Pop
        } else {
            *self.rng.choose(&enter_choices)
        };
        let dir = match align {
            Position::Left => (-1.0, 0.0),
            Position::Right => (1.0, 0.0),
            Position::Center => (0.0, -1.0),
        };
        let rots = [-4.0_f32, -3.0, -2.0, -1.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0];
        let rot_deg = *self.rng.choose(&rots);
        let tilt_sign = match align {
            Position::Left => 1.0,
            Position::Right => -1.0,
            Position::Center => 0.0,
        };
        let tilt_deg = tilt_sign * self.rng.range(26.0, 34.0);

        Placement {
            rect: r,
            ax,
            cy: r.center_y(),
            align,
            mul,
            maxw,
            rot_deg,
            enter,
            dir,
            chorus,
            tilt_deg,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn maybe_flash(
        &mut self,
        lines: &[Line],
        idx: usize,
        screen_w: f32,
        screen_h: f32,
        scale: f32,
        cfg: &Config,
        in_game: bool,
    ) {
        let line = &lines[idx];
        if cfg.title_drop == TitleDropMode::Never || !line.title_drop {
            return;
        }
        if in_game && cfg.title_drop == TitleDropMode::Desktop {
            return;
        }
        let Some((ti, tn)) = line.title_span else {
            return;
        };
        let words: Vec<&str> = line.text.split_whitespace().collect();
        if ti + tn > words.len() {
            return;
        }
        let text = words[ti..ti + tn]
            .join(" ")
            .trim_matches(|c: char| ",.!?;:…\"'()".contains(c))
            .to_uppercase();
        if text.is_empty() {
            return;
        }
        let cstart: usize = words[..ti].iter().map(|w| w.chars().count() + 1).sum();
        let start = line
            .chars
            .as_ref()
            .and_then(|c| c.get(cstart))
            .map_or(line.time_secs, |ct| ct.start);
        let end = (Self::sung_end(lines, idx) + 1.2).max(start + 2.2);

        let est_chars = text.chars().count().max(1) as f32;
        let w100 = (est_chars * 60.0).max(1.0);
        let px = if !in_game {
            (screen_h * 0.24).min(100.0 * screen_w * 0.80 / w100)
        } else {
            (screen_h * 0.14).min(100.0 * screen_w * 0.48 / w100)
        }
        .max(24.0 * scale);
        let w = (w100 * px / 100.0).min(screen_w * 0.9);
        let h = px * 1.15;
        let y = if !in_game {
            screen_h * 0.58 - h * 0.5
        } else {
            screen_h * 0.24
        };
        let rot_choices = [-3.0_f32, -2.0, -1.0, 1.0, 2.0, 3.0];
        self.flash = Some(FlashState {
            text,
            font_px: px,
            rect: RectF::new((screen_w - w) * 0.5, y, w, h),
            start,
            end,
            rot_deg: *self.rng.choose(&rot_choices),
        });
    }
}
