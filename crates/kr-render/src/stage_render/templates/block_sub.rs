use std::sync::Arc;

use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::{clamp01, ease_out_cubic};
use kr_core::config::{BlockColorMode, ColorMode, Config, RgbColor};
use kr_core::lyrics::model::Line;
use kr_core::stage::edit_template::TemplatePlan;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

use super::super::helpers::{box_blur_3pass, dilate_mask, rgb_arr_u32};
use super::bounds::SAFE_PAD;
use super::paper::mask_ink_bbox;
use super::paper_strip::{paint_mask_into, wrap_strip_lines};
use super::raster::rasterize_text_mask;
use super::{BLOCK_SUB_CACHE_CAP, BlockSubKey, BlockSubSprite, TemplateRenderer};
use crate::colors::mix_rgb;

const SSAA: f32 = 2.0;
pub(super) const SHADOW_PAD: f32 = 6.0;

pub(super) fn sub_edge_pad(outline_w: f32, ssaa: u8) -> f32 {
    let scale = ssaa.clamp(1, 2) as f32;
    let out_w = if outline_w >= 0.2 {
        outline_w.clamp(0.2, 4.0)
    } else {
        0.0
    };
    SHADOW_PAD * scale + (out_w * scale).ceil()
}

#[derive(Debug, Clone)]
pub(super) struct BlockSubSpec {
    pub(super) rows: Vec<String>,
    pub(super) font_px: f32,
    pub(super) line_h: f32,
    pub(super) width_px: f32,
    pub(super) height_px: f32,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) rgb: [u8; 3],
    pub(super) shadow_alpha: f32,
    pub(super) outline_w: f32,
    pub(super) outline_rgb: [u8; 3],
    pub(super) opacity: f32,
}

#[derive(Debug, Clone, Default)]
pub(super) struct BlockSubBundle {
    pub(super) romaji: Option<BlockSubSpec>,
    pub(super) translation: Option<BlockSubSpec>,
    pub(super) top_gap_px: f32,
    pub(super) bot_gap_px: f32,
}

impl BlockSubBundle {
    pub(super) fn is_empty(&self) -> bool {
        self.romaji.is_none() && self.translation.is_none()
    }
}

