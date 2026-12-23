use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Weight,
};
use kr_core::config::{Config, Position, RgbColor};
use kr_core::lyrics::model::Line;
use kr_core::stage::RectF;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

use super::{LayoutRow, LayoutWord, StageRenderer};

pub(crate) const MAX_LYRIC_ROWS: usize = 4;

pub(crate) fn wrap_words_capped(
    font_system: &mut FontSystem,
    text: &str,
    font_name: &str,
    base_px: f32,
    maxw: f32,
    max_rows: usize,
) -> (Vec<LayoutRow>, f32) {
    let limit = max_rows.max(1);
    let mut px = base_px;
    let min_px = (base_px * 0.58).max(12.0);
    let (mut rows, _) = wrap_words(font_system, text, font_name, px, maxw);
    while rows.len() > limit && px > min_px {
        px = (px * 0.90).max(min_px);
        (rows, _) = wrap_words(font_system, text, font_name, px, maxw);
        if (px - min_px).abs() < 0.01 {
            break;
        }
    }
    if rows.len() > limit {
        let space = StageRenderer::measure_text_width(
            font_system,
            " ",
            font_name,
            px,
            Weight::BLACK,
            false,
        )
        .max(px * 0.28);
        let overflow = rows.split_off(limit);
        let last = rows.last_mut().expect("limit >= 1");
        let mut x = if last.words.is_empty() {
            0.0
        } else {
            last.row_w + space
        };
        for row in overflow {
            for mut w in row.words {
                w.x = x;
                x += w.w + space;
                last.words.push(w);
            }
        }
        last.row_w = (x - space).max(0.0);
    }
    (rows, px)
}

pub(crate) fn wrap_words(
    font_system: &mut FontSystem,
    text: &str,
    font_name: &str,
    px: f32,
    maxw: f32,
) -> (Vec<LayoutRow>, f32) {
    let space =
        StageRenderer::measure_text_width(font_system, " ", font_name, px, Weight::BLACK, false)
            .max(px * 0.28);
    let mut rows = Vec::new();
    let mut cur_words = Vec::new();
    let mut x = 0.0_f32;
    let mut cstart = 0usize;

    for (word_idx, word) in text.split_whitespace().enumerate() {
        let ww = StageRenderer::measure_text_width(
            font_system,
            word,
            font_name,
            px,
            Weight::BLACK,
            false,
        );
        if !cur_words.is_empty() && x + ww > maxw {
            rows.push(LayoutRow {
                words: cur_words,
                row_w: (x - space).max(0.0),
            });
            cur_words = Vec::new();
            x = 0.0;
        }
        cur_words.push(LayoutWord {
            text: word.to_owned(),
            x,
            w: ww,
            cstart,
            word_index: word_idx,
        });
        x += ww + space;
        cstart += word.chars().count() + 1;
    }
    if !cur_words.is_empty() {
        rows.push(LayoutRow {
            words: cur_words,
            row_w: (x - space).max(0.0),
        });
    }
    (rows, px * 1.05)
}

