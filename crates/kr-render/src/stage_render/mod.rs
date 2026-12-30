mod draw;
mod helpers;

pub(crate) use helpers::{box_blur_3pass, dilate_mask, prefix_chars, round_rect_path};
pub(crate) mod interlude;
mod sprite;
mod templates;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight};
use kr_core::config::{ColorMode, Config, Position};
use kr_core::lyrics::model::Line;
use kr_core::stage::{EntryTransform, RectF, Stage, StageEntry};
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::Pixmap;

use crate::LayerFrame;
use crate::colors::WHITE_PALETTE;
use helpers::{
    MAX_LYRIC_ROWS, compute_toast_rect, draw_particles, draw_toast, place_ruby, row_has_romaji,
    wrap_translation, wrap_words_capped,
};

const SPRITE_CACHE_CAP: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SpriteKey {
    text: String,
    font: String,
    px_size: u32,
    weight: u16,
    italic: bool,
    shadow_on: bool,
    shadow_op_x100: u32,
    shadow_blur_x100: u32,
    shadow_dx: i32,
    shadow_dy: i32,
    shadow_col: u32,
    glow_on: bool,
    glow_int_x100: u32,
    outline_on: bool,
    outline_w_x10: u32,
    outline_col: u32,
    depth_on: bool,
    depth_layers: i32,
    depth_dx: i32,
    depth_dy: i32,
    depth_col: u32,
    fill_key: u32,
    glow_col: u32,
    grad_a: u32,
    grad_b: u32,
    grad_c: u32,
    grad_x0_x10: i32,
    grad_w_x10: i32,
    raster_scale_x100: u32,
    white_mode: bool,
    is_hero: bool,
    use_gradient: bool,
}

#[derive(Clone)]
pub(in crate::stage_render) struct CachedSprite {
    pixmap: Arc<Pixmap>,
    pad: f32,
    ascent: f32,
    text_w: f32,
    raster_scale: f32,
    inv_scale: f32,
    last_used: u64,
}

#[derive(Clone)]
struct LayoutWord {
    text: String,
    x: f32,
    w: f32,
    cstart: usize,
    word_index: usize,
}

#[derive(Clone)]
struct LayoutRow {
    words: Vec<LayoutWord>,
    row_w: f32,
}

pub struct StageRenderInput<'a> {
    pub screen_w: u32,
    pub screen_h: u32,
    pub scale_factor: f32,
    pub cfg: &'a Config,
    pub lines: &'a [Line],
    pub stage: &'a mut Stage,
    pub now_secs: f64,
    pub pos_secs: f64,
    pub overlay_alpha: f32,
    pub palette: [[u8; 3]; 3],
    pub card_rect: Option<RectF>,
}

/// Full-featured software stage renderer sharing `FontSystem` and `SwashCache`.
pub struct StageRenderer {
    sprites: HashMap<SpriteKey, CachedSprite>,
    template_renderer: templates::TemplateRenderer,
    lru_clock: u64,
    raster_scale: f32,
}

impl Default for StageRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl StageRenderer {
    pub fn new() -> Self {
        Self {
            sprites: HashMap::new(),
            template_renderer: templates::TemplateRenderer::new(),
            lru_clock: 0,
            raster_scale: 1.0,
        }
    }

    pub fn clear_cache(&mut self) {
        self.sprites.clear();
        self.template_renderer.clear_cache();
    }

    pub fn clear_inactive_template_caches(&mut self, active: kr_core::config::EditTemplate) {
        if active.is_templated() {
            self.sprites.clear();
        }
        self.template_renderer.clear_inactive(active);
    }