pub(super) fn active_vertical_local(plan: &TemplatePlan, pos_secs: f64) -> (f32, f32) {
    let Some(first) = plan.pieces.first() else {
        return (0.0, 0.0);
    };
    let mut active_top = first.rect.y;
    let mut active_bot = first.rect.bottom();
    for piece in &plan.pieces[1..] {
        let t = (pos_secs - piece.word.start) as f32;
        if t <= -0.18 {
            continue;
        }
        // Clear space ahead of entering rows so sublines glide smoothly without overlapping new words.
        let e = ease_out_cubic(clamp01((t + 0.18) / 0.18));
        if piece.rect.y < active_top {
            active_top += (piece.rect.y - active_top) * e;
        }
        let b = piece.rect.bottom();
        if b > active_bot {
            active_bot += (b - active_bot) * e;
        }
    }
    (active_top, active_bot)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_spec(
    renderer: &mut TemplateRenderer,
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    text: &str,
    font: &str,
    font_px: f32,
    bold: bool,
    italic: bool,
    max_w: f32,
    rgb: [u8; 3],
    shadow_alpha: f32,
    outline_w: f32,
    outline_rgb: [u8; 3],
    opacity: f32,
) -> Option<BlockSubSpec> {
    let weight = if bold {
        Weight::SEMIBOLD
    } else {
        Weight::NORMAL
    };
    let rows = wrap_strip_lines(fs, sw, renderer, text, font, font_px, weight, italic, max_w);
    if rows.is_empty() {
        return None;
    }
    let width_px = rows
        .iter()
        .map(|r| renderer.measure_px_dyn(fs, sw, r, font, weight, italic, font_px))
        .fold(0.0_f32, f32::max)
        .min(max_w)
        .max(16.0);
    let line_h = (font_px * 1.24).ceil();
    let height_px = rows.len() as f32 * line_h;
    Some(BlockSubSpec {
        rows,
        font_px,
        line_h,
        width_px,
        height_px,
        bold,
        italic,
        rgb,
        shadow_alpha,
        outline_w,
        outline_rgb,
        opacity,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn measure_block_subs(
    renderer: &mut TemplateRenderer,
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    plan: &TemplatePlan,
    line: Option<&Line>,
    cfg: &Config,
    s: f32,
    screen_w: f32,
    cols: [[u8; 3]; 3],
    album_palette: [[u8; 3]; 3],
) -> BlockSubBundle {
    let Some(line) = line else {
        return BlockSubBundle::default();
    };
    let screen_cap = (screen_w - SAFE_PAD * 2.0 - 44.0).max(200.0);
    let block_w = (plan.bounds.w * plan.unit).max(1.0);
    let max_w = block_w.max(330.0 * s.max(0.75)).min(screen_cap);
    let gap_px = (12.0 * s.max(0.75)).max(8.0);

    let romaji =
        if cfg.romaji.enabled && cfg.romaji.opacity > 0.01 && !line.romaji.trim().is_empty() {
            let rgb = if cfg.romaji.color == RgbColor::WHITE
                && cfg.block_color != BlockColorMode::White
                && cfg.color != ColorMode::White
            {
                let accent = if cfg.color == ColorMode::Custom {
                    cols[0]
                } else {
                    album_palette[0]
                };
                mix_rgb(accent, [255, 255, 255], 0.52)
            } else {
                [cfg.romaji.color.r, cfg.romaji.color.g, cfg.romaji.color.b]
            };
            let shadow_alpha = if cfg.romaji.shadow {
                cfg.block_shadow.max(0.55)
            } else {
                0.0
            };
            let outline_w = if cfg.romaji.outline {
                cfg.romaji.outline_width
            } else {
                0.0
            };
            let outline_rgb = [
                cfg.romaji.outline_color.r,
                cfg.romaji.outline_color.g,
                cfg.romaji.outline_color.b,
            ];
            let opacity = (0.64 + 0.36 * cfg.romaji.opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let r_px = (13.0 * s.max(0.75)).clamp(11.0, 22.0);
            build_spec(
                renderer,
                fs,
                sw,
                line.romaji.trim(),
                &cfg.font,
                r_px,
                cfg.romaji.bold,
                cfg.romaji.italic,
                max_w,
                rgb,
                shadow_alpha,
                outline_w,
                outline_rgb,
                opacity,
            )
        } else {
            None
        };

    let translation = if cfg.translation.enabled
        && cfg.translation.opacity > 0.01
        && !line.translation.trim().is_empty()
    {
        let rgb = if cfg.translation.color == RgbColor::WHITE {
            [242, 244, 248]
        } else {
            [
                cfg.translation.color.r,
                cfg.translation.color.g,
                cfg.translation.color.b,
            ]
        };
        let shadow_alpha = if cfg.translation.shadow {
            cfg.block_shadow.max(0.58)
        } else {
            0.0
        };
        let outline_w = if cfg.translation.outline {
            cfg.translation.outline_width
        } else {
            0.0
        };
        let outline_rgb = [
            cfg.translation.outline_color.r,
            cfg.translation.outline_color.g,
            cfg.translation.outline_color.b,
        ];
        let opacity = (0.62 + 0.38 * cfg.translation.opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let tr_px = (15.0 * s.max(0.75)).clamp(12.5, 26.0);
        build_spec(
            renderer,
            fs,
            sw,
            line.translation.trim(),
            &cfg.font,
            tr_px,
            cfg.translation.bold,
            cfg.translation.italic,
            max_w,
            rgb,
            shadow_alpha,
            outline_w,
            outline_rgb,
            opacity,
        )
    } else {
        None
    };

    BlockSubBundle {
        romaji,
        translation,
        top_gap_px: gap_px,
        bot_gap_px: gap_px,
    }
}

fn expand_box_extents(
    acc: &mut (f32, f32, f32, f32),
    lin_main: Transform,
    lin_unit: Transform,
    anchor_local: (f32, f32),
    cam: (f32, f32),
    u_range: (f32, f32),
    v_range: (f32, f32),
) {
    let lx = anchor_local.0 - cam.0;
    let ly = anchor_local.1 - cam.1;
    let ax = lin_main.sx * lx + lin_main.kx * ly;
    let ay = lin_main.ky * lx + lin_main.sy * ly;
    for u in [u_range.0, u_range.1] {
        for v in [v_range.0, v_range.1] {
            let px = ax + lin_unit.sx * u + lin_unit.kx * v;
            let py = ay + lin_unit.ky * u + lin_unit.sy * v;
            acc.0 = acc.0.max(-px);
            acc.1 = acc.1.max(-py);
            acc.2 = acc.2.max(px);
            acc.3 = acc.3.max(py);
        }
    }
}

/// Projects the full bounding extents of the tilted Block sublines relative to the camera anchor.
#[allow(clippy::too_many_arguments)]
pub(super) fn project_sub_extents(
    base_ext: (f32, f32, f32, f32),
    bundle: &BlockSubBundle,
    plan: &TemplatePlan,
    lin_main: Transform,
    lin_unit: Transform,
    cam_x: f32,
    cam_y: f32,
    active_top_local: f32,
    active_bot_local: f32,
) -> (f32, f32, f32, f32) {
    let mut ext = base_ext;
    if let Some(ref r) = bundle.romaji {
        let pad = 10.0 + r.outline_w.ceil();
        expand_box_extents(
            &mut ext,
            lin_main,
            lin_unit,
            (plan.bounds.x, active_top_local),
            (cam_x, cam_y),
            (-pad, r.width_px + pad),
            (
                -(bundle.top_gap_px + r.height_px + pad),
                -bundle.top_gap_px + pad,
            ),
        );
    }
    if let Some(ref tr) = bundle.translation {
        let pad = 10.0 + tr.outline_w.ceil();
        expand_box_extents(
            &mut ext,
            lin_main,
            lin_unit,
            (plan.bounds.x, active_bot_local),
            (cam_x, cam_y),
            (-pad, tr.width_px + pad),
            (
                bundle.bot_gap_px - pad,
                bundle.bot_gap_px + tr.height_px + pad,
            ),
        );
    }
    ext
}

pub(super) fn get_or_build_sub(
    renderer: &mut TemplateRenderer,
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    spec: &BlockSubSpec,
    font: &str,
    ssaa: u8,
) -> BlockSubSprite {
    let ssaa = ssaa.clamp(1, 2);
    let scale = ssaa as f32;
    renderer.lru_clock = renderer.lru_clock.wrapping_add(1);
    let out_w = if spec.outline_w >= 0.2 {
        spec.outline_w.clamp(0.2, 4.0)
    } else {
        0.0
    };
    let key = BlockSubKey {
        text: spec.rows.join("\n"),
        font: font.to_owned(),
        px_q: (spec.font_px * 2.0).round() as u32,
        w_q: spec.width_px.round() as u32,
        h_q: spec.height_px.round() as u32,
        bold: spec.bold,
        italic: spec.italic,
        fill_u32: rgb_arr_u32(spec.rgb),
        shadow_x100: (spec.shadow_alpha.clamp(0.0, 1.0) * 100.0).round() as u8,
        outline_w_x10: (out_w * 10.0).round() as u8,
        outline_u32: if out_w > 0.0 {
            rgb_arr_u32(spec.outline_rgb)
        } else {
            0
        },
        ssaa,
    };
    if let Some(hit) = renderer.block_subs.get_mut(&key) {
        hit.last_used = renderer.lru_clock;
        return hit.clone();
    }

    let edge_pad = SHADOW_PAD * scale + (out_w * scale).ceil();
    let fpx = spec.font_px * scale;
    let line_h = spec.line_h * scale;
    let content_w = spec.width_px * scale;
    let content_h = spec.height_px * scale;
    const MAX_SPRITE_DIM: usize = 4096;
    const MAX_SPRITE_PIXELS: usize = 4 * 1024 * 1024;
    let bh = (content_h.ceil() + edge_pad * 2.0 + 4.0).clamp(16.0, MAX_SPRITE_DIM as f32) as usize;
    let max_bw = (MAX_SPRITE_PIXELS / bh).clamp(16, MAX_SPRITE_DIM);
    let bw = (content_w.ceil() + edge_pad * 2.0 + 4.0).clamp(16.0, max_bw as f32) as usize;
    let glyph_pad = (fpx * 0.25).ceil().max(4.0);

    let mut mask_canvas = vec![0u8; bw * bh];
    for (ri, line) in spec.rows.iter().enumerate() {
        let (mask, mw, mh, _, _) = rasterize_text_mask(
            fs,
            sw,
            line,
            font,
            fpx,
            if spec.bold {
                Weight::SEMIBOLD
            } else {
                Weight::NORMAL
            },
            spec.italic,
            1.0,
            1.0,
            glyph_pad,
        );
        let Some(bb) = mask_ink_bbox(&mask, mw, mh) else {
            continue;
        };
        let ih = bb.3 - bb.1;
        let dx0 = edge_pad.round() as isize;
        let row_cy = edge_pad + (ri as f32 + 0.5) * line_h;
        let dy0 = (row_cy - ih as f32 * 0.5).round() as isize;
        for sy in bb.1..bb.3 {
            let dy = dy0 + (sy - bb.1) as isize;
            if dy < 0 || dy >= bh as isize {
                continue;
            }
            let s_row = sy * mw;
            let d_row = dy as usize * bw;
            for sx in bb.0..bb.2 {
                let dx = dx0 + (sx - bb.0) as isize;
                if dx < 0 || dx >= bw as isize {
                    continue;
                }
                let v = mask[s_row + sx];
                let di = d_row + dx as usize;
                if v > mask_canvas[di] {
                    mask_canvas[di] = v;
                }
            }
        }
    }

    let mut pm = Pixmap::new(bw as u32, bh as u32).expect("valid sub pixmap");
    let data = pm.data_mut();
    let full_bb = (0, 0, bw, bh);
    if spec.shadow_alpha > 0.01 {
        let blur_r = if ssaa >= 2 { 3 } else { 2 };
        let (sx, sy) = if ssaa >= 2 { (2, 3) } else { (1, 2) };
        let sh = box_blur_3pass(&mask_canvas, bw, bh, blur_r);
        paint_mask_into(
            data,
            bw,
            bh,
            &sh,
            bw,
            full_bb,
            sx,
            sy,
            [0, 0, 0],
            spec.shadow_alpha,
            1.0,
        );
    }
    if out_w > 0.0 {
        let rad = (out_w * scale).round().clamp(1.0, 8.0) as i32;
        let ring = dilate_mask(&mask_canvas, bw, bh, rad);
        paint_mask_into(
            data,
            bw,
            bh,
            &ring,
            bw,
            full_bb,
            0,
            0,
            spec.outline_rgb,
            1.0,
            1.0,
        );
    }
    let gamma = if ssaa >= 2 { 0.82 } else { 1.0 };
    paint_mask_into(
        data,
        bw,
        bh,
        &mask_canvas,
        bw,
        full_bb,
        0,
        0,
        spec.rgb,
        1.0,
        gamma,
    );

    let sp = BlockSubSprite {
        pixmap: Arc::new(pm),
        last_used: renderer.lru_clock,
    };
    if renderer.block_subs.len() >= BLOCK_SUB_CACHE_CAP
        && let Some(oldest) = renderer
            .block_subs
            .iter()
            .min_by_key(|(_, v)| v.last_used)
            .map(|(k, _)| k.clone())
    {
        renderer.block_subs.remove(&oldest);
    }
    renderer.block_subs.insert(key, sp.clone());
    sp
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_block_subs(
    renderer: &mut TemplateRenderer,
    fs: &mut FontSystem,
    sw: &mut SwashCache,
    pixmap: &mut Pixmap,
    bundle: &BlockSubBundle,
    plan: &TemplatePlan,
    cam_main: Transform,
    lin_unit: Transform,
    pos_secs: f64,
    out: f32,
    eff_alpha: f32,
    font: &str,
) {
    if bundle.is_empty() || out >= 1.0 {
        return;
    }
    let first_start = plan.pieces.first().map_or(pos_secs, |p| p.word.start);
    let age = (pos_secs - first_start).max(0.0) as f32;
    let in_k = ease_out_cubic(clamp01((age + 0.04) / 0.24));
    let out_k = (1.0 - out).powf(0.75);
    let (active_top, active_bot) = active_vertical_local(plan, pos_secs);

    let draw_one = |renderer: &mut TemplateRenderer,
                    fs: &mut FontSystem,
                    sw: &mut SwashCache,
                    pixmap: &mut Pixmap,
                    spec: &BlockSubSpec,
                    anchor_local: (f32, f32),
                    y_off_px: f32| {
        let op = (eff_alpha * in_k * out_k * spec.opacity).clamp(0.0, 1.0);
        if op <= 0.004 {
            return;
        }
        let sprite = get_or_build_sub(renderer, fs, sw, spec, font, 2);
        let mut anchor = tiny_skia::Point::from_xy(anchor_local.0, anchor_local.1);
        cam_main.map_point(&mut anchor);
        let pad_px = sub_edge_pad(spec.outline_w, 2) / SSAA;
        let tr = Transform::from_translate(anchor.x, anchor.y)
            .pre_concat(lin_unit)
            .pre_translate(-pad_px, y_off_px - pad_px)
            .pre_scale(1.0 / SSAA, 1.0 / SSAA);
        pixmap.draw_pixmap(
            0,
            0,
            (*sprite.pixmap).as_ref(),
            &PixmapPaint {
                opacity: op,
                quality: FilterQuality::Bilinear,
                ..Default::default()
            },
            tr,
            None,
        );
    };

    if let Some(ref r) = bundle.romaji {
        draw_one(
            renderer,
            fs,
            sw,
            pixmap,
            r,
            (plan.bounds.x, active_top),
            -(bundle.top_gap_px + r.height_px),
        );
    }
    if let Some(ref tr) = bundle.translation {
        draw_one(
            renderer,
            fs,
            sw,
            pixmap,
            tr,
            (plan.bounds.x, active_bot),
            bundle.bot_gap_px,
        );
    }
}