pub(crate) fn wrap_translation(
    font_system: &mut FontSystem,
    text: &str,
    font_name: &str,
    px: f32,
    italic: bool,
    maxw: f32,
) -> Vec<String> {
    let limit = (maxw * 1.2).max(px * 18.0);
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cand = if cur.is_empty() {
            word.to_owned()
        } else {
            format!("{cur} {word}")
        };
        let cw = StageRenderer::measure_text_width(
            font_system,
            &cand,
            font_name,
            px,
            Weight::SEMIBOLD,
            italic,
        );
        if !cur.is_empty() && cw > limit {
            out.push(cur);
            cur = word.to_owned();
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    if out.len() > 3 {
        let tail = out.split_off(2).join(" ");
        out.push(tail);
    }
    out
}

pub(crate) fn char_idx_from_byte(text: &str, byte_idx: usize) -> usize {
    text.get(..byte_idx)
        .map_or_else(|| text.chars().count(), |s| s.chars().count())
}

pub(crate) fn row_has_romaji(row: &LayoutRow, full_text: &str, line: &Line) -> bool {
    row.words.iter().any(|w| {
        let wend = w.cstart + w.text.chars().count();
        line.romaji_spans.iter().any(|sp| {
            let s = char_idx_from_byte(full_text, sp.byte_start);
            let e = char_idx_from_byte(full_text, sp.byte_end);
            s < wend && e > w.cstart
        })
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_ruby(
    font_system: &mut FontSystem,
    row: &LayoutRow,
    x0: f32,
    main_px: f32,
    ruby_px: f32,
    cfg: &Config,
    scale: f32,
    line: &Line,
) -> Vec<(String, f32, f32, usize, usize)> {
    let gap = (3.0 * scale).max(2.0);
    let mut placed = Vec::new();
    let mut prev_right = f32::NEG_INFINITY;
    for w in &row.words {
        let wlen = w.text.chars().count();
        let wend = w.cstart + wlen;
        for sp in &line.romaji_spans {
            if sp.reading.is_empty() {
                continue;
            }
            let s_ci = char_idx_from_byte(&line.text, sp.byte_start);
            let e_ci = char_idx_from_byte(&line.text, sp.byte_end);
            if e_ci <= w.cstart || s_ci >= wend {
                continue;
            }
            let ls = s_ci.saturating_sub(w.cstart);
            let le = (e_ci - w.cstart).min(wlen);
            if le <= ls {
                continue;
            }
            let x_left = StageRenderer::measure_text_width(
                font_system,
                prefix_chars(&w.text, ls),
                &cfg.font,
                main_px,
                Weight::BLACK,
                false,
            );
            let x_right = StageRenderer::measure_text_width(
                font_system,
                prefix_chars(&w.text, le),
                &cfg.font,
                main_px,
                Weight::BLACK,
                false,
            );
            let cx = x0 + w.x + (x_left + x_right) * 0.5;
            let rw = StageRenderer::measure_text_width(
                font_system,
                &sp.reading,
                &cfg.font,
                ruby_px,
                Weight::SEMIBOLD,
                cfg.romaji.italic,
            );
            let rx = (cx - rw * 0.5).max(prev_right + gap);
            prev_right = rx + rw;
            placed.push((sp.reading.clone(), rx, rw, w.word_index, s_ci));
        }
    }
    placed
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_dots(
    pixmap: &mut Pixmap,
    transform: Transform,
    align: Position,
    cols: [[u8; 3]; 3],
    now_secs: f64,
    beat: f32,
    s: f32,
    alpha: f32,
) {
    let r = 6.0 * s;
    let step = 22.0 * s;
    let total = step * 2.0;
    let x0 = match align {
        Position::Left => r,
        Position::Right => -total - r,
        Position::Center => -total * 0.5,
    };
    for (k, col) in cols.iter().enumerate() {
        let pulse = 0.5 + 0.5 * ((now_secs * 4.0 - k as f64 * 0.9).sin() as f32);
        let a = ((0.35 + 0.65 * pulse) * alpha).clamp(0.0, 1.0);
        let rr = r * (0.8 + 0.35 * pulse + 0.3 * beat);
        let mut pb = PathBuilder::new();
        pb.push_circle(x0 + k as f32 * step, -4.0 * s * pulse, rr);
        if let Some(circle) = pb.finish() {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(col[0], col[1], col[2], (a * 255.0).round() as u8);
            pixmap.fill_path(&circle, &paint, FillRule::Winding, transform, None);
        }
    }
}

pub(crate) fn draw_particles(
    pixmap: &mut Pixmap,
    origin: (f32, f32),
    particles: &[kr_core::stage::Particle],
    cols: [[u8; 3]; 3],
    overlay_alpha: f32,
) {
    for pt in particles {
        let a = ((pt.life / pt.max_life).clamp(0.0, 1.0) * overlay_alpha).clamp(0.0, 1.0);
        if a <= 0.01 {
            continue;
        }
        let col = cols[pt.color_idx % cols.len()];
        let mut pb = PathBuilder::new();
        pb.push_circle(pt.x - origin.0, pt.y - origin.1, pt.size);
        if let Some(circle) = pb.finish() {
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            paint.set_color_rgba8(col[0], col[1], col[2], (a * 255.0).round() as u8);
            pixmap.fill_path(
                &circle,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
}

pub(crate) fn compute_toast_rect(
    font_system: &mut FontSystem,
    text: &str,
    cfg: &Config,
    s: f32,
    screen_w: f32,
    card_rect: Option<RectF>,
) -> RectF {
    let px = (13.0 * s).max(10.0);
    let tw = StageRenderer::measure_text_width(
        font_system,
        text,
        "Segoe UI Variable Text",
        px,
        Weight::NORMAL,
        false,
    );
    let w = tw + 26.0 * s;
    let h = px * 1.25 + 14.0 * s;
    let (cx, y) = if let Some(cr) = card_rect {
        (cr.center_x(), cr.bottom() + 8.0 * s)
    } else {
        (screen_w * 0.5, 116.0 * s)
    };
    let _ = cfg;
    RectF::new(
        (cx - w * 0.5).clamp(8.0, (screen_w - w - 8.0).max(8.0)),
        y,
        w,
        h,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_toast(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    pixmap: &mut Pixmap,
    origin: (f32, f32),
    text: &str,
    rect: RectF,
    _cfg: &Config,
    s: f32,
) {
    let rx = rect.x - origin.0;
    let ry = rect.y - origin.1;
    let r = rect.h * 0.5;
    if let Some(path) = round_rect_path(rx, ry, rect.w, rect.h, r) {
        let mut bg = Paint {
            anti_alias: true,
            ..Default::default()
        };
        bg.set_color_rgba8(18, 18, 24, 232);
        pixmap.fill_path(&path, &bg, FillRule::Winding, Transform::identity(), None);
        let mut border = Paint {
            anti_alias: true,
            ..Default::default()
        };
        border.set_color_rgba8(255, 255, 255, 42);
        pixmap.stroke_path(
            &path,
            &border,
            &Stroke {
                width: 1.0,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }

    let px = (13.0 * s).max(10.0);
    let mut buf = Buffer::new(font_system, Metrics::new(px, px * 1.25));
    buf.set_size(None, None);
    buf.set_text(
        text,
        &Attrs::new()
            .family(Family::Name("Segoe UI Variable Text"))
            .weight(Weight::NORMAL),
        Shaping::Advanced,
        None,
    );
    buf.shape_until_scroll(font_system, false);
    let bw = pixmap.width() as usize;
    let bh = pixmap.height() as usize;
    let data = pixmap.data_mut();
    let ox = (rx + 13.0 * s).round() as i32;
    let oy = (ry + 7.0 * s).round() as i32;
    if let Some(run) = buf.layout_runs().next() {
        let line_y = run.line_y;
        for glyph in run.glyphs {
            let physical = glyph.physical((0.0, 0.0), 1.0);
            let Some(img) = swash_cache.get_image(font_system, physical.cache_key) else {
                continue;
            };
            if img.content != SwashContent::Mask {
                continue;
            }
            let gx0 = ox + physical.x + img.placement.left;
            let gy0 = oy + line_y.round() as i32 + physical.y - img.placement.top;
            let iw = img.placement.width as usize;
            let ih = img.placement.height as usize;
            for py in 0..ih {
                let dy = gy0 + py as i32;
                if dy < 0 || dy >= bh as i32 {
                    continue;
                }
                for px_i in 0..iw {
                    let dx = gx0 + px_i as i32;
                    if dx < 0 || dx >= bw as i32 {
                        continue;
                    }
                    let a = (img.data[py * iw + px_i] as f32 / 255.0) * 0.94;
                    if a <= 0.004 {
                        continue;
                    }
                    let inv = 1.0 - a;
                    let idx = (dy as usize * bw + dx as usize) * 4;
                    data[idx] = (255.0 * a + data[idx] as f32 * inv)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    data[idx + 1] = (255.0 * a + data[idx + 1] as f32 * inv)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    data[idx + 2] = (255.0 * a + data[idx + 2] as f32 * inv)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    data[idx + 3] = (255.0 * a + data[idx + 3] as f32 * inv)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

pub(crate) fn round_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let right = x + w;
    let bottom = y + h;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(right - r, y);
    pb.quad_to(right, y, right, y + r);
    pb.line_to(right, bottom - r);
    pb.quad_to(right, bottom, right - r, bottom);
    pb.line_to(x + r, bottom);
    pb.quad_to(x, bottom, x, bottom - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

pub(crate) fn prefix_chars(text: &str, count: usize) -> &str {
    match text.char_indices().nth(count) {
        Some((byte_idx, _)) => &text[..byte_idx],
        None => text,
    }
}

pub(crate) fn rgb_u32(c: RgbColor) -> u32 {
    ((c.r as u32) << 16) | ((c.g as u32) << 8) | (c.b as u32)
}

pub(crate) fn rgb_arr_u32(c: [u8; 3]) -> u32 {
    ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn composite_mask_rgba(
    dst: &mut [u8],
    w: usize,
    h: usize,
    mask: &[u8],
    offset_x: i32,
    offset_y: i32,
    rgb: [u8; 3],
    opacity: f32,
) {
    let op = opacity.clamp(0.0, 1.0);
    if op <= 0.002 {
        return;
    }
    for y in 0..h as i32 {
        let sy = y - offset_y;
        if sy < 0 || sy >= h as i32 {
            continue;
        }
        for x in 0..w as i32 {
            let sx = x - offset_x;
            if sx < 0 || sx >= w as i32 {
                continue;
            }
            let ma = mask[sy as usize * w + sx as usize];
            if ma == 0 {
                continue;
            }
            let a = (ma as f32 / 255.0) * op;
            let inv = 1.0 - a;
            let idx = (y as usize * w + x as usize) * 4;
            dst[idx] = (rgb[0] as f32 * a + dst[idx] as f32 * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            dst[idx + 1] = (rgb[1] as f32 * a + dst[idx + 1] as f32 * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            dst[idx + 2] = (rgb[2] as f32 * a + dst[idx + 2] as f32 * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            dst[idx + 3] = (255.0 * a + dst[idx + 3] as f32 * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
}

pub(crate) fn box_blur_3pass(src: &[u8], w: usize, h: usize, radius: usize) -> Vec<u8> {
    if radius == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let mut a = src.to_vec();
    let mut b = vec![0u8; w * h];
    let r = (radius / 2).max(1);
    for _ in 0..3 {
        let win = (r * 2 + 1) as u32;
        for y in 0..h {
            let row = y * w;
            let mut sum = a[row] as u32 * (r as u32 + 1);
            for x in 1..=r {
                sum += a[row + x.min(w - 1)] as u32;
            }
            for x in 0..w {
                b[row + x] = (sum / win) as u8;
                sum += a[row + (x + r + 1).min(w - 1)] as u32;
                sum -= a[row + x.saturating_sub(r)] as u32;
            }
        }
        for x in 0..w {
            let mut sum = b[x] as u32 * (r as u32 + 1);
            for y in 1..=r {
                sum += b[y.min(h - 1) * w + x] as u32;
            }
            for y in 0..h {
                a[y * w + x] = (sum / win) as u8;
                sum += b[(y + r + 1).min(h - 1) * w + x] as u32;
                sum -= b[y.saturating_sub(r) * w + x] as u32;
            }
        }
    }
    a
}

pub(crate) fn dilate_mask(src: &[u8], w: usize, h: usize, radius: i32) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    let r2 = radius * radius;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut m = 0u8;
            for dy in -radius..=radius {
                let sy = y + dy;
                if sy < 0 || sy >= h as i32 {
                    continue;
                }
                for dx in -radius..=radius {
                    if dx * dx + dy * dy > r2 {
                        continue;
                    }
                    let sx = x + dx;
                    if sx < 0 || sx >= w as i32 {
                        continue;
                    }
                    let v = src[sy as usize * w + sx as usize];
                    if v > m {
                        m = v;
                    }
                }
            }
            out[y as usize * w + x as usize] = m;
        }
    }
    out
}