    pub fn measure_text_width(
        font_system: &mut FontSystem,
        text: &str,
        font_name: &str,
        px: f32,
        weight: Weight,
        italic: bool,
    ) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let family = if font_name.is_empty() {
            Family::SansSerif
        } else {
            Family::Name(font_name)
        };
        let mut buf = Buffer::new(font_system, Metrics::new(px.max(6.0), px.max(6.0) * 1.15));
        buf.set_size(None, None);
        let attrs = Attrs::new().family(family).weight(weight).style(if italic {
            Style::Italic
        } else {
            Style::Normal
        });
        buf.set_text(text, &attrs, Shaping::Advanced, None);
        buf.shape_until_scroll(font_system, false);
        buf.layout_runs().map(|r| r.line_w).fold(0.0_f32, f32::max)
    }

    pub fn measure_block(
        font_system: &mut FontSystem,
        cfg: &Config,
        scale: f32,
        line: &Line,
        maxw: f32,
    ) -> (f32, f32) {
        let base_main_px = (34.0 * scale).max(11.0);
        let main_w = if cfg.font_bold {
            Weight::BLACK
        } else {
            Weight::NORMAL
        };
        let tr_w = if cfg.translation.bold {
            Weight::SEMIBOLD
        } else {
            Weight::NORMAL
        };
        let (rows, main_px) = wrap_words_capped(
            font_system,
            &line.text,
            &cfg.font,
            base_main_px,
            main_w,
            maxw,
            MAX_LYRIC_ROWS,
        );
        let main_lh = main_px * 1.05;
        let mut w = rows.iter().map(|r| r.row_w).fold(0.0_f32, f32::max);
        let mut h = if !line.singer.is_empty() {
            (14.0 * scale).max(10.0) * 1.15
        } else {
            0.0
        };
        let ruby_px = (main_px * cfg.romaji.scale).max(9.0);
        let ruby_on = cfg.romaji.enabled && !line.romaji_spans.is_empty();
        let ruby_h = if ruby_on {
            ruby_px * 1.1 + (cfg.romaji.gap as f32 * scale).max(0.0)
        } else {
            0.0
        };
        for row in &rows {
            let has_ruby = ruby_on && row_has_romaji(row, &line.text, line);
            if has_ruby {
                let items = place_ruby(font_system, row, 0.0, main_px, ruby_px, cfg, scale, line);
                if !items.is_empty() {
                    let left = items.iter().map(|it| it.1).fold(f32::INFINITY, f32::min);
                    let right = items
                        .iter()
                        .map(|it| it.1 + it.2)
                        .fold(f32::NEG_INFINITY, f32::max);
                    w = w.max(right - left.min(0.0));
                }
            }
            h += main_lh + if has_ruby { ruby_h } else { 0.0 };
        }
        if cfg.translation.enabled && !line.translation.is_empty() {
            let tr_px = (main_px * cfg.translation.scale).max(8.0);
            let tr_rows = wrap_translation(
                font_system,
                &line.translation,
                &cfg.font,
                tr_px,
                tr_w,
                cfg.translation.italic,
                maxw,
            );
            for t in &tr_rows {
                w = w.max(Self::measure_text_width(
                    font_system,
                    t,
                    &cfg.font,
                    tr_px,
                    tr_w,
                    cfg.translation.italic,
                ));
            }
            h +=
                (cfg.translation.gap as f32 * scale).max(0.0) + tr_px * 1.15 * tr_rows.len() as f32;
        }
        if !line.adlib.is_empty() {
            let af_px = (main_px * 0.6).max(9.0);
            let aw = Self::measure_text_width(
                font_system,
                &format!("({})", line.adlib),
                &cfg.font,
                af_px,
                Weight::SEMIBOLD,
                true,
            );
            w += aw + 12.0 * scale;
        }
        (w.max(20.0), h.max(20.0))
    }

    pub fn render(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        input: &mut StageRenderInput<'_>,
    ) -> Option<LayerFrame> {
        if Stage::template_mode(input.cfg) {
            return templates::TemplateRenderer::render(self, font_system, swash_cache, input);
        }
        let cfg = input.cfg;
        let s = (cfg.scale * input.scale_factor).max(0.35);
        let sw = input.screen_w.max(1) as f32;
        let sh = input.screen_h.max(1) as f32;
        let main_px = (34.0 * s).max(11.0);
        let main_lh = main_px * 1.05;
        let cols = match cfg.color {
            ColorMode::White => WHITE_PALETTE,
            ColorMode::Custom => {
                let c = [cfg.text_color.r, cfg.text_color.g, cfg.text_color.b];
                [c, c, c]
            }
            ColorMode::Album => input.palette,
        };
        let toast_on = input.stage.toast_active(input.now_secs);
        let show_lyrics = input.overlay_alpha > 0.003 && !input.lines.is_empty();
        let has_anything = show_lyrics
            && (input.stage.cur.is_some()
                || input.stage.prev.is_some()
                || !input.stage.exiting.is_empty()
                || input.stage.flash.is_some()
                || !input.stage.particles.is_empty())
            || toast_on;
        if !has_anything {
            return None;
        }

        let band =
            Stage::column_mode(cfg).then(|| input.stage.column_band(sw, sh, cfg, s, main_lh));
        let cur_height = input.stage.cur.as_ref().map_or(0.0, |e| {
            input.lines.get(e.idx).map_or(0.0, |l| {
                if l.text.is_empty() {
                    30.0 * s
                } else {
                    Self::measure_block(font_system, cfg, s, l, e.place.maxw).1 * e.place.mul
                }
            })
        });
        let prev_height = input.stage.prev.as_ref().map_or(0.0, |e| {
            input.lines.get(e.idx).map_or(0.0, |l| {
                if l.text.is_empty() {
                    30.0 * s
                } else {
                    Self::measure_block(font_system, cfg, s, l, e.place.maxw).1 * e.place.mul
                }
            })
        });

        // Compute tight dirty union rect covering only active elements.
        let mut union: Option<RectF> = None;
        let mut expand = |r: RectF| {
            union = Some(match union {
                Some(u) => u.union(r),
                None => r,
            });
        };
        let pad = 95.0 * s;

        if show_lyrics {
            let mut active_entries: Vec<(StageEntry, EntryTransform, bool)> = Vec::new();
            for (e, t_exit) in &input.stage.exiting {
                let tr = input.stage.exit_transform(
                    e,
                    *t_exit,
                    input.lines,
                    input.now_secs,
                    input.pos_secs,
                    s,
                    cfg,
                    band,
                );
                if tr.alpha > 0.005 {
                    active_entries.push((e.clone(), tr, false));
                }
            }
            if let Some(ref p) = input.stage.prev {
                let tr = input.stage.prev_transform(
                    p,
                    input.lines,
                    input.now_secs,
                    input.pos_secs,
                    s,
                    cfg,
                    band,
                    cur_height,
                    prev_height,
                );
                if tr.alpha > 0.005 {
                    active_entries.push((p.clone(), tr, false));
                }
            }
            if let Some(ref c) = input.stage.cur {
                let tr = input.stage.current_transform(
                    c,
                    input.lines,
                    input.now_secs,
                    input.pos_secs,
                    s,
                    cfg,
                    band,
                    cur_height,
                );
                if tr.alpha > 0.005 {
                    active_entries.push((c.clone(), tr, true));
                }
            }

            for (e, tr, _) in &active_entries {
                let (bw, bh) = input.lines.get(e.idx).map_or((80.0 * s, 40.0 * s), |l| {
                    if l.text.is_empty() {
                        (90.0 * s, 34.0 * s)
                    } else {
                        Self::measure_block(font_system, cfg, s, l, e.place.maxw)
                    }
                });
                let eff_w = bw * tr.mul * tr.scale_k * 1.15;
                let eff_h = bh * tr.mul * tr.scale_k * 1.15;
                let rx = match e.place.align {
                    Position::Left => tr.x - pad,
                    Position::Right => tr.x - eff_w - pad,
                    Position::Center => tr.x - eff_w * 0.5 - pad,
                };
                expand(RectF::new(
                    rx,
                    tr.y - eff_h * 0.5 - pad,
                    eff_w + pad * 2.0,
                    eff_h + pad * 2.0,
                ));
            }
            if let Some(ref f) = input.stage.flash {
                let g = f.font_px * 0.8 + 36.0 * s;
                expand(f.rect.adjusted(-g, -g, g, g));
            }
            for pt in &input.stage.particles {
                expand(RectF::new(
                    pt.x - pt.size - 2.0,
                    pt.y - pt.size - 2.0,
                    pt.size * 2.0 + 4.0,
                    pt.size * 2.0 + 4.0,
                ));
            }

            let toast_rect = toast_on.then(|| {
                compute_toast_rect(
                    font_system,
                    &input.stage.toast_text,
                    cfg,
                    s,
                    sw,
                    input.card_rect,
                )
            });
            if let Some(tr) = toast_rect {
                expand(tr.adjusted(-6.0, -6.0, 6.0, 6.0));
            }

            let raw_u = union?;
            let x0 = raw_u.x.floor().max(0.0) as i32;
            let y0 = raw_u.y.floor().max(0.0) as i32;
            let x1 = raw_u.right().ceil().min(sw) as i32;
            let y1 = raw_u.bottom().ceil().min(sh) as i32;
            if x1 <= x0 || y1 <= y0 {
                return None;
            }
            let buf_w = (x1 - x0) as u32;
            let buf_h = (y1 - y0) as u32;
            let mut pixmap = Pixmap::new(buf_w, buf_h)?;
            let origin = (x0 as f32, y0 as f32);

            for (e, tr, is_cur) in &active_entries {
                if let Some(line) = input.lines.get(e.idx) {
                    let eff_alpha = (input.overlay_alpha * tr.alpha).clamp(0.0, 1.0);
                    if eff_alpha <= 0.004 {
                        continue;
                    }
                    self.draw_entry(
                        font_system,
                        swash_cache,
                        &mut pixmap,
                        origin,
                        cfg,
                        input.lines,
                        e,
                        line,
                        *tr,
                        eff_alpha,
                        *is_cur,
                        s,
                        cols,
                        input.palette,
                        input.now_secs,
                        input.pos_secs,
                        input.stage,
                    );
                }
            }

            if let Some(ref f) = input.stage.flash.clone() {
                let flash_beat = if cfg.beat && cfg.beat_text {
                    input.stage.beat_pulse(input.now_secs)
                } else {
                    0.0
                };
                self.draw_flash(
                    font_system,
                    swash_cache,
                    &mut pixmap,
                    origin,
                    cfg,
                    f,
                    input.pos_secs,
                    input.overlay_alpha,
                    flash_beat,
                    cols,
                    input.palette,
                );
            }

            draw_particles(
                &mut pixmap,
                origin,
                &input.stage.particles,
                cols,
                input.overlay_alpha,
            );

            if let Some(tr) = toast_rect {
                draw_toast(
                    font_system,
                    swash_cache,
                    &mut pixmap,
                    origin,
                    &input.stage.toast_text,
                    tr,
                    cfg,
                    s,
                );
            }

            let mut bgra = pixmap.take();
            for px in bgra.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            return Some(LayerFrame {
                x: x0,
                y: y0,
                width: buf_w,
                height: buf_h,
                bgra_premul: bgra,
                global_alpha: 255,
            });
        }

        if toast_on {
            let tr = compute_toast_rect(
                font_system,
                &input.stage.toast_text,
                cfg,
                s,
                sw,
                input.card_rect,
            );
            let x0 = (tr.x - 4.0).floor().max(0.0) as i32;
            let y0 = (tr.y - 4.0).floor().max(0.0) as i32;
            let x1 = (tr.right() + 4.0).ceil().min(sw) as i32;
            let y1 = (tr.bottom() + 4.0).ceil().min(sh) as i32;
            if x1 > x0 && y1 > y0 {
                let mut pixmap = Pixmap::new((x1 - x0) as u32, (y1 - y0) as u32)?;
                draw_toast(
                    font_system,
                    swash_cache,
                    &mut pixmap,
                    (x0 as f32, y0 as f32),
                    &input.stage.toast_text,
                    tr,
                    cfg,
                    s,
                );
                let mut bgra = pixmap.take();
                for px in bgra.chunks_exact_mut(4) {
                    px.swap(0, 2);
                }
                return Some(LayerFrame {
                    x: x0,
                    y: y0,
                    width: (x1 - x0) as u32,
                    height: (y1 - y0) as u32,
                    bgra_premul: bgra,
                    global_alpha: 255,
                });
            }
        }
        None
    }
}
