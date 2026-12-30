use crate::config::{EditTemplate, Position};

use super::super::types::{RectF, SimpleRng};
use super::{CameraView, PieceEnter, TemplatePlan, WordPiece, WordToken, bounds_until};

const ROW_GAP: f32 = 0.36;
const WORD_GAP: f32 = 0.30;

fn pick_italic_flags(words: &[WordToken], is_chorus: bool) -> Vec<bool> {
    let mut ranked: Vec<(usize, f32)> = words
        .iter()
        .enumerate()
        .filter(|(_, w)| !w.is_adlib)
        .map(|(i, w)| {
            let len_bonus = (w.text.chars().count().min(10) as f32) * 0.08;
            (i, w.score + len_bonus)
        })
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));

    let target = if is_chorus {
        (words.len() / 2).clamp(1, 3)
    } else if words.len() >= 5 {
        2
    } else {
        1
    };
    let mut flags: Vec<bool> = words.iter().map(|w| w.is_adlib).collect();
    for (idx, _) in ranked.into_iter().take(target) {
        flags[idx] = true;
    }
    flags
}

#[allow(clippy::too_many_arguments)]
pub(super) fn plan<F>(
    idx: usize,
    is_chorus: bool,
    align: Position,
    words: Vec<WordToken>,
    leave_secs: f64,
    seed: u64,
    rng: &mut SimpleRng,
    room_w: f32,
    room_h: f32,
    screen_h: f32,
    size: f32,
    measure_em: &mut F,
) -> TemplatePlan
where
    F: FnMut(&str, bool, bool) -> f32,
{
    let flags = pick_italic_flags(&words, is_chorus);
    let widths: Vec<f32> = words
        .iter()
        .zip(&flags)
        .map(|(w, &it)| {
            let sz = if w.is_adlib {
                0.76
            } else if it {
                if is_chorus { 1.38 } else { 1.24 }
            } else {
                0.96
            };
            measure_em(&w.text, it && !w.is_adlib, it) * sz
        })
        .collect();

    let total_w: f32 =
        widths.iter().sum::<f32>() + WORD_GAP * widths.len().saturating_sub(1) as f32;
    let target_rows = if total_w > 13.0 || words.len() >= 7 {
        3
    } else if total_w > 6.5 || words.len() >= 4 {
        2
    } else {
        1
    };
    let max_row_w = (total_w / target_rows as f32 * 1.18).max(4.6);

    struct RowItem {
        word: WordToken,
        italic: bool,
        size: f32,
        width: f32,
    }
    let mut rows: Vec<Vec<RowItem>> = Vec::new();
    let mut cur_w = 0.0_f32;
    for (word, (&it, &w)) in words.into_iter().zip(flags.iter().zip(&widths)) {
        let sz = if word.is_adlib {
            0.76
        } else if it {
            if is_chorus { 1.38 } else { 1.24 }
        } else {
            0.96
        };
        let add = if cur_w > 0.0 { WORD_GAP + w } else { w };
        let start_new = !rows.is_empty()
            && rows.len() < 4
            && ((cur_w + add > max_row_w) || (word.is_adlib && cur_w + add > max_row_w * 0.9));
        if start_new || rows.is_empty() {
            rows.push(Vec::new());
            cur_w = 0.0;
        }
        cur_w += if cur_w > 0.0 {
            WORD_GAP + if it { 0.10 } else { 0.0 } + w
        } else {
            w
        };
        rows.last_mut().unwrap().push(RowItem {
            word,
            italic: it,
            size: sz,
            width: w,
        });
    }

    let row_widths: Vec<f32> = rows
        .iter()
        .map(|row| {
            let len = row.len();
            row.iter()
                .enumerate()
                .map(|(j, it)| {
                    let tail = if j + 1 < len && it.italic { 0.10 } else { 0.0 };
                    it.width + tail
                })
                .sum::<f32>()
                + WORD_GAP * len.saturating_sub(1) as f32
        })
        .collect();
    let block_w = row_widths.iter().copied().fold(0.0_f32, f32::max);

    let mut pieces = Vec::new();
    let mut y = 0.0_f32;
    for (row_index, (row, rw)) in rows.into_iter().zip(row_widths).enumerate() {
        let row_h = row.iter().map(|it| it.size).fold(0.96_f32, f32::max);
        let mut x = match align {
            Position::Left => 0.0,
            Position::Center => (block_w - rw) * 0.5,
            Position::Right => block_w - rw,
        };
        for item in row {
            // Align baselines closely so italic serif pops upward with magazine polish.
            let top = y + (row_h - item.size);
            pieces.push(WordPiece {
                word: item.word,
                romaji: String::new(),
                rect: RectF::new(x, top, item.width, item.size),
                size: item.size,
                heavy: item.italic,
                italic: item.italic,
                upright: false,
                enter: PieceEnter::SerifReveal,
                angle_deg: 0.0,
                seed: rng.next_u64(),
                row_index,
                washi: false,
            });
            x += item.width + WORD_GAP + if item.italic { 0.10 } else { 0.0 };
        }
        y += row_h + ROW_GAP;
    }

    let boxes = bounds_until(&pieces);
    let whole = boxes
        .last()
        .copied()
        .unwrap_or(RectF::new(0.0, 0.0, 1.0, 1.0));
    let most_unit = (screen_h * 0.056 * size).max(10.0);
    let unit = most_unit
        .min(room_w / whole.w.max(0.1))
        .min(room_h / whole.h.max(0.1))
        .max(8.0);
    let views = vec![
        CameraView {
            cx: whole.center_x(),
            cy: whole.center_y(),
            fit: unit,
        };
        pieces.len()
    ];

    TemplatePlan {
        template: EditTemplate::Editorial,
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
