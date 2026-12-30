use crate::animation::lerp;
use crate::config::EditTemplate;

use super::super::types::{RectF, SimpleRng};
use super::{CameraView, PieceEnter, TemplatePlan, WordPiece, WordToken, bounds_until};

const ROW_GAP: f32 = 0.45;
const WORD_GAP: f32 = 0.42;

fn rows_of(words: Vec<WordToken>, rng: &mut SimpleRng) -> Vec<Vec<WordToken>> {
    let mut rows: Vec<Vec<WordToken>> = Vec::new();
    let total: usize = words.iter().map(|w| w.text.chars().count()).sum();
    let crowded = words.len() > 6;
    let limit = ((total as f32 / 5.5).ceil() as usize).max(7);
    for word in words {
        let joined = if let Some(row) = rows.last() {
            let used: usize = row.iter().map(|w| w.text.chars().count()).sum();
            let last_len = row.last().map_or(0, |w| w.text.chars().count());
            let cur_len = word.text.chars().count();
            let short = last_len.min(cur_len) <= 2;
            let wants_join = crowded || (short && rng.f32() < 0.75);
            wants_join && used + cur_len <= limit
        } else {
            false
        };
        if joined {
            rows.last_mut().unwrap().push(word);
        } else {
            rows.push(vec![word]);
        }
    }
    rows
}

fn row_natural(
    row: &[WordToken],
    heavy: bool,
    measure_em: &mut impl FnMut(&str, bool, bool, bool) -> f32,
) -> f32 {
    let gap = WORD_GAP * if heavy { 0.7 } else { 1.2 };
    let words_w: f32 = row
        .iter()
        .map(|w| measure_em(&w.text.to_uppercase(), heavy, false, false))
        .sum();
    words_w + gap * row.len().saturating_sub(1) as f32
}

#[allow(clippy::too_many_arguments)]
fn put_row(
    pieces: &mut Vec<WordPiece>,
    row: Vec<WordToken>,
    mut x: f32,
    y: f32,
    size: f32,
    heavy: bool,
    row_index: usize,
    measure_em: &mut impl FnMut(&str, bool, bool, bool) -> f32,
) {
    let gap = WORD_GAP * if heavy { 0.7 } else { 1.2 } * size;
    for word in row {
        let w = measure_em(&word.text.to_uppercase(), heavy, false, false) * size;
        pieces.push(WordPiece {
            word,
            romaji: String::new(),
            rect: RectF::new(x, y, w, size),
            size,
            heavy,
            italic: false,
            upright: false,
            enter: PieceEnter::Punch,
            angle_deg: 0.0,
            seed: 0,
            row_index,
            washi: false,
        });
        x += w + gap;
    }
}

fn choose_pillar(rows: &[Vec<WordToken>], rng: &mut SimpleRng) -> Option<(usize, bool)> {
    let mut choices = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        if row.len() != 1 {
            continue;
        }
        let len = row[0].text.chars().count();
        if (4..=8).contains(&len) && r + 2 < rows.len() {
            choices.push((r, true));
        }
        if r >= 1 && (3..=9).contains(&len) {
            choices.push((r, false));
        }
    }
    if choices.is_empty() || rng.f32() > 0.5 {
        return None;
    }
    Some(*rng.choose(&choices))
}

#[allow(clippy::too_many_arguments)]
fn put_left_pillar(
    pieces: &mut Vec<WordPiece>,
    word: WordToken,
    first: Vec<WordToken>,
    second: Vec<WordToken>,
    y: f32,
    prev: f32,
    block: f32,
    row_index: usize,
    measure_em: &mut impl FnMut(&str, bool, bool, bool) -> f32,
) -> (f32, f32) {
    let length = measure_em(&word.text.to_uppercase(), true, false, true).max(0.4);
    let one = row_natural(&first, true, measure_em).max(0.4);
    let two = row_natural(&second, true, measure_em).max(0.4);
    let mut thick = 1.4_f32;
    let mut a = prev;
    let mut b = prev;
    let mut tall = prev * 2.0 + ROW_GAP;
    for _ in 0..8 {
        let room = (block * 1.1 - thick - 0.35).max(1.6);
        a = (room / one).clamp(prev, prev * 2.1);
        b = (room / two).clamp(a * 0.9, a * 1.4);
        tall = a + ROW_GAP + b;
        thick = (tall / length).clamp(0.82, 2.4);
    }
    let span = length * thick;
    pieces.push(WordPiece {
        word,
        romaji: String::new(),
        rect: RectF::new(0.0, y, thick, span),
        size: thick,
        heavy: true,
        italic: false,
        upright: true,
        enter: PieceEnter::Type,
        angle_deg: 0.0,
        seed: 0,
        row_index,
        washi: false,
    });
    let x = thick + 0.35;
    put_row(pieces, first, x, y, a, true, row_index, measure_em);
    put_row(
        pieces,
        second,
        x,
        y + a + ROW_GAP,
        b,
        true,
        row_index + 1,
        measure_em,
    );
    (y + tall.max(span) + ROW_GAP, b)
}

