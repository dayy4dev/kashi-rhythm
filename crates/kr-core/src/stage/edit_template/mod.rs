mod block;
mod editorial;
mod paper;
mod tokens;

pub use paper::PAPER_ROMAJI_RATIO;
pub use tokens::{is_cjk, tokenize_cjk, tokenize_with_spans};

use crate::animation::clamp01;
use crate::config::{EditTemplate, Position};
use crate::lyrics::analysis::{is_common_word, word_key};
use crate::lyrics::model::Line;

use super::types::{RectF, SimpleRng};

const LINGER_SECS: f64 = 1.5;

#[derive(Debug, Clone)]
pub struct WordToken {
    pub text: String,
    pub romaji: String,
    pub cstart: usize,
    pub start: f64,
    pub score: f32,
    pub is_adlib: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceEnter {
    Punch,
    Slide,
    Rise,
    Type,
    Fade,
    Paste,
    SerifReveal,
}

#[derive(Debug, Clone)]
pub struct WordPiece {
    pub word: WordToken,
    pub romaji: String,
    pub rect: RectF,
    pub size: f32,
    pub heavy: bool,
    pub italic: bool,
    pub upright: bool,
    pub enter: PieceEnter,
    pub angle_deg: f32,
    pub seed: u64,
    pub row_index: usize,
    pub washi: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct CameraView {
    pub cx: f32,
    pub cy: f32,
    pub fit: f32,
}

#[derive(Debug, Clone)]
pub struct TemplatePlan {
    pub template: EditTemplate,
    pub pieces: Vec<WordPiece>,
    pub views: Vec<CameraView>,
    pub leave_secs: f64,
    pub seed: u64,
    pub unit: f32,
    pub yaw_deg: f32,
    pub roll_deg: f32,
    pub slices: Vec<(usize, f64)>,
    pub line_num: usize,
    pub is_chorus: bool,
    pub bounds: RectF,
}

pub fn line_seed(idx: usize, text: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in (idx as u64).to_le_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^= 0x3A;
    h = h.wrapping_mul(0x0100_0000_01b3);
    for b in text.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

pub fn word_starts(line: &Line, tokens: &[(String, usize)], next_time: f64) -> Vec<f64> {
    let text_len = line.text.chars().count();
    if let Some(ref chars) = line.chars
        && chars.len() == text_len
    {
        return tokens
            .iter()
            .map(|(_, at)| chars.get(*at).map_or(line.time_secs, |c| c.start))
            .collect();
    }
    let room = (next_time - line.time_secs).max(0.4);
    let total = (room * 0.72).min(0.34 * tokens.len() as f64);
    let weights: Vec<f64> = tokens
        .iter()
        .map(|(w, _)| (w.chars().count() + 2) as f64)
        .collect();
    let span: f64 = weights.iter().sum::<f64>().max(1.0);
    let mut done = 0.0;
    let mut out = Vec::with_capacity(tokens.len());
    for w in weights {
        out.push(line.time_secs + total * done / span);
        done += w;
    }
    out
}

pub fn word_score(
    line: &Line,
    word_lines: &std::collections::HashMap<String, usize>,
    word: &str,
    cstart: usize,
    word_index: usize,
) -> f32 {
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
        let line_cnt = word_lines.get(&key).copied().unwrap_or(1);
        score += 1.5 * clamp01((line_cnt.saturating_sub(1) as f32) / 5.0);
    }
    score
}

pub fn build_tokens(
    lines: &[Line],
    idx: usize,
    word_lines: &std::collections::HashMap<String, usize>,
) -> Vec<WordToken> {
    build_tokens_impl(lines, idx, word_lines, false)
}

fn build_tokens_impl(
    lines: &[Line],
    idx: usize,
    word_lines: &std::collections::HashMap<String, usize>,
    include_romaji: bool,
) -> Vec<WordToken> {
    let line = &lines[idx];
    let next_t = lines
        .get(idx + 1)
        .map_or(line.time_secs + 6.0, |l| l.time_secs);
    let found: Vec<(String, usize, String)> = if include_romaji {
        tokenize_with_spans(&line.text, &line.romaji_spans)
    } else {
        tokenize_cjk(&line.text)
            .into_iter()
            .map(|(t, c)| (t, c, String::new()))
            .collect()
    };
    let pairs: Vec<(String, usize)> = found.iter().map(|(t, c, _)| (t.clone(), *c)).collect();
    let starts = word_starts(line, &pairs, next_t);
    let mut words: Vec<WordToken> = found
        .into_iter()
        .zip(starts)
        .enumerate()
        .map(|(i, ((text, cstart, romaji), start))| {
            let score = word_score(line, word_lines, &text, cstart, i);
            WordToken {
                text,
                romaji,
                cstart,
                start,
                score,
                is_adlib: false,
            }
        })
        .collect();
    if !line.adlib.is_empty() {
        let last = words.last().map_or(line.time_secs, |w| w.start);
        let at = line.adlib_time_secs.unwrap_or(last + 0.2);
        let adlib_romaji = if include_romaji {
            line.adlib_romaji.trim().to_owned()
        } else {
            String::new()
        };
        words.push(WordToken {
            text: format!("({})", line.adlib),
            romaji: adlib_romaji,
            cstart: usize::MAX,
            start: at,
            score: 0.0,
            is_adlib: true,
        });
    }
    words.sort_by(|a, b| a.start.total_cmp(&b.start));
    words
}

pub fn bounds_until(pieces: &[WordPiece]) -> Vec<RectF> {
    let mut out = Vec::with_capacity(pieces.len());
    let mut acc: Option<RectF> = None;
    for p in pieces {
        let u = match acc {
            Some(b) => b.union(p.rect),
            None => p.rect,
        };
        acc = Some(u);
        out.push(u);
    }
    out
}

pub fn settle_camera_pieces(
    views: &[CameraView],
    pieces: &[WordPiece],
    pos_secs: f64,
    lead: f64,
    length: f64,
) -> (f32, f32, f32) {
    if views.is_empty() {
        return (0.0, 0.0, 1.0);
    }
    let mut cx = views[0].cx;
    let mut cy = views[0].cy;
    let mut fit = views[0].fit;
    let denom = length.max(0.01);
    for k in 1..views.len().min(pieces.len()) {
        let t = clamp01(((pos_secs - pieces[k].word.start + lead) / denom) as f32);
        if t <= 0.0 {
            break;
        }
        let e = t * t * (3.0 - 2.0 * t);
        cx += (views[k].cx - views[k - 1].cx) * e;
        cy += (views[k].cy - views[k - 1].cy) * e;
        fit += (views[k].fit - views[k - 1].fit) * e;
    }
    (cx, cy, fit)
}

pub fn settle_camera(
    views: &[CameraView],
    starts: &[f64],
    pos_secs: f64,
    lead: f64,
    length: f64,
) -> (f32, f32, f32) {
    if views.is_empty() {
        return (0.0, 0.0, 1.0);
    }
    let mut cx = views[0].cx;
    let mut cy = views[0].cy;
    let mut fit = views[0].fit;
    let denom = length.max(0.01);
    for k in 1..views.len().min(starts.len()) {
        let t = clamp01(((pos_secs - starts[k] + lead) / denom) as f32);
        if t <= 0.0 {
            break;
        }
        let e = t * t * (3.0 - 2.0 * t);
        cx += (views[k].cx - views[k - 1].cx) * e;
        cy += (views[k].cy - views[k - 1].cy) * e;
        fit += (views[k].fit - views[k - 1].fit) * e;
    }
    (cx, cy, fit)
}

/// Critically damped step superposition for the optional Calm camera feel.
pub fn settle_camera_calm_pieces(
    views: &[CameraView],
    pieces: &[WordPiece],
    pos_secs: f64,
    tau_secs: f64,
) -> (f32, f32, f32) {
    if views.is_empty() {
        return (0.0, 0.0, 1.0);
    }
    let mut cx = views[0].cx;
    let mut cy = views[0].cy;
    let mut fit = views[0].fit;
    let tau = tau_secs.max(0.02);
    for k in 1..views.len().min(pieces.len()) {
        let dt = pos_secs - pieces[k].word.start;
        if dt <= 0.0 {
            break;
        }
        let u = dt / tau;
        let e = if u > 12.0 {
            1.0
        } else {
            (1.0 - (1.0 + u) * (-u).exp()) as f32
        };
        cx += (views[k].cx - views[k - 1].cx) * e;
        cy += (views[k].cy - views[k - 1].cy) * e;
        fit += (views[k].fit - views[k - 1].fit) * e;
    }
    (cx, cy, fit)
}

pub fn settle_camera_calm(
    views: &[CameraView],
    starts: &[f64],
    pos_secs: f64,
    tau_secs: f64,
) -> (f32, f32, f32) {
    if views.is_empty() {
        return (0.0, 0.0, 1.0);
    }
    let mut cx = views[0].cx;
    let mut cy = views[0].cy;
    let mut fit = views[0].fit;
    let tau = tau_secs.max(0.02);
    for k in 1..views.len().min(starts.len()) {
        let dt = pos_secs - starts[k];
        if dt <= 0.0 {
            break;
        }
        let u = dt / tau;
        let e = if u > 12.0 {
            1.0
        } else {
            (1.0 - (1.0 + u) * (-u).exp()) as f32
        };
        cx += (views[k].cx - views[k - 1].cx) * e;
        cy += (views[k].cy - views[k - 1].cy) * e;
        fit += (views[k].fit - views[k - 1].fit) * e;
    }
    (cx, cy, fit)
}

pub fn room_box(template: EditTemplate, screen_w: f32, screen_h: f32, size: f32) -> (f32, f32) {
    let (w_share, h_share) = match template {
        EditTemplate::Block => (0.32, 0.46),
        EditTemplate::Paper => (0.22, 0.38),
        EditTemplate::Editorial => (0.36, 0.36),
        EditTemplate::Original => (0.30, 0.46),
    };
    (
        (screen_w * 0.90).min(screen_w * w_share * size).max(96.0),
        (screen_h * 0.82).min(screen_h * h_share * size).max(72.0),
    )
}

/// Computes the template center while keeping the user's chosen template size intact.
#[allow(clippy::too_many_arguments)]
pub fn anchor_center(
    screen_w: f32,
    screen_h: f32,
    align: Position,
    room_w: f32,
    room_h: f32,
    scale: f32,
    allow_bottom: bool,
    custom_pos: Option<(f32, f32)>,
    card_rect: Option<RectF>,
    zones: &[RectF],
) -> (f32, f32) {
    if let Some((nx, ny)) = custom_pos {
        // Map the UI canvas safe range (0.10..=0.90, 0.11..=0.89) across the full monitor edge-to-edge.
        let u = ((nx - 0.10) / 0.80).clamp(0.0, 1.0);
        let v = ((ny - 0.11) / 0.78).clamp(0.0, 1.0);
        let margin = 16.0;
        let pad_x = (room_w * 0.5 + margin).min(screen_w * 0.48);
        let pad_y = (room_h * 0.5 + margin).min(screen_h * 0.48);
        let cx = pad_x + (screen_w - pad_x * 2.0).max(0.0) * u;
        let cy = pad_y + (screen_h - pad_y * 2.0).max(0.0) * v;
        return (cx, cy);
    }
    let margin = (28.0 * scale.max(0.5)).max(20.0);
    let max_y = (screen_h * if allow_bottom { 0.86 } else { 0.56 }).max(margin + room_h * 0.5);
    let cx = match align {
        Position::Left => (margin + room_w * 0.5).min(screen_w * 0.5),
        Position::Center => screen_w * 0.5,
        Position::Right => (screen_w - margin - room_w * 0.5).max(screen_w * 0.5),
    };
    let mut base_y = (margin + room_h * 0.48).max(screen_h * 0.22);
    if let Some(cr) = card_rect
        && (cx - cr.center_x()).abs() < (room_w + cr.w) * 0.5
    {
        base_y = base_y.max(cr.bottom() + 26.0 + room_h * 0.42);
    }
    let min_cy = margin + room_h * 0.5;
    let max_cy = (max_y - room_h * 0.5).max(min_cy);
    base_y = base_y.clamp(min_cy, max_cy);

    // Nudge vertically if overlapping a forbidden zone, without reducing template size.
    let mut best_y = base_y;
    let mut best_score = f32::INFINITY;
    for step in 0..=8 {
        let frac = step as f32 / 8.0;
        let cy = min_cy + (max_cy - min_cy) * frac;
        let cand = RectF::new(cx - room_w * 0.5, cy - room_h * 0.5, room_w, room_h);
        let mut score = zones
            .iter()
            .map(|z| cand.intersection_area(*z))
            .sum::<f32>();
        if let Some(cr) = card_rect {
            score += cand.intersection_area(cr) * 1.5;
        }
        score += (cy - base_y).abs() * 0.25;
        if score < best_score {
            best_score = score;
            best_y = cy;
        }
    }
    (cx, best_y)
}

pub fn leave_time(lines: &[Line], idx: usize, words: &[WordToken], lead: f64) -> f64 {
    let line = &lines[idx];
    let last = words.last().map_or(line.time_secs, |w| w.start) + 0.3;
    let next_t = lines
        .get(idx + 1)
        .map_or(line.time_secs + 6.0, |l| l.time_secs);
    let end = super::Stage::sung_end(lines, idx) + LINGER_SECS;
    last.max((next_t - lead).min(end))
}

#[allow(clippy::too_many_arguments)]
pub fn plan_template<F>(
    template: EditTemplate,
    idx: usize,
    lines: &[Line],
    word_lines: &std::collections::HashMap<String, usize>,
    align: Position,
    screen_w: f32,
    screen_h: f32,
    size: f32,
    block_pillars: bool,
    mut measure_em: F,
) -> Option<TemplatePlan>
where
    F: FnMut(&str, bool, bool) -> f32,
{
    plan_template_opts(
        template,
        idx,
        lines,
        word_lines,
        align,
        screen_w,
        screen_h,
        size,
        block_pillars,
        false,
        false,
        &mut |text, heavy, italic, _| measure_em(text, heavy, italic),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn plan_template_opts<F>(
    template: EditTemplate,
    idx: usize,
    lines: &[Line],
    word_lines: &std::collections::HashMap<String, usize>,
    align: Position,
    screen_w: f32,
    screen_h: f32,
    size: f32,
    block_pillars: bool,
    paper_romaji: bool,
    paper_romaji_italic: bool,
    measure_em: &mut F,
) -> Option<TemplatePlan>
where
    F: FnMut(&str, bool, bool, bool) -> f32,
{
    let line = lines.get(idx)?;
    if line.text.trim().is_empty() {
        return None;
    }
    let include_romaji = template == EditTemplate::Paper && paper_romaji;
    let words = build_tokens_impl(lines, idx, word_lines, include_romaji);
    if words.is_empty() {
        return None;
    }
    let seed = line_seed(idx, &line.text);
    let mut rng = SimpleRng::new(seed);
    let (room_w, room_h) = room_box(template, screen_w, screen_h, size);
    let leave_secs = leave_time(lines, idx, &words, template.lead_secs());

    match template {
        EditTemplate::Block => Some(block::plan(
            idx,
            line.chorus,
            words,
            leave_secs,
            seed,
            &mut rng,
            room_w,
            room_h,
            screen_h,
            size,
            block_pillars,
            measure_em,
        )),
        EditTemplate::Paper => Some(paper::plan(
            idx,
            line.chorus,
            words,
            leave_secs,
            seed,
            &mut rng,
            room_w,
            room_h,
            screen_h,
            size,
            paper_romaji_italic,
            &mut |text, heavy, italic| measure_em(text, heavy, italic, false),
        )),
        EditTemplate::Editorial => Some(editorial::plan(
            idx,
            line.chorus,
            align,
            words,
            leave_secs,
            seed,
            &mut rng,
            room_w,
            room_h,
            screen_h,
            size,
            &mut |text, heavy, italic| measure_em(text, heavy, italic, false),
        )),
        EditTemplate::Original => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn rough_measure(text: &str, heavy: bool, _italic: bool) -> f32 {
        let char_w = if heavy { 0.62 } else { 0.56 };
        (text.chars().count().max(1) as f32 * char_w).max(0.4)
    }

    #[test]
    fn tokenize_splits_long_cjk_runs_and_preserves_offsets() {
        let tokens = tokenize_cjk("君の声が聞こえる夜 world");
        assert!(tokens.len() >= 3);
        assert_eq!(tokens[0].1, 0);
        assert_eq!(tokens.last().unwrap().0, "world");
    }

    #[test]
    fn block_paper_editorial_produce_deterministic_plans() {
        let lines = vec![
            Line::new(0.0, "Dancing through the neon rain tonight"),
            Line::new(4.0, "Next line"),
        ];
        let wl = HashMap::new();
        for tpl in [
            EditTemplate::Block,
            EditTemplate::Paper,
            EditTemplate::Editorial,
        ] {
            let p1 = plan_template(
                tpl,
                0,
                &lines,
                &wl,
                Position::Center,
                1920.0,
                1080.0,
                1.0,
                true,
                rough_measure,
            )
            .expect("plan");
            let p2 = plan_template(
                tpl,
                0,
                &lines,
                &wl,
                Position::Center,
                1920.0,
                1080.0,
                1.0,
                true,
                rough_measure,
            )
            .expect("plan");
            assert_eq!(p1.pieces.len(), 6);
            assert_eq!(p1.seed, p2.seed);
            assert_eq!(p1.pieces[0].rect, p2.pieces[0].rect);
            assert!(p1.bounds.w > 0.0 && p1.bounds.h > 0.0);
            assert!(!p1.views.is_empty());
        }
    }

    #[test]
    fn paper_plan_handles_single_word_and_marks_washi() {
        let mut line = Line::new(1.0, "Hello");
        line.adlib = "yeah".to_owned();
        let lines = vec![line, Line::new(5.0, "Again")];
        let p = plan_template(
            EditTemplate::Paper,
            0,
            &lines,
            &HashMap::new(),
            Position::Left,
            1920.0,
            1080.0,
            0.3,
            true,
            rough_measure,
        )
        .expect("paper plan");
        assert_eq!(p.pieces.len(), 2);
        assert!(p.pieces.iter().any(|pc| pc.washi));
        assert!(p.pieces.iter().any(|pc| pc.word.is_adlib));
        assert!(p.unit > 0.0);
    }

    #[test]
    fn anchor_center_respects_notch_card_and_zones() {
        let card = RectF::new(785.0, 0.0, 350.0, 108.0);
        let (_, cy) = anchor_center(
            1920.0,
            1080.0,
            Position::Center,
            320.0,
            180.0,
            1.0,
            false,
            None,
            Some(card),
            &[],
        );
        assert!(cy > card.bottom());

        let (cx_custom, cy_custom) = anchor_center(
            1920.0,
            1080.0,
            Position::Center,
            320.0,
            180.0,
            1.0,
            false,
            Some((0.90, 0.89)),
            Some(card),
            &[],
        );
        assert!((cx_custom - (1920.0 - 176.0)).abs() < 1.0);
        assert!((cy_custom - (1080.0 - 106.0)).abs() < 1.0);
    }

    #[test]
    fn settle_camera_interpolates_smoothly() {
        let views = vec![
            CameraView {
                cx: 0.0,
                cy: 0.0,
                fit: 100.0,
            },
            CameraView {
                cx: 10.0,
                cy: 4.0,
                fit: 80.0,
            },
        ];
        let starts = vec![0.0, 1.0];
        let (cx0, _, fit0) = settle_camera(&views, &starts, 0.2, 0.1, 0.26);
        assert_eq!(cx0, 0.0);
        assert_eq!(fit0, 100.0);
        let (cx1, _, fit1) = settle_camera(&views, &starts, 1.5, 0.1, 0.26);
        assert!((cx1 - 10.0).abs() < 0.01);
        assert!((fit1 - 80.0).abs() < 0.01);
    }

    #[test]
    fn block_right_pillar_avoids_large_gap_and_caps_early_zoom() {
        let lines = vec![
            Line::new(0.0, "I gave a second chance to Cupid"),
            Line::new(4.0, "Next line"),
        ];
        let wl = HashMap::new();
        let p = plan_template(
            EditTemplate::Block,
            0,
            &lines,
            &wl,
            Position::Right,
            1920.0,
            1080.0,
            0.92,
            true,
            rough_measure,
        )
        .expect("block plan");
        let max_fit = p.views.iter().map(|v| v.fit).fold(0.0_f32, f32::max);
        assert!(
            max_fit <= p.unit * 1.46,
            "max_fit={max_fit} unit={}",
            p.unit
        );

        let mut horiz: Vec<_> = p.pieces.iter().filter(|pc| !pc.upright).collect();
        horiz.sort_by(|a, b| a.rect.y.total_cmp(&b.rect.y));
        for w in horiz.windows(2) {
            if (w[1].rect.y - w[0].rect.y).abs() < 0.01 {
                continue;
            }
            let gap = w[1].rect.y - w[0].rect.bottom();
            assert!(
                gap < 1.2,
                "unexpected vertical gap {gap:.2} between '{}' and '{}'",
                w[0].word.text,
                w[1].word.text
            );
        }
        let pillars: Vec<_> = p.pieces.iter().filter(|pc| pc.upright).collect();
        for pil in pillars {
            for h in &horiz {
                let overlap_x = h.rect.right().min(pil.rect.right()) - h.rect.x.max(pil.rect.x);
                let overlap_y = h.rect.bottom().min(pil.rect.bottom()) - h.rect.y.max(pil.rect.y);
                assert!(
                    overlap_x <= 0.05 || overlap_y <= 0.05,
                    "pillar '{}' overlaps '{}'",
                    pil.word.text,
                    h.word.text
                );
            }
        }
    }
}
