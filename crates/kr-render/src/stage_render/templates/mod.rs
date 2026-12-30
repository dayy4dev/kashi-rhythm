mod block;
mod bounds;
mod editorial;
mod paper;
mod raster;

use raster::{
    draw_tpl_sprite, draw_tpl_sprite_q, get_or_build_tpl_sprite, rasterize_text_mask,
    render_interlude_only,
};

use std::collections::HashMap;
use std::sync::Arc;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight};
use kr_core::config::{ColorMode, Config, EditTemplate, Position};
use kr_core::lyrics::model::Line;
use kr_core::stage::edit_template::{TemplatePlan, plan_template};
use kr_core::stage::{RectF, StageEntry};
use tiny_skia::{Pixmap, Transform};

use super::StageRenderInput;
use super::helpers::{compute_toast_rect, draw_particles, draw_toast, wrap_translation};
use super::sprite::blit_sprite;
use crate::LayerFrame;
use crate::colors::WHITE_PALETTE;
use crate::fonts::{ensure_template_fonts, pick_installed_family};

const PLAN_CACHE_CAP: usize = 8;
const SPRITE_CACHE_CAP: usize = 40;
const PAPER_CACHE_CAP: usize = 40;
const EM_CACHE_CAP: usize = 192;
const PROBE_PX: f32 = 100.0;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PlanKey {
    line_bits: u64,
    end_bits: u64,
    chars_len: usize,
    text_hash: u64,
    adlib_hash: u64,
    idx: usize,
    template: u8,
    align: u8,
    screen_w: u32,
    screen_h: u32,
    size_x100: u32,
    block_pillars: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct EmKey {
    text: String,
    family: &'static str,
    weight: u16,
    italic: bool,
    tracking_x100: u16,
    stretch_x100: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct TplSpriteKey {
    text: String,
    family: &'static str,
    px_q: u32,
    weight: u16,
    italic: bool,
    tracking_x100: u16,
    stretch_x100: u16,
    fill_u32: u32,
    grad_a: u32,
    grad_b: u32,
    grad_c: u32,
    use_grad: bool,
    upright: bool,
    shadow_alpha_x100: u8,
    outline_w_x10: u8,
    outline_u32: u32,
}

#[derive(Clone)]
struct TplSprite {
    pixmap: Arc<Pixmap>,
    pad: f32,
    cap_h: f32,
    ascent: f32,
    text_w: f32,
    last_used: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PaperKey {
    text: String,
    family: &'static str,
    px_q: u32,
    seed: u64,
    dark: bool,
    washi: bool,
    washi_rgb: u32,
    is_adlib: bool,
}

#[derive(Clone)]
struct PaperSprite {
    pixmap: Arc<Pixmap>,
    em_px: f32,
    last_used: u64,
}

#[derive(Clone, Copy)]
pub(super) struct TemplateFonts {
    pub(super) block_light: &'static str,
    pub(super) block_heavy: &'static str,
    pub(super) hand_fam: &'static str,
    pub(super) ed_sans: &'static str,
    pub(super) ed_serif: &'static str,
}

impl Default for TemplateFonts {
    fn default() -> Self {
        Self {
            block_light: "Segoe UI Variable Display",
            block_heavy: "Segoe UI Variable Display",
            hand_fam: "Segoe UI Variable Display",
            ed_sans: "Segoe UI Variable Display",
            ed_serif: "Segoe UI Variable Display",
        }
    }
}

pub(crate) struct TemplateRenderer {
    loaded_font_bits: u8,
    fonts_bits: Option<u8>,
    fonts: TemplateFonts,
    plans: HashMap<PlanKey, TemplatePlan>,
    em_widths: HashMap<EmKey, f32>,
    cap_ratios: HashMap<(&'static str, u16, bool), f32>,
    sprites: HashMap<TplSpriteKey, TplSprite>,
    papers: HashMap<PaperKey, PaperSprite>,
    lru_clock: u64,
}

impl Default for TemplateRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl TemplateRenderer {
    pub(crate) fn new() -> Self {
        Self {
            loaded_font_bits: 0,
            fonts_bits: None,
            fonts: TemplateFonts::default(),
            plans: HashMap::new(),
            em_widths: HashMap::new(),
            cap_ratios: HashMap::new(),
            sprites: HashMap::new(),
            papers: HashMap::new(),
            lru_clock: 0,
        }
    }

    pub(super) fn resolved_fonts(&mut self, font_system: &mut FontSystem) -> TemplateFonts {
        if self.fonts_bits != Some(self.loaded_font_bits) {
            self.fonts = TemplateFonts {
                block_light: pick_installed_family(
                    font_system,
                    &["Bahnschrift", "DIN Alternate", "Barlow"],
                    "Segoe UI Variable Display",
                ),
                block_heavy: pick_installed_family(
                    font_system,
                    &["Impact", "Anton", "Oswald", "Arial Black"],
                    "Segoe UI Variable Display",
                ),
                hand_fam: pick_installed_family(
                    font_system,
                    &["Ink Free", "Segoe Print", "Comic Sans MS"],
                    "Segoe UI Variable Display",
                ),
                ed_sans: pick_installed_family(
                    font_system,
                    &["Bahnschrift", "Segoe UI Variable Display"],
                    "Segoe UI Variable Display",
                ),
                ed_serif: pick_installed_family(
                    font_system,
                    &["Georgia", "Constantia", "Times New Roman"],
                    "Segoe UI Variable Display",
                ),
            };
            self.fonts_bits = Some(self.loaded_font_bits);
        }
        self.fonts
    }

    pub(crate) fn clear_cache(&mut self) {
        self.plans.clear();
        self.em_widths.clear();
        self.sprites.clear();
        self.papers.clear();
    }

    fn cap_ratio(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        family: &'static str,
        weight: Weight,
        italic: bool,
    ) -> f32 {
        let key = (family, weight.0, italic);
        if let Some(&r) = self.cap_ratios.get(&key) {
            return r;
        }
        let mut buf = Buffer::new(font_system, Metrics::new(PROBE_PX, PROBE_PX * 1.25));
        buf.set_size(None, None);
        let attrs = Attrs::new()
            .family(Family::Name(family))
            .weight(weight)
            .style(if italic { Style::Italic } else { Style::Normal });
        buf.set_text("H", &attrs, Shaping::Advanced, None);
        buf.shape_until_scroll(font_system, false);
        let mut top = f32::INFINITY;
        let mut bot = f32::NEG_INFINITY;
        if let Some(run) = buf.layout_runs().next() {
            for g in run.glyphs {
                let p = g.physical((0.0, 0.0), 1.0);
                if let Some(img) = swash_cache.get_image(font_system, p.cache_key)
                    && img.placement.height > 0
                {
                    let gtop = p.y as f32 - img.placement.top as f32;
                    top = top.min(gtop);
                    bot = bot.max(gtop + img.placement.height as f32);
                }
            }
        }
        let ratio = if bot > top && bot.is_finite() && top.is_finite() {
            ((bot - top) / PROBE_PX).clamp(0.45, 1.05)
        } else {
            0.72
        };
        self.cap_ratios.insert(key, ratio);
        ratio
    }

    #[allow(clippy::too_many_arguments)]
    fn measure_em(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        text: &str,
        family: &'static str,
        weight: Weight,
        italic: bool,
        tracking: f32,
        stretch_x: f32,
    ) -> f32 {
        if text.is_empty() {
            return 0.4;
        }
        let key = EmKey {
            text: text.to_owned(),
            family,
            weight: weight.0,
            italic,
            tracking_x100: (tracking * 100.0).round() as u16,
            stretch_x100: (stretch_x * 100.0).round() as u16,
        };
        if let Some(&w) = self.em_widths.get(&key) {
            return w;
        }
        let cap_h =
            (PROBE_PX * self.cap_ratio(font_system, swash_cache, family, weight, italic)).max(12.0);
        let mut buf = Buffer::new(font_system, Metrics::new(PROBE_PX, PROBE_PX * 1.25));
        buf.set_size(None, None);
        let attrs = Attrs::new()
            .family(Family::Name(family))
            .weight(weight)
            .style(if italic { Style::Italic } else { Style::Normal });
        buf.set_text(text, &attrs, Shaping::Advanced, None);
        buf.shape_until_scroll(font_system, false);
        let mut raw_w = 0.0_f32;
        let mut glyph_count = 0usize;
        if let Some(run) = buf.layout_runs().next() {
            raw_w = run.line_w;
            glyph_count = run.glyphs.len();
        }
        let extra = if tracking > 1.0 && glyph_count > 1 {
            (tracking - 1.0) * PROBE_PX * 0.45 * (glyph_count - 1) as f32
        } else {
            0.0
        };
        let em = (((raw_w + extra) * stretch_x) / cap_h).max(0.22);
        if self.em_widths.len() >= EM_CACHE_CAP {
            self.em_widths.clear();
        }
        self.em_widths.insert(key, em);
        em
    }

    #[allow(clippy::too_many_arguments)]
    fn get_or_build_plan(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        template: EditTemplate,
        lines: &[Line],
        word_lines: &HashMap<String, usize>,
        idx: usize,
        align: Position,
        screen_w: f32,
        screen_h: f32,
        size: f32,
        block_pillars: bool,
    ) -> Option<TemplatePlan> {
        let line = lines.get(idx)?;
        let key = PlanKey {
            line_bits: line.time_secs.to_bits(),
            end_bits: line.end_secs.map_or(0, f64::to_bits),
            chars_len: line.chars.as_ref().map_or(0, Vec::len),
            text_hash: kr_core::stage::edit_template::line_seed(idx, &line.text),
            adlib_hash: kr_core::stage::edit_template::line_seed(idx, &line.adlib),
            idx,
            template: match template {
                EditTemplate::Original => 0,
                EditTemplate::Block => 1,
                EditTemplate::Paper => 2,
                EditTemplate::Editorial => 3,
            },
            align: match align {
                Position::Left => 0,
                Position::Center => 1,
                Position::Right => 2,
            },
            screen_w: screen_w.round() as u32,
            screen_h: screen_h.round() as u32,
            size_x100: (size * 100.0).round() as u32,
            block_pillars,
        };
        if let Some(hit) = self.plans.get(&key) {
            return Some(hit.clone());
        }

        let fonts = self.resolved_fonts(font_system);
        let block_light = fonts.block_light;
        let block_heavy = fonts.block_heavy;
        let hand_fam = fonts.hand_fam;
        let ed_sans = fonts.ed_sans;
        let ed_serif = fonts.ed_serif;

        let plan = plan_template(
            template,
            idx,
            lines,
            word_lines,
            align,
            screen_w,
            screen_h,
            size,
            block_pillars,
            |text, heavy, italic| match template {
                EditTemplate::Block => {
                    if heavy {
                        let w = if block_heavy.eq_ignore_ascii_case("Impact") {
                            Weight::NORMAL
                        } else {
                            Weight::BLACK
                        };
                        self.measure_em(
                            font_system,
                            swash_cache,
                            text,
                            block_heavy,
                            w,
                            false,
                            1.0,
                            1.14,
                        )
                    } else {
                        self.measure_em(
                            font_system,
                            swash_cache,
                            text,
                            block_light,
                            Weight::BOLD,
                            false,
                            1.18,
                            1.0,
                        )
                    }
                }
                EditTemplate::Paper => self.measure_em(
                    font_system,
                    swash_cache,
                    text,
                    hand_fam,
                    Weight::NORMAL,
                    false,
                    1.0,
                    1.0,
                ),
                EditTemplate::Editorial => {
                    if italic {
                        self.measure_em(
                            font_system,
                            swash_cache,
                            text,
                            ed_serif,
                            Weight::NORMAL,
                            true,
                            1.0,
                            1.0,
                        )
                    } else {
                        self.measure_em(
                            font_system,
                            swash_cache,
                            text,
                            ed_sans,
                            Weight::BOLD,
                            false,
                            1.04,
                            1.0,
                        )
                    }
                }
                EditTemplate::Original => 0.6,
            },
        )?;
        if self.plans.len() >= PLAN_CACHE_CAP {
            self.plans.clear();
        }
        self.plans.insert(key, plan.clone());
        Some(plan)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_sublines(
        &mut self,
        stage_renderer: &mut super::StageRenderer,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        pixmap: &mut Pixmap,
        origin: (f32, f32),
        cfg: &Config,
        line: &Line,
        anchor: (f32, f32),
        half_w: f32,
        half_h: f32,
        s: f32,
        align: Position,
        cols: [[u8; 3]; 3],
        eff_alpha: f32,
    ) {
        let white_mode = cfg.color == ColorMode::White;
        let maxw = (half_w * 2.0).max(160.0);
        if cfg.romaji.enabled && !line.romaji.trim().is_empty() {
            let r_px = (14.5 * s).clamp(9.0, 26.0);
            let r_rgb = [cfg.romaji.color.r, cfg.romaji.color.g, cfg.romaji.color.b];
            let rsp = stage_renderer.get_or_build_sprite(
                font_system,
                swash_cache,
                line.romaji.trim(),
                &cfg.font,
                r_px,
                Weight::SEMIBOLD,
                cfg.romaji.italic,
                cfg,
                s,
                r_rgb,
                cols[0],
                0.0,
                cfg.romaji.shadow,
                None,
                false,
                white_mode,
            );
            let x = match align {
                Position::Left => anchor.0 - half_w - origin.0,
                Position::Right => anchor.0 + half_w - rsp.text_w - origin.0,
                Position::Center => anchor.0 - rsp.text_w * 0.5 - origin.0,
            };
            let y = anchor.1 - half_h - 18.0 * s.max(0.55) - origin.1;
            blit_sprite(
                pixmap,
                &rsp,
                Transform::from_translate(x, y),
                eff_alpha * cfg.romaji.opacity,
            );
        }

        if cfg.translation.enabled && !line.translation.trim().is_empty() {
            let tr_px = (16.5 * s).clamp(9.5, 30.0);
            let tr_rows = wrap_translation(
                font_system,
                line.translation.trim(),
                &cfg.font,
                tr_px,
                cfg.translation.italic,
                maxw,
            );
            let tr_rgb = [
                cfg.translation.color.r,
                cfg.translation.color.g,
                cfg.translation.color.b,
            ];
            let base_y = anchor.1 + half_h + 16.0 * s.max(0.5) + tr_px * 0.72 - origin.1;
            for (i, txt) in tr_rows.iter().enumerate() {
                let tsp = stage_renderer.get_or_build_sprite(
                    font_system,
                    swash_cache,
                    txt,
                    &cfg.font,
                    tr_px,
                    Weight::SEMIBOLD,
                    cfg.translation.italic,
                    cfg,
                    s,
                    tr_rgb,
                    cols[0],
                    0.0,
                    cfg.translation.shadow,
                    None,
                    false,
                    white_mode,
                );
                let x = match align {
                    Position::Left => anchor.0 - half_w - origin.0,
                    Position::Right => anchor.0 + half_w - tsp.text_w - origin.0,
                    Position::Center => anchor.0 - tsp.text_w * 0.5 - origin.0,
                };
                blit_sprite(
                    pixmap,
                    &tsp,
                    Transform::from_translate(x, base_y + i as f32 * tr_px * 1.18),
                    eff_alpha * cfg.translation.opacity,
                );
            }
        }
    }

    pub(crate) fn render(
        stage_renderer: &mut super::StageRenderer,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        input: &mut StageRenderInput<'_>,
    ) -> Option<LayerFrame> {
        let cfg = input.cfg;
        let template = cfg.edit_template;
        ensure_template_fonts(
            font_system,
            template,
            &mut stage_renderer.template_renderer.loaded_font_bits,
        );
        let s = (cfg.effective_edit_scale() * input.scale_factor).max(0.25);
        let sw = input.screen_w.max(1) as f32;
        let sh = input.screen_h.max(1) as f32;
        let cols = match cfg.color {
            ColorMode::White => WHITE_PALETTE,
            ColorMode::Custom => {
                let c = [cfg.text_color.r, cfg.text_color.g, cfg.text_color.b];
                [c, c, c]
            }
            ColorMode::Album => input.palette,
        };
        let beat = if cfg.beat && cfg.beat_text {
            input.stage.beat_pulse(input.now_secs)
        } else {
            0.0
        };
        let toast_on = input.stage.toast_active(input.now_secs);
        let show_lyrics = input.overlay_alpha > 0.003 && !input.lines.is_empty();

        let mut items: Vec<(StageEntry, TemplatePlan, f64, bool)> = Vec::new();
        let mut interlude_cur: Option<StageEntry> = None;
        if show_lyrics {
            let exit_secs = cfg.effective_exit_secs();
            for (e, t_exit) in &input.stage.exiting {
                let gone = (input.now_secs - *t_exit).max(0.0);
                if gone >= exit_secs {
                    continue;
                }
                if let Some(plan) = stage_renderer.template_renderer.get_or_build_plan(
                    font_system,
                    swash_cache,
                    template,
                    input.lines,
                    &input.stage.word_lines,
                    e.idx,
                    e.place.align,
                    sw,
                    sh,
                    s,
                    cfg.block_pillars,
                ) {
                    items.push((e.clone(), plan, gone, false));
                }
            }
            if let Some(cur) = input.stage.cur.clone() {
                let line_opt = input.lines.get(cur.idx);
                if line_opt.is_some_and(|l| l.text.is_empty()) {
                    if items.is_empty() && input.stage.particles.is_empty() {
                        // Fast path when no previous line or particles remain on screen.
                        return render_interlude_only(
                            font_system,
                            swash_cache,
                            input,
                            &cur,
                            cols,
                            s,
                            toast_on,
                        );
                    }
                    interlude_cur = Some(cur);
                } else if let Some(plan) = stage_renderer.template_renderer.get_or_build_plan(
                    font_system,
                    swash_cache,
                    template,
                    input.lines,
                    &input.stage.word_lines,
                    cur.idx,
                    cur.place.align,
                    sw,
                    sh,
                    s,
                    cfg.block_pillars,
                ) {
                    items.push((cur, plan, 0.0, true));
                }
            }
        }

        if items.is_empty()
            && interlude_cur.is_none()
            && !toast_on
            && input.stage.particles.is_empty()
        {
            return None;
        }

        // Place templates down to a clean safe margin using projected tilted/zoomed bounds,
        // and expand the offscreen LayerFrame union generously so entrances never hit a clip box.
        let safe_pad = bounds::SAFE_PAD;
        let mut clamped_centers = Vec::with_capacity(items.len());
        let mut sub_pads = Vec::with_capacity(items.len());
        let mut union: Option<RectF> = None;
        let mut expand = |r: RectF| {
            union = Some(match union {
                Some(u) => u.union(r),
                None => r,
            });
        };
        for (e, plan, gone, _) in &items {
            let line_ref = input.lines.get(e.idx);
            let sub_top =
                if cfg.romaji.enabled && line_ref.is_some_and(|l| !l.romaji.trim().is_empty()) {
                    28.0 * s.max(0.55)
                } else {
                    0.0
                };
            let sub_bot = if cfg.translation.enabled
                && line_ref.is_some_and(|l| !l.translation.trim().is_empty())
            {
                44.0 * s.max(0.55)
            } else {
                0.0
            };
            sub_pads.push((sub_top, sub_bot));
            let base_ext = bounds::worst_case_extents(template, plan, cfg, sw);
            let ext = (
                base_ext.0,
                base_ext.1 + sub_top,
                base_ext.2,
                base_ext.3 + sub_bot,
            );
            let (cx, cy) = if cfg.edit_custom_pos {
                let u = ((cfg.edit_x - 0.10) / 0.80).clamp(0.0, 1.0);
                let v = ((cfg.edit_y - 0.11) / 0.78).clamp(0.0, 1.0);
                let min_cx = safe_pad + ext.0;
                let max_cx = sw - safe_pad - ext.2;
                let cx = if min_cx >= max_cx {
                    sw * 0.5 + (ext.0 - ext.2) * 0.5
                } else {
                    min_cx + (max_cx - min_cx) * u
                };
                let min_cy = safe_pad + ext.1;
                let max_cy = sh - safe_pad - ext.3;
                let cy = if min_cy >= max_cy {
                    sh * 0.5 + (ext.1 - ext.3) * 0.5
                } else {
                    min_cy + (max_cy - min_cy) * v
                };
                (cx, cy)
            } else {
                bounds::clamp_anchor_inside_screen((e.place.ax, e.place.cy), ext, sw, sh, safe_pad)
            };
            clamped_centers.push((cx, cy));
            if template == EditTemplate::Block && !plan.pieces.is_empty() {
                // Tight dirty bounds covering only active words + live animation overshoot.
                let starts: Vec<f64> = plan.pieces.iter().map(|p| p.word.start).collect();
                let (cam_x, cam_y, raw_u) =
                    block::sample_block_camera(plan, &starts, input.pos_secs, cfg.block_camera);
                let out = if *gone > 0.0 {
                    kr_core::animation::clamp01((*gone as f32) / cfg.effective_exit_secs() as f32)
                } else {
                    0.0
                };
                let age = (input.pos_secs - starts[0]).max(0.0) as f32;
                let zoom = (1.0 + 0.012 * age.min(6.0) + 0.05 * out) * (1.0 + 0.038 * beat);
                let yaw = plan.yaw_deg + 3.2 * (age * 0.7).sin();
                let lin = bounds::block_cam_linear(plan, cfg, sw, yaw, raw_u, zoom);
                let mut active: Option<RectF> = None;
                for piece in &plan.pieces {
                    let t = (input.pos_secs - piece.word.start) as f32;
                    if t < 0.0 {
                        continue;
                    }
                    let mut r = piece.rect;
                    let entering = t < 0.30;
                    if entering {
                        match piece.enter {
                            kr_core::stage::edit_template::PieceEnter::Slide => {
                                r = r.adjusted(0.0, 0.0, piece.size * 1.7, 0.0);
                            }
                            kr_core::stage::edit_template::PieceEnter::Rise => {
                                r = r.adjusted(0.0, 0.0, 0.0, piece.size * 1.15);
                            }
                            kr_core::stage::edit_template::PieceEnter::Punch => {
                                r = r.adjusted(
                                    -piece.size * 0.65,
                                    -piece.size * 0.45,
                                    piece.size * 0.85,
                                    piece.size * 0.45,
                                );
                            }
                            _ => {}
                        }
                    }
                    if out > 0.0 {
                        r = r.adjusted(
                            -piece.size * 0.8,
                            -piece.size * 0.2,
                            piece.size * 0.8,
                            piece.size * 0.2,
                        );
                    }
                    active = Some(match active {
                        Some(acc) => acc.union(r),
                        None => r,
                    });
                }
                let a_rect = active.unwrap_or(plan.bounds);
                let a_ext = bounds::project_rect_extents(a_rect, lin, cam_x, cam_y);
                let aa_pad = 24.0_f32;
                let star_pad = (0.65 * raw_u).max(16.0);
                expand(RectF::new(
                    cx - a_ext.0 - aa_pad - 0.36 * raw_u,
                    cy - a_ext.1 - aa_pad,
                    a_ext.0 + a_ext.2 + aa_pad * 2.0 + 0.36 * raw_u + star_pad,
                    a_ext.1 + a_ext.3 + aa_pad * 2.0,
                ));
                if sub_top > 0.0 || sub_bot > 0.0 {
                    expand(RectF::new(
                        cx - base_ext.0 - 20.0,
                        cy - base_ext.1 - sub_top - 12.0,
                        base_ext.0 + base_ext.2 + 40.0,
                        base_ext.1 + base_ext.3 + sub_top + sub_bot + 24.0,
                    ));
                }
            } else {
                let half_w = ext.0.max(ext.2);
                let half_h = ext.1.max(ext.3);
                let (anim_pad_x, anim_pad_y) = match template {
                    EditTemplate::Editorial => (28.0, 36.0),
                    _ => (
                        (96.0 * s.max(0.6)).max(half_w * 0.35),
                        (96.0 * s.max(0.6)).max(half_h * 0.35),
                    ),
                };
                expand(RectF::new(
                    cx - ext.0 - anim_pad_x,
                    cy - ext.1 - anim_pad_y,
                    ext.0 + ext.2 + anim_pad_x * 2.0,
                    ext.1 + ext.3 + anim_pad_y * 2.0,
                ));
            }
        }
        if let Some(ref icur) = interlude_cur {
            let pad = 72.0 * s.max(0.5);
            expand(RectF::new(
                icur.place.ax - pad,
                icur.place.cy - pad,
                pad * 2.0,
                pad * 2.0,
            ));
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
                cfg.scale * input.scale_factor,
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

        for (((e, plan, gone, is_cur), &center), &sub_pad) in
            items.iter().zip(&clamped_centers).zip(&sub_pads)
        {
            let eff_alpha = if *is_cur {
                input.overlay_alpha
            } else {
                input.overlay_alpha * 0.96
            };
            let (drawn_center, drawn_half) = match template {
                EditTemplate::Block => block::draw(
                    &mut stage_renderer.template_renderer,
                    font_system,
                    swash_cache,
                    &mut pixmap,
                    origin,
                    center,
                    plan,
                    input.pos_secs,
                    *gone,
                    eff_alpha,
                    beat,
                    sw,
                    sh,
                    sub_pad,
                    cfg,
                    cols,
                    input.palette,
                ),
                EditTemplate::Paper => (
                    center,
                    paper::draw(
                        &mut stage_renderer.template_renderer,
                        font_system,
                        swash_cache,
                        &mut pixmap,
                        origin,
                        center,
                        plan,
                        input.pos_secs,
                        *gone,
                        eff_alpha,
                        beat,
                        cfg,
                        input.palette,
                    ),
                ),
                EditTemplate::Editorial => (
                    center,
                    editorial::draw(
                        &mut stage_renderer.template_renderer,
                        font_system,
                        swash_cache,
                        &mut pixmap,
                        origin,
                        center,
                        plan,
                        input.pos_secs,
                        *gone,
                        eff_alpha,
                        beat,
                        e.place.align,
                        cfg,
                        cols,
                        input.palette,
                    ),
                ),
                EditTemplate::Original => (center, (0.0, 0.0)),
            };
            if *is_cur && let Some(line) = input.lines.get(e.idx) {
                let mut tr_renderer = std::mem::take(&mut stage_renderer.template_renderer);
                tr_renderer.render_sublines(
                    stage_renderer,
                    font_system,
                    swash_cache,
                    &mut pixmap,
                    origin,
                    cfg,
                    line,
                    drawn_center,
                    drawn_half.0.max(90.0 * s),
                    drawn_half.1.max(28.0 * s),
                    s,
                    e.place.align,
                    cols,
                    eff_alpha,
                );
                stage_renderer.template_renderer = tr_renderer;
            }
        }

        if let Some(ref icur) = interlude_cur
            && let Some(line) = input.lines.get(icur.idx)
        {
            super::interlude::draw_interlude(
                &mut pixmap,
                Transform::from_translate(icur.place.ax - origin.0, icur.place.cy - origin.1),
                cfg.interlude_style,
                icur.place.align,
                input.lines,
                icur.idx,
                line,
                cols,
                input.now_secs,
                input.pos_secs,
                input.stage.track_duration_secs,
                input.stage.beat_pulse(input.now_secs),
                s.max(0.55),
                input.overlay_alpha,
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
                cfg.scale * input.scale_factor,
            );
        }

        let mut bgra = pixmap.take();
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        Some(LayerFrame {
            x: x0,
            y: y0,
            width: buf_w,
            height: buf_h,
            bgra_premul: bgra,
            global_alpha: 255,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_render::StageRenderer;
    use kr_core::stage::Stage;

    #[test]
    fn all_edit_templates_render_visible_frames() {
        let mut fs = crate::fonts::create_font_system();
        let mut sw = SwashCache::new();
        let mut sr = StageRenderer::new();
        let mut line = Line::new(0.0, "Dancing in the neon night");
        line.adlib = "yeah".to_owned();
        line.romaji = "odoru yoru".to_owned();
        line.translation = "Menari di malam neon".to_owned();
        line.chorus = true;
        let lines = vec![line, Line::new(5.0, "Next line")];
        let pal = [[240, 120, 160], [120, 195, 255], [255, 240, 210]];

        for tpl in [
            EditTemplate::Block,
            EditTemplate::Paper,
            EditTemplate::Editorial,
        ] {
            let mut cfg = Config {
                mode: kr_core::config::DisplayMode::Edit,
                edit_template: tpl,
                block_album: true,
                paper_washi: true,
                translation: kr_core::config::TranslationSettings {
                    enabled: true,
                    ..Default::default()
                },
                romaji: kr_core::config::RomajiSettings {
                    enabled: true,
                    ..Default::default()
                },
                ..Default::default()
            };
            cfg.clamp();
            let mut stage = Stage::new(42);
            stage.advance(
                &lines,
                Some(0),
                0.0,
                1280.0,
                720.0,
                cfg.effective_edit_scale(),
                36.0,
                &cfg,
                None,
                false,
                |_, _| (240.0, 60.0),
            );
            let mut input = StageRenderInput {
                screen_w: 1280,
                screen_h: 720,
                scale_factor: 1.0,
                cfg: &cfg,
                lines: &lines,
                stage: &mut stage,
                now_secs: 1.8,
                pos_secs: 1.8,
                overlay_alpha: 1.0,
                palette: pal,
                card_rect: None,
            };
            let frame = sr
                .render(&mut fs, &mut sw, &mut input)
                .unwrap_or_else(|| panic!("template {tpl:?} returned None"));
            assert!(frame.width > 0 && frame.height > 0);
            let has_alpha = frame.bgra_premul.chunks_exact(4).any(|px| px[3] > 20);
            assert!(has_alpha, "template {tpl:?} produced empty alpha");
        }
    }

    #[test]
    fn plan_cache_distinguishes_different_text_at_same_timestamp() {
        let mut fs = crate::fonts::create_font_system();
        let mut sw = SwashCache::new();
        let mut tr = TemplateRenderer::new();
        let wl = HashMap::new();
        let a = vec![Line::new(0.0, "First song opening")];
        let b = vec![Line::new(0.0, "Different lyric line")];
        let pa = tr
            .get_or_build_plan(
                &mut fs,
                &mut sw,
                EditTemplate::Block,
                &a,
                &wl,
                0,
                Position::Center,
                1280.0,
                720.0,
                1.0,
                true,
            )
            .expect("plan a");
        let pb = tr
            .get_or_build_plan(
                &mut fs,
                &mut sw,
                EditTemplate::Block,
                &b,
                &wl,
                0,
                Position::Center,
                1280.0,
                720.0,
                1.0,
                true,
            )
            .expect("plan b");
        assert_ne!(pa.pieces[0].word.text, pb.pieces[0].word.text);
    }
}