fn put_right_pillar(
    pieces: &mut Vec<WordPiece>,
    word: WordToken,
    y: f32,
    row_index: usize,
    has_more_rows: bool,
    measure_em: &mut impl FnMut(&str, bool, bool, bool) -> f32,
) -> (f32, Option<(f32, f32)>) {
    let bottom = y - ROW_GAP;
    let near: Vec<RectF> = pieces
        .iter()
        .filter(|p| p.rect.bottom() > bottom - 3.5)
        .map(|p| p.rect)
        .collect();
    let top = near
        .iter()
        .map(|r| r.y)
        .fold(f32::INFINITY, f32::min)
        .min(bottom);
    let rows_h = (bottom - top).max(1.2);
    let length = measure_em(&word.text.to_uppercase(), true, false, true).max(0.4);
    let x = near.iter().map(|r| r.right()).fold(0.0_f32, f32::max) + 0.4;
    if has_more_rows {
        let thick = ((rows_h * 1.18) / length).clamp(1.0, 2.4);
        let span = length * thick;
        let start = top;
        pieces.push(WordPiece {
            word,
            romaji: String::new(),
            rect: RectF::new(x, start, thick, span),
            size: thick,
            heavy: true,
            italic: false,
            upright: true,
            enter: PieceEnter::Type,
            angle_deg: 0.0,
            seed: 0,
            row_index,
            washi: false,
        });
        let wall = (start + span > bottom).then_some((x - 0.35, start + span + ROW_GAP * 0.4));
        // Keep subsequent rows flowing right below `bottom` alongside the pillar instead of leaving a hole.
        (y, wall)
    } else {
        let thick = ((rows_h * 1.06) / length).clamp(0.82, 2.5);
        let span = length * thick;
        let start = top + ((rows_h - span) * 0.5).max(-0.35);
        pieces.push(WordPiece {
            word,
            romaji: String::new(),
            rect: RectF::new(x, start, thick, span),
            size: thick,
            heavy: true,
            italic: false,
            upright: true,
            enter: PieceEnter::Type,
            angle_deg: 0.0,
            seed: 0,
            row_index,
            washi: false,
        });
        (y.max(start + span + ROW_GAP), None)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn plan<F>(
    idx: usize,
    is_chorus: bool,
    mut words: Vec<WordToken>,
    leave_secs: f64,
    seed: u64,
    rng: &mut SimpleRng,
    room_w: f32,
    room_h: f32,
    screen_h: f32,
    size: f32,
    block_pillars: bool,
    measure_em: &mut F,
) -> TemplatePlan
where
    F: FnMut(&str, bool, bool, bool) -> f32,
{
    let mut pieces = Vec::new();
    let tiny = if words.len() > 1
        && words[0].text.chars().count() <= 4.min(words[1].text.chars().count().saturating_sub(1))
    {
        Some(words.remove(0))
    } else {
        None
    };
    let head = words.remove(0);
    let head_nat = measure_em(&head.text.to_uppercase(), false, false, false).max(0.4);
    let block = head_nat.clamp(3.6, 7.0);
    let head_sz = (block / head_nat).clamp(1.0, 1.5);
    let mut hang = 0.0_f32;
    if let Some(tw) = tiny {
        let small = head_sz * 0.56;
        let w = measure_em(&tw.text.to_uppercase(), false, false, false) * small;
        hang = w + 0.35;
        pieces.push(WordPiece {
            word: tw,
            romaji: String::new(),
            rect: RectF::new(-hang, 0.0, w, small),
            size: small,
            heavy: false,
            italic: false,
            upright: false,
            enter: PieceEnter::Fade,
            angle_deg: 0.0,
            seed: 0,
            row_index: 0,
            washi: false,
        });
    }
    put_row(
        &mut pieces,
        vec![head],
        0.0,
        0.0,
        head_sz,
        false,
        0,
        measure_em,
    );

    let mut y = head_sz + ROW_GAP;
    let mut prev = head_sz;
    let mut rows = rows_of(words, rng);
    let count = rows.len();
    let light_next = count > 0
        && count < 4
        && rows[0].len() == 1
        && rows[0][0].text.chars().count() <= 5
        && rng.f32() < 0.4;
    let pillar = if block_pillars {
        choose_pillar(&rows, rng)
    } else {
        None
    };

    let mut right_wall: Option<(f32, f32)> = None;
    let mut r = 0usize;
    while r < count {
        if pillar == Some((r, true)) && r + 2 < count {
            let w0 = std::mem::take(&mut rows[r]).into_iter().next().unwrap();
            let first = std::mem::take(&mut rows[r + 1]);
            let second = std::mem::take(&mut rows[r + 2]);
            let (ny, np) = put_left_pillar(
                &mut pieces,
                w0,
                first,
                second,
                y,
                prev,
                block,
                r + 1,
                measure_em,
            );
            y = ny;
            prev = np;
            r += 3;
            continue;
        }
        if pillar == Some((r, false)) {
            let w0 = std::mem::take(&mut rows[r]).into_iter().next().unwrap();
            let (ny, wall) = put_right_pillar(&mut pieces, w0, y, r + 1, r + 1 < count, measure_em);
            y = ny;
            right_wall = wall;
            r += 1;
            continue;
        }
        let row = std::mem::take(&mut rows[r]);
        let heavy = !(r == 0 && light_next);
        let last = r + 1 == count;
        let t = (r + 1) as f32 / count.max(1) as f32;
        let want = block * lerp(1.0, 1.55, t);
        let natural = row_natural(&row, heavy, measure_em).max(0.4);
        let most = prev * if r == 0 || last { 2.1 } else { 1.45 };
        let least = prev * if heavy { 1.12 } else { 1.3 };
        let mut rsize = (want / natural).clamp(least.min(5.0), most);
        if natural * rsize > block * 1.9 {
            rsize = block * 1.9 / natural;
        }
        let active_wall = right_wall.and_then(|(wx, wb)| (y < wb).then_some(wx));
        if let Some(wx) = active_wall {
            let max_w = (wx - 0.1).max(1.2);
            if natural * rsize > max_w {
                rsize = max_w / natural;
            }
        }
        let width = natural * rsize;
        let mut x = 0.0_f32;
        if let Some(wx) = active_wall {
            if last && width < wx * 0.78 && rng.f32() < 0.6 {
                x = (wx - width).max(0.0);
            }
        } else if last && width > block {
            x = -hang.min((width - block) * 0.5);
        } else if last && width < block * 0.75 && rng.f32() < 0.6 {
            let right = pieces
                .iter()
                .map(|p| p.rect.right())
                .fold(0.0_f32, f32::max);
            x = (right - width).max(0.0);
        }
        put_row(&mut pieces, row, x, y, rsize, heavy, r + 1, measure_em);
        y += rsize + ROW_GAP;
        prev = rsize;
        r += 1;
    }

    let most_unit = (screen_h * 0.06 * size).max(10.0);
    let boxes = bounds_until(&pieces);
    let mut views: Vec<CameraView> = boxes
        .iter()
        .map(|b| {
            let fit = (room_w / b.w.max(0.1))
                .min(room_h / b.h.max(0.1))
                .min(most_unit);
            CameraView {
                cx: b.center_x(),
                cy: b.center_y(),
                fit,
            }
        })
        .collect();
    let unit = views.last().map_or(most_unit, |v| v.fit);
    // Cap early camera zoom-in so entering words stay crisp and anchored near the final composition.
    let max_early_fit = unit * 1.45;
    for v in &mut views {
        v.fit = v.fit.min(max_early_fit);
    }
    let bounds = boxes
        .last()
        .copied()
        .unwrap_or(RectF::new(0.0, 0.0, 1.0, 1.0));

    let mut slices = Vec::new();
    let n = pieces.len();
    for (i, piece) in pieces.iter_mut().enumerate() {
        piece.seed = rng.next_u64();
        let enter = if piece.upright || (!piece.heavy && i > 0) {
            PieceEnter::Type
        } else if piece.heavy {
            *rng.choose(&[
                PieceEnter::Punch,
                PieceEnter::Punch,
                PieceEnter::Slide,
                PieceEnter::Rise,
            ])
        } else {
            PieceEnter::Fade
        };
        piece.enter = if i + 1 == n && piece.heavy && !piece.upright {
            PieceEnter::Punch
        } else {
            enter
        };
        if i > 0 && piece.heavy && rng.f32() < 0.5 {
            let target = (rng.next_u64() as usize) % i;
            slices.push((target, piece.word.start));
        }
    }
    let side = if rng.f32() < 0.5 { -1.0 } else { 1.0 };
    let yaw_deg = side * rng.range(9.0, 15.0);
    let roll_deg = rng.range(-2.2, 2.2);

    TemplatePlan {
        template: EditTemplate::Block,
        pieces,
        views,
        leave_secs,
        seed,
        unit,
        yaw_deg,
        roll_deg,
        slices,
        line_num: idx + 1,
        is_chorus,
        bounds,
    }
}
