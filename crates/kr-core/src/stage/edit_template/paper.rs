use crate::config::EditTemplate;

use super::super::types::{RectF, SimpleRng};
use super::{CameraView, PieceEnter, TemplatePlan, WordPiece, WordToken, bounds_until};

const HAND_STRETCH: f32 = 0.90;
pub const PAPER_ROMAJI_RATIO: f32 = 0.28;

fn word_size(word: &WordToken) -> f32 {
    if word.is_adlib {
        return 0.78;
    }
    let letters = word.text.chars().filter(|c| c.is_alphanumeric()).count();
    0.86 + 0.05 * letters.min(5) as f32 + 0.09 * word.score.min(3.0)
}

fn per_row(mut count: usize, rng: &mut SimpleRng) -> Vec<usize> {
    let mut rows = Vec::new();
    while count > 0 {
        let mut take = if count >= 7 {
            if rng.f32() < 0.65 { 3 } else { 2 }
        } else if count >= 4 {
            if rng.f32() < 0.40 { 3 } else { 2 }
        } else if count >= 2 {
            2
        } else {
            1
        };
        take = take.min(count);
        if let Some(&prev) = rows.last()
            && take == prev
            && take == 3
            && count > 3
        {
            take = 2;
        }
        rows.push(take);
        count -= take;
    }
    rows
}

#[allow(clippy::too_many_arguments)]
pub(super) fn plan<F>(
    idx: usize,
    is_chorus: bool,
    words: Vec<WordToken>,
    leave_secs: f64,
    seed: u64,
    rng: &mut SimpleRng,
    room_w: f32,
    room_h: f32,
    screen_h: f32,
    size: f32,
    romaji_italic: bool,
    measure_em: &mut F,
) -> TemplatePlan
where
    F: FnMut(&str, bool, bool) -> f32,
{
    let mut pieces = Vec::new();
    let row_counts = per_row(words.len(), rng);
    let mut iter = words.into_iter();
    let mut y = 0.0_f32;
    let mut side = if rng.f32() < 0.5 { -1.0 } else { 1.0 };
    let mut prev_row_rects: Vec<(RectF, bool)> = Vec::new();

    for (row_index, take) in row_counts.into_iter().enumerate() {
        let row: Vec<WordToken> = iter.by_ref().take(take).collect();
        if row.is_empty() {
            continue;
        }
        let sizes: Vec<f32> = row.iter().map(word_size).collect();
        let widths: Vec<f32> = row
            .iter()
            .zip(&sizes)
            .map(|(w, &sz)| {
                let main_w = measure_em(&w.text, false, false) * HAND_STRETCH * sz;
                let roma_w = if w.romaji.is_empty() {
                    0.0
                } else {
                    measure_em(&w.romaji, true, romaji_italic) * PAPER_ROMAJI_RATIO * sz
                };
                main_w.max(roma_w) + 0.30
            })
            .collect();
        let heights: Vec<f32> = row
            .iter()
            .zip(&sizes)
            .map(|(w, &sz)| {
                if w.romaji.is_empty() {
                    sz * 1.22
                } else {
                    sz * 1.54
                }
            })
            .collect();
        let row_has_romaji = row.iter().any(|w| !w.romaji.is_empty());
        // Negative gaps let adjacent cream margins overlap visibly without touching ink.
        let gaps: Vec<f32> = (0..row.len())
            .map(|_| {
                if row_has_romaji {
                    rng.range(-0.08, 0.00)
                } else {
                    rng.range(-0.10, -0.02)
                }
            })
            .collect();
        let total = widths.iter().sum::<f32>() + gaps.iter().skip(1).sum::<f32>();
        let stagger_shift = if take == 1 {
            side * rng.range(0.24, 0.58)
        } else {
            side * rng.range(0.18, 0.44)
        };
        side = -side;
        let mut x = stagger_shift - total * 0.5;
        let tall = heights.iter().copied().fold(0.0_f32, f32::max);

        // Overlap margin edges visibly; slightly lighter when romaji sits along the bottom edge.
        if row_index > 0 {
            let mut max_safe_tuck = 0.20_f32;
            let mut check_x = x;
            for (j, (width, _)) in widths.iter().zip(&heights).enumerate() {
                if j > 0 {
                    check_x += gaps[j];
                }
                let r_left = check_x;
                let r_right = check_x + width;
                for (prev_rect, prev_has_romaji) in &prev_row_rects {
                    let horiz_overlap = r_right.min(prev_rect.right()) - r_left.max(prev_rect.x);
                    if horiz_overlap > 0.02 {
                        let limit = if *prev_has_romaji { 0.08 } else { 0.14 };
                        max_safe_tuck = max_safe_tuck.min(limit);
                    }
                }
                check_x += width;
            }
            y -= max_safe_tuck;
        }

        let mut cur_row_rects = Vec::with_capacity(row.len());
        for (j, (((word, sz), width), high)) in row
            .into_iter()
            .zip(sizes)
            .zip(widths)
            .zip(heights)
            .enumerate()
        {
            if j > 0 {
                x += gaps[j];
            }
            let top = y + (tall - high) * 0.5 + rng.range(-0.04, 0.04);
            let angle = if word.is_adlib {
                rng.range(-9.0, 9.0)
            } else {
                rng.range(-6.5, 6.5)
            };
            let romaji = word.romaji.clone();
            let rect = RectF::new(x, top, width, high);
            cur_row_rects.push((rect, !romaji.is_empty()));
            pieces.push(WordPiece {
                word,
                romaji,
                rect,
                size: sz,
                heavy: false,
                italic: false,
                upright: false,
                enter: PieceEnter::Paste,
                angle_deg: angle,
                seed: rng.next_u64(),
                row_index,
                washi: false,
            });
            x += width;
        }
        prev_row_rects = cur_row_rects;
        y += tall;
    }

    if let Some(first) = pieces.first_mut() {
        first.washi = true;
    }
    if pieces.len() >= 4 {
        let last_main = pieces
            .iter()
            .rposition(|p| !p.word.is_adlib)
            .unwrap_or(pieces.len() - 1);
        if last_main > 0 {
            pieces[last_main].washi = true;
        }
    }

    let boxes = bounds_until(&pieces);
    let whole = boxes
        .last()
        .copied()
        .unwrap_or(RectF::new(0.0, 0.0, 1.0, 1.0));
    let unit = (screen_h * 0.053 * size)
        .min(room_w / whole.w.max(0.1))
        .min(room_h / whole.h.max(0.1))
        .max(6.0);
    let views: Vec<CameraView> = boxes
        .iter()
        .map(|b| CameraView {
            cx: b.center_x(),
            cy: b.center_y(),
            fit: unit,
        })
        .collect();

    TemplatePlan {
        template: EditTemplate::Paper,
        pieces,
        views,
        leave_secs,
        seed,
        unit,
        yaw_deg: 0.0,
        roll_deg: 0.0,
        slices: Vec::new(),
        line_num: idx + 1,
        is_chorus,
        bounds: whole,
    }
}
