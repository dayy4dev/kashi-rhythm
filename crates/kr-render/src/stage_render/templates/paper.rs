use std::sync::Arc;

use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::clamp01;
use kr_core::config::{ColorMode, Config};
use kr_core::stage::SimpleRng;
use kr_core::stage::edit_template::{TemplatePlan, WordPiece, settle_camera};
use tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};

use super::super::helpers::{box_blur_3pass, rgb_arr_u32};
use super::{PAPER_CACHE_CAP, PaperKey, PaperSprite, TemplateRenderer, rasterize_text_mask};
use crate::colors::mix_rgb;
use crate::fonts::pick_installed_family;

const PAPER_DETAIL: f32 = 44.0;
const HAND_STRETCH: f32 = 0.90;

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    renderer: &mut TemplateRenderer,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    pixmap: &mut Pixmap,
    origin: (f32, f32),
    center: (f32, f32),
    plan: &TemplatePlan,
    pos_secs: f64,
    gone: f64,
    eff_alpha: f32,
    beat: f32,
    cfg: &Config,
    album_palette: [[u8; 3]; 3],
) -> (f32, f32) {
    if plan.pieces.is_empty() {
        return (0.0, 0.0);
    }
    let starts: Vec<f64> = plan.pieces.iter().map(|p| p.word.start).collect();
    let (cx, cy, _) = settle_camera(&plan.views, &starts, pos_secs, 0.05, 0.60);
    let count = plan.pieces.len().max(1);
    let stagger = (0.45 / count as f32).min(0.055);
    let beat_sc = 1.0 + 0.04 * beat;
    let unit = plan.unit;

    let cam = Transform::identity()
        .pre_translate(center.0 - origin.0, center.1 - origin.1)
        .pre_scale(unit * beat_sc, unit * beat_sc)
        .pre_translate(-cx, -cy);

    let hand_fam = pick_installed_family(
        font_system,
        &["Ink Free", "Segoe Print", "Comic Sans MS"],
        "Segoe UI Variable Display",
    );
    let washi_rgb = if cfg.color == ColorMode::Custom {
        [cfg.text_color.r, cfg.text_color.g, cfg.text_color.b]
    } else {
        album_palette[0]
    };

    for (i, piece) in plan.pieces.iter().enumerate() {
        let t = (pos_secs - piece.word.start) as f32;
        if t < 0.0 {
            continue;
        }
        let out = if gone > 0.0 {
            clamp01((gone as f32 - i as f32 * stagger) / 0.32)
        } else {
            0.0
        };
        if out >= 1.0 {
            continue;
        }
        let sprite = get_or_build_paper(
            renderer,
            font_system,
            swash_cache,
            piece,
            hand_fam,
            unit,
            cfg.paper_dark,
            cfg.paper_washi && piece.washi,
            washi_rgb,
        );
        draw_scrap(pixmap, &sprite, cam, piece, t, out, eff_alpha);
    }

    (
        plan.bounds.w * unit * beat_sc * 0.5,
        plan.bounds.h * unit * beat_sc * 0.5,
    )
}

fn draw_scrap(
    pixmap: &mut Pixmap,
    sprite: &PaperSprite,
    cam: Transform,
    piece: &WordPiece,
    t: f32,
    out: f32,
    base_alpha: f32,
) {
    let turn = if piece.seed & 1 == 0 { -1.0 } else { 1.0 };
    let k = clamp01(t / 0.42);
    let e = 1.0 - (1.0 - k).powi(3);
    let rest = 1.0 - e;
    let slow = (1.0 - clamp01(t / 0.75)).powi(2);
    let fall = out * out;
    let angle = piece.angle_deg
        + turn * 34.0 * rest
        + 1.3 * (t * 1.1 + (piece.seed % 7) as f32).sin()
        + turn * 48.0 * fall;
    let scale_mul = 1.0 + 0.26 * slow + 0.08 * fall;
    let alpha = (base_alpha * clamp01(0.35 + t / 0.12) * (1.0 - out).powf(0.8)).clamp(0.0, 1.0);
    if alpha <= 0.004 {
        return;
    }

    let c = (piece.rect.center_x(), piece.rect.center_y());
    let draw_scale = piece.size / sprite.em_px.max(1.0);
    let tr = cam
        .pre_translate(c.0 + 0.12 * turn * rest, c.1 + 0.4 * rest + 0.9 * fall)
        .pre_rotate(angle)
        .pre_scale(scale_mul * draw_scale, scale_mul * draw_scale);
    let hw = sprite.pixmap.width() as f32 * 0.5;
    let hh = sprite.pixmap.height() as f32 * 0.5;
    let shown = clamp01(t / 0.13);
    let paint = PixmapPaint {
        opacity: alpha,
        quality: FilterQuality::Bilinear,
        ..Default::default()
    };

    if shown < 0.99 {
        let mut wiped = (*sprite.pixmap).clone();
        let w = wiped.width() as usize;
        let h = wiped.height() as usize;
        let edge = w as f32 * shown;
        let lean = h as f32 * 0.35;
        let data = wiped.data_mut();
        for y in 0..h {
            let y_norm = y as f32 / h.max(1) as f32;
            let cut = edge + (0.5 - y_norm) * lean;
            let start_x = (cut.floor() as isize).max(0) as usize;
            if start_x >= w {
                continue;
            }
            for x in start_x..w {
                let idx = (y * w + x) * 4;
                data[idx] = 0;
                data[idx + 1] = 0;
                data[idx + 2] = 0;
                data[idx + 3] = 0;
            }
        }
        pixmap.draw_pixmap(
            0,
            0,
            wiped.as_ref(),
            &paint,
            tr.pre_translate(-hw, -hh),
            None,
        );
    } else {
        pixmap.draw_pixmap(
            0,
            0,
            (*sprite.pixmap).as_ref(),
            &paint,
            tr.pre_translate(-hw, -hh),
            None,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn get_or_build_paper(
    renderer: &mut TemplateRenderer,
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    piece: &WordPiece,
    family: &'static str,
    unit: f32,
    dark: bool,
    washi: bool,
    washi_rgb: [u8; 3],
) -> PaperSprite {
    renderer.lru_clock = renderer.lru_clock.wrapping_add(1);
    let px = ((piece.size * unit * 1.15).round() as u32).clamp(12, 128);
    let px_q = (px / 2).max(6) * 2;
    let key = PaperKey {
        text: piece.word.text.clone(),
        family,
        px_q,
        seed: piece.seed,
        dark,
        washi,
        washi_rgb: rgb_arr_u32(washi_rgb),
        is_adlib: piece.word.is_adlib,
    };
    if let Some(hit) = renderer.papers.get_mut(&key) {
        hit.last_used = renderer.lru_clock;
        return hit.clone();
    }

    let fpx = px_q as f32;
    let small = fpx.min(PAPER_DETAIL);
    let pad_full = (fpx * 0.56).ceil();
    let pad_small = (small * 0.56).ceil();
    let (ink_mask, bw, bh, _, _) = rasterize_text_mask(
        font_system,
        swash_cache,
        &piece.word.text,
        family,
        fpx,
        Weight::NORMAL,
        false,
        1.0,
        HAND_STRETCH,
        pad_full,
    );
    let sw = ((bw as f32 * small / fpx).ceil() as usize).max(16);
    let sh = ((bh as f32 * small / fpx).ceil() as usize).max(12);

    // Build low-resolution jittered torn-paper shape mask to keep CPU cost tiny.
    let mut small_mask = vec![0u8; sw * sh];
    let mut rng = SimpleRng::new(piece.seed);
    let p_x0 = ((pad_small * 0.42).round() as usize).min(sw / 3);
    let p_x1 = sw.saturating_sub(p_x0);
    let p_y0 = ((pad_small * 0.46).round() as usize).min(sh / 3);
    let p_y1 = sh.saturating_sub(p_y0);
    let segments = piece.word.text.chars().count().clamp(1, 14);
    let seg_w = (p_x1.saturating_sub(p_x0) as f32 / segments as f32).max(2.0);
    for s in 0..segments {
        let j_l = rng.range(-small * 0.13, small * 0.08);
        let j_r = rng.range(-small * 0.08, small * 0.13);
        let j_t = rng.range(-small * 0.14, small * 0.12);
        let j_b = rng.range(-small * 0.12, small * 0.14);
        let x0 =
            ((p_x0 as f32 + s as f32 * seg_w + j_l).round() as isize).clamp(1, sw as isize - 2);
        let x1 = ((p_x0 as f32 + (s + 1) as f32 * seg_w + j_r).round() as isize)
            .clamp(x0 + 1, sw as isize - 1);
        let y0 = ((p_y0 as f32 + j_t).round() as isize).clamp(1, sh as isize - 2);
        let y1 = ((p_y1 as f32 + j_b).round() as isize).clamp(y0 + 1, sh as isize - 1);
        for y in y0..y1 {
            let row = y as usize * sw;
            for x in x0..x1 {
                small_mask[row + x as usize] = 255;
            }
        }
    }

    let mut noise = vec![0u8; sw * sh];
    for v in &mut noise {
        *v = (rng.next_u64() & 0xFF) as u8;
    }
    let rough_r = ((small * 0.045).round() as usize).max(1);
    let soft_r = ((small * 0.075).round() as usize).max(1);
    let rough = box_blur_3pass(&noise, sw, sh, rough_r);
    let soft = box_blur_3pass(&small_mask, sw, sh, soft_r);

    let mut paper_a = vec![0u8; sw * sh];
    let mut inner = vec![0.0_f32; sw * sh];
    for i in 0..sw * sh {
        let sf = soft[i] as f32 / 255.0;
        let rf = (rough[i] as f32 / 255.0 - 0.5) * 2.4;
        let p = ((sf + rf * 0.12 - 0.45) * 8.5 + 0.5).clamp(0.0, 1.0);
        paper_a[i] = (p * 255.0).round() as u8;
        inner[i] = ((sf - 0.62) * 5.0).clamp(0.0, 1.0);
    }

    let drop_blur = box_blur_3pass(&paper_a, sw, sh, ((small * 0.09).round() as usize).max(1));
    let dx = ((small * 0.04).round() as isize).max(1);
    let dy = ((small * 0.09).round() as isize).max(1);

    let base_tint = if dark {
        [34.0_f32, 33.0, 40.0]
    } else {
        // Warm off-white cream paper (#F5F1E9).
        [245.0_f32, 241.0, 233.0]
    };
    let mut small_rgba = vec![0u8; sw * sh * 4];
    for y in 0..sh {
        for x in 0..sw {
            let i = y * sw + x;
            let p = paper_a[i] as f32 / 255.0;
            let rf = (rough[i] as f32 / 255.0 - 0.5) * 2.0;
            let edge_rim = 1.0 - inner[i];
            let tone = if dark {
                (0.96 + 0.03 * rf + 0.30 * edge_rim).clamp(0.80, 1.38)
            } else {
                (0.985 + 0.025 * rf - 0.08 * edge_rim).clamp(0.75, 1.12)
            };
            let sy = y as isize - dy;
            let sx = x as isize - dx;
            let drop = if sy >= 0 && sx >= 0 && (sy as usize) < sh && (sx as usize) < sw {
                drop_blur[sy as usize * sw + sx as usize] as f32 / 255.0
            } else {
                0.0
            };
            let a = (p + (1.0 - p) * drop * 0.50).clamp(0.0, 1.0);
            let idx = i * 4;
            small_rgba[idx] = (p * tone * base_tint[0]).round().clamp(0.0, 255.0) as u8;
            small_rgba[idx + 1] = (p * tone * base_tint[1]).round().clamp(0.0, 255.0) as u8;
            small_rgba[idx + 2] = (p * tone * base_tint[2]).round().clamp(0.0, 255.0) as u8;
            small_rgba[idx + 3] = (a * 255.0).round() as u8;
        }
    }

    let small_pm = Pixmap::from_vec(
        small_rgba,
        IntSize::from_wh(sw as u32, sh as u32).expect("valid paper small"),
    )
    .expect("valid paper pixmap");
    let mut out_pm = Pixmap::new(bw as u32, bh as u32).expect("valid full paper");
    let up_sx = bw as f32 / sw as f32;
    let up_sy = bh as f32 / sh as f32;
    out_pm.draw_pixmap(
        0,
        0,
        small_pm.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..Default::default()
        },
        Transform::from_scale(up_sx, up_sy),
        None,
    );

    if washi {
        paint_washi_tape(&mut out_pm, fpx, piece.seed, washi_rgb, dark);
    }

    // Thickened felt-tip ink directly over crisp upscaled paper scrap.
    let dilated = super::super::helpers::dilate_mask(
        &ink_mask,
        bw,
        bh,
        ((fpx * 0.025).round() as i32).max(1),
    );
    let ink_rgb = if dark { [244, 241, 234] } else { [22, 21, 24] };
    let data = out_pm.data_mut();
    for (i, &ma) in dilated.iter().enumerate().take(bw * bh) {
        if ma == 0 {
            continue;
        }
        let a = ma as f32 / 255.0;
        let inv = 1.0 - a;
        let idx = i * 4;
        data[idx] = (ink_rgb[0] as f32 * a + data[idx] as f32 * inv).round() as u8;
        data[idx + 1] = (ink_rgb[1] as f32 * a + data[idx + 1] as f32 * inv).round() as u8;
        data[idx + 2] = (ink_rgb[2] as f32 * a + data[idx + 2] as f32 * inv).round() as u8;
        data[idx + 3] = (255.0 * a + data[idx + 3] as f32 * inv).round() as u8;
    }

    let sp = PaperSprite {
        pixmap: Arc::new(out_pm),
        em_px: fpx,
        last_used: renderer.lru_clock,
    };
    if renderer.papers.len() >= PAPER_CACHE_CAP
        && let Some(oldest) = renderer
            .papers
            .iter()
            .min_by_key(|(_, v)| v.last_used)
            .map(|(k, _)| k.clone())
    {
        renderer.papers.remove(&oldest);
    }
    renderer.papers.insert(key, sp.clone());
    sp
}

// Kashi Rhythm signature: subtle translucent album-tinted washi tape tab.
fn paint_washi_tape(pixmap: &mut Pixmap, fpx: f32, seed: u64, accent: [u8; 3], dark: bool) {
    let w = pixmap.width() as f32;
    let h = pixmap.height() as f32;
    let tape_w = (fpx * 1.18).min(w * 0.62).max(20.0);
    let tape_h = (fpx * 0.30).clamp(7.5, 24.0);
    let side = if seed & 2 == 0 { -1.0 } else { 1.0 };
    let cx = if side < 0.0 { w * 0.28 } else { w * 0.72 };
    let cy = (h * 0.19).max(tape_h * 0.60);
    let angle = side * 12.0_f32;
    let col = if dark {
        mix_rgb(accent, [255, 255, 255], 0.18)
    } else {
        mix_rgb(accent, [248, 244, 236], 0.20)
    };
    let hw = tape_w * 0.5;
    let hh = tape_h * 0.5;
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(-hw + 2.0, -hh);
    pb.line_to(hw - 1.5, -hh + 0.5);
    pb.line_to(hw, -hh * 0.25);
    pb.line_to(hw - 2.2, hh * 0.3);
    pb.line_to(hw - 0.5, hh);
    pb.line_to(-hw + 1.0, hh - 0.6);
    pb.line_to(-hw, hh * 0.2);
    pb.line_to(-hw + 2.4, -hh * 0.3);
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = tiny_skia::Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(col[0], col[1], col[2], 196);
        let tr = Transform::identity()
            .pre_translate(cx, cy)
            .pre_rotate(angle);
        pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tr, None);
    }
}
