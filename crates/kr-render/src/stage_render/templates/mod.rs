mod block;
mod block_sub;
mod bounds;
mod cache;
mod editorial;
mod paper;
mod paper_strip;
mod raster;
#[cfg(test)]
mod tests;

pub(crate) use cache::TemplateRenderer;
use cache::{
    BLOCK_SUB_CACHE_CAP, BlockSubKey, BlockSubSprite, PAPER_CACHE_CAP, PaperKey, PaperSprite,
    SPRITE_CACHE_CAP, STRIP_CACHE_CAP, StripKey, StripSprite, TplSprite, TplSpriteKey,
};
use raster::{
    draw_tpl_sprite, draw_tpl_sprite_q, get_or_build_tpl_sprite, rasterize_text_mask,
    render_interlude_only,
};

use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::config::{ColorMode, Config, EditTemplate, Position};
use kr_core::lyrics::model::Line;
use kr_core::stage::edit_template::TemplatePlan;
use kr_core::stage::{RectF, StageEntry};
use tiny_skia::{Pixmap, Transform};

use super::StageRenderInput;
use super::helpers::{compute_toast_rect, draw_particles, draw_toast, wrap_translation};
use super::sprite::blit_sprite;
use crate::LayerFrame;
use crate::colors::WHITE_PALETTE;
use crate::fonts::ensure_template_fonts;

struct PaperSub {
    romaji: Option<paper_strip::StripSpec>,
    translation: Option<paper_strip::StripSpec>,
}

impl TemplateRenderer {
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
                    cfg.romaji.enabled,
                    &cfg.font,
                    cfg.romaji.italic,
                ) {
                    items.push((e.clone(), plan, gone, false));
                }
            }
            if let Some(cur) = input.stage.cur.clone() {
                let line_opt = input.lines.get(cur.idx);
                if line_opt.is_some_and(|l| l.text.is_empty()) {
                    if items.is_empty() && input.stage.particles.is_empty() {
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
                    cfg.romaji.enabled,
                    &cfg.font,
                    cfg.romaji.italic,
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

        // Expand LayerFrame union so entrances never clip against the surface edge.
        let safe_pad = bounds::SAFE_PAD;
        let mut clamped_centers = Vec::with_capacity(items.len());
        let mut paper_subs: Vec<PaperSub> = Vec::with_capacity(items.len());
        let mut block_subs: Vec<Option<block_sub::BlockSubBundle>> =
            Vec::with_capacity(items.len());
        let mut block_cams: Vec<Option<block::BlockFrameCam>> = Vec::with_capacity(items.len());
        let mut union: Option<RectF> = None;
        let mut expand = |r: RectF| {
            union = Some(match union {
                Some(u) => u.union(r),
                None => r,
            });
        };
        let tilt_mul = cfg.paper_tilt.clamp(0.0, 1.6);
        for (e, plan, gone, _) in &items {
            let line_ref = input.lines.get(e.idx);
            let base_ext = bounds::worst_case_extents(template, plan, cfg, sw);
            let mut b_sub: Option<block_sub::BlockSubBundle> = None;
            let (ext, p_sub) = if template == EditTemplate::Paper {
                let is_note = paper_strip::paper_is_note(cfg);
                let has_inline_romaji = plan
                    .pieces
                    .iter()
                    .any(|p| !p.word.is_adlib && !p.romaji.is_empty());
                let max_strip_w = if is_note {
                    (305.0 * s.max(0.72)).max(210.0)
                } else {
                    (285.0 * s.max(0.72)).max(210.0)
                }
                .min((sw - safe_pad * 2.0 - 20.0).max(80.0));
                let r_spec = if !has_inline_romaji
                    && cfg.romaji.enabled
                    && cfg.romaji.opacity > 0.01
                    && let Some(line) = line_ref
                    && !line.romaji.trim().is_empty()
                {
                    let r_px = (12.5 * s.max(0.68)).clamp(10.0, 22.0);
                    paper_strip::measure_strip(
                        &mut stage_renderer.template_renderer,
                        font_system,
                        swash_cache,
                        line.romaji.trim(),
                        &cfg.font,
                        r_px,
                        cfg.romaji.italic,
                        max_strip_w,
                        if is_note { 13.0 } else { 4.0 },
                        if is_note { 8.0 } else { 2.0 },
                        -1.2 * tilt_mul,
                        is_note,
                        plan.seed ^ 0x524F_4D41,
                    )
                } else {
                    None
                };
                let tr_spec = if cfg.translation.enabled
                    && cfg.translation.opacity > 0.01
                    && let Some(line) = line_ref
                    && !line.translation.trim().is_empty()
                {
                    let tr_px = (14.0 * s.max(0.70)).clamp(11.5, 26.0);
                    paper_strip::measure_strip(
                        &mut stage_renderer.template_renderer,
                        font_system,
                        swash_cache,
                        line.translation.trim(),
                        &cfg.font,
                        tr_px,
                        cfg.translation.italic,
                        max_strip_w,
                        if is_note { 16.0 } else { 4.0 },
                        if is_note { 10.0 } else { 2.0 },
                        1.1 * tilt_mul,
                        is_note,
                        plan.seed ^ 0x5452_414E,
                    )
                } else {
                    None
                };
                let top_gap = if cfg.paper_washi {
                    (0.14 * plan.unit).max(8.0)
                } else {
                    (0.08 * plan.unit).max(4.0)
                };
                let bot_gap = (0.06 * plan.unit).max(4.0);
                let stop = r_spec
                    .as_ref()
                    .map_or(0.0, |sp| top_gap + sp.rot_hh * 2.0 + 4.0);
                let sbot = tr_spec
                    .as_ref()
                    .map_or(0.0, |sp| bot_gap + sp.rot_hh * 2.0 + 8.0);
                (
                    (base_ext.0, base_ext.1 + stop, base_ext.2, base_ext.3 + sbot),
                    (r_spec, tr_spec),
                )
            } else if template == EditTemplate::Block {
                let bundle = block_sub::measure_block_subs(
                    &mut stage_renderer.template_renderer,
                    font_system,
                    swash_cache,
                    plan,
                    line_ref,
                    cfg,
                    s,
                    sw,
                    cols,
                    input.palette,
                );
                let settled_lin =
                    bounds::block_cam_linear(plan, cfg, sw, plan.yaw_deg, plan.unit, 1.072);
                let settled_unit =
                    bounds::block_cam_linear(plan, cfg, sw, plan.yaw_deg, 1.0, 1.072);
                let projected = block_sub::project_sub_extents(
                    base_ext,
                    &bundle,
                    plan,
                    settled_lin,
                    settled_unit,
                    plan.bounds.center_x(),
                    plan.bounds.center_y(),
                    plan.bounds.y,
                    plan.bounds.bottom(),
                );
                if !bundle.is_empty() {
                    b_sub = Some(bundle);
                }
                (projected, (None, None))
            } else {
                let stop = if cfg.romaji.enabled
                    && line_ref.is_some_and(|l| !l.romaji.trim().is_empty())
                {
                    28.0 * s.max(0.55)
                } else {
                    0.0
                };
                let sbot = if cfg.translation.enabled
                    && line_ref.is_some_and(|l| !l.translation.trim().is_empty())
                {
                    44.0 * s.max(0.55)
                } else {
                    0.0
                };
                (
                    (base_ext.0, base_ext.1 + stop, base_ext.2, base_ext.3 + sbot),
                    (None, None),
                )
            };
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
            if template == EditTemplate::Paper {
                let (_, cam_cy, _) = kr_core::stage::edit_template::settle_camera_pieces(
                    &plan.views,
                    &plan.pieces,
                    input.pos_secs,
                    0.05,
                    0.60,
                );
                let beat_sc = 1.0 + 0.04 * beat;
                let paper_edge_pad = (0.07 * plan.unit).max(4.0);
                let active_top = paper::active_top_local(plan, input.pos_secs);
                let active_bot = paper::active_bottom_local(plan, input.pos_secs);
                let top_y = cy + (active_top - cam_cy) * plan.unit * beat_sc - paper_edge_pad;
                let bot_y = cy + (active_bot - cam_cy) * plan.unit * beat_sc + paper_edge_pad;
                if let Some(ref rsp) = p_sub.0 {
                    let top_gap = if cfg.paper_washi {
                        (0.14 * plan.unit).max(8.0)
                    } else {
                        (0.08 * plan.unit).max(4.0)
                    };
                    let (sx, sy) = paper_strip::clamp_strip_center(
                        cx,
                        top_y - top_gap - rsp.rot_hh,
                        rsp,
                        sw,
                        sh,
                    );
                    expand(RectF::new(
                        sx - rsp.rot_hw - 6.0,
                        sy - rsp.rot_hh - 6.0,
                        rsp.rot_hw * 2.0 + 12.0,
                        rsp.rot_hh * 2.0 + 12.0,
                    ));
                }
                if let Some(ref tsp) = p_sub.1 {
                    let bot_gap = (0.06 * plan.unit).max(4.0);
                    let (sx, sy) = paper_strip::clamp_strip_center(
                        cx,
                        bot_y + bot_gap + tsp.rot_hh,
                        tsp,
                        sw,
                        sh,
                    );
                    expand(RectF::new(
                        sx - tsp.rot_hw - 8.0,
                        sy - tsp.rot_hh - 12.0,
                        tsp.rot_hw * 2.0 + 16.0,
                        tsp.rot_hh * 2.0 + 30.0,
                    ));
                }
            }
            paper_subs.push(PaperSub {
                romaji: p_sub.0,
                translation: p_sub.1,
            });
            clamped_centers.push((cx, cy));
            let mut b_cam: Option<block::BlockFrameCam> = None;
            if template == EditTemplate::Block && !plan.pieces.is_empty() {
                if let Some(fc) = block::compute_frame_cam(
                    (cx, cy),
                    plan,
                    input.pos_secs,
                    *gone,
                    beat,
                    sw,
                    sh,
                    b_sub.as_ref(),
                    cfg,
                ) {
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
                        if fc.out > 0.0 {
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
                    let mut a_ext = bounds::project_rect_extents(a_rect, fc.lin, fc.cx, fc.cy);
                    let aa_pad = 24.0_f32;
                    let star_pad = (0.65 * fc.unit).max(16.0);
                    a_ext = (
                        a_ext.0 + aa_pad + 0.36 * fc.unit,
                        a_ext.1 + aa_pad,
                        a_ext.2 + aa_pad + star_pad,
                        a_ext.3 + aa_pad,
                    );
                    if let Some(ref bundle) = b_sub {
                        let (active_top, active_bot) =
                            block_sub::active_vertical_local(plan, input.pos_secs);
                        a_ext = block_sub::project_sub_extents(
                            a_ext,
                            bundle,
                            plan,
                            fc.lin,
                            fc.lin_unit,
                            fc.cx,
                            fc.cy,
                            active_top,
                            active_bot,
                        );
                    }
                    expand(RectF::new(
                        fc.clamped_center.0 - a_ext.0,
                        fc.clamped_center.1 - a_ext.1,
                        a_ext.0 + a_ext.2,
                        a_ext.1 + a_ext.3,
                    ));
                    b_cam = Some(fc);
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
            block_subs.push(b_sub);
            block_cams.push(b_cam);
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

        for (((((e, plan, gone, is_cur), &center), p_sub), b_sub), b_cam) in items
            .iter()
            .zip(&clamped_centers)
            .zip(&paper_subs)
            .zip(&block_subs)
            .zip(&block_cams)
        {
            let eff_alpha = if *is_cur {
                input.overlay_alpha
            } else {
                input.overlay_alpha * 0.96
            };
            let (drawn_center, drawn_half) = match template {
                EditTemplate::Block => match b_cam {
                    Some(fc) => block::draw(
                        &mut stage_renderer.template_renderer,
                        font_system,
                        swash_cache,
                        &mut pixmap,
                        origin,
                        fc,
                        plan,
                        input.pos_secs,
                        eff_alpha,
                        beat,
                        b_sub.as_ref(),
                        cfg,
                        cols,
                        input.palette,
                    ),
                    None => (center, (0.0, 0.0)),
                },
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
            if template == EditTemplate::Paper {
                let first_start = plan.pieces.first().map_or(input.pos_secs, |p| p.word.start);
                let (_, cam_cy, _) = kr_core::stage::edit_template::settle_camera_pieces(
                    &plan.views,
                    &plan.pieces,
                    input.pos_secs,
                    0.05,
                    0.60,
                );
                let beat_sc = 1.0 + 0.04 * beat;
                let paper_edge_pad = (0.07 * plan.unit).max(4.0);
                let active_top = paper::active_top_local(plan, input.pos_secs);
                let active_bot = paper::active_bottom_local(plan, input.pos_secs);
                let top_y =
                    drawn_center.1 + (active_top - cam_cy) * plan.unit * beat_sc - paper_edge_pad;
                let bot_y =
                    drawn_center.1 + (active_bot - cam_cy) * plan.unit * beat_sc + paper_edge_pad;
                let note_reveal = paper_strip::note_reveal_time(plan);
                if let Some(ref rsp) = p_sub.romaji {
                    let top_gap = if cfg.paper_washi {
                        (0.14 * plan.unit).max(8.0)
                    } else {
                        (0.08 * plan.unit).max(4.0)
                    };
                    let sc = paper_strip::clamp_strip_center(
                        drawn_center.0,
                        top_y - top_gap - rsp.rot_hh,
                        rsp,
                        sw,
                        sh,
                    );
                    paper_strip::draw_paper_strip(
                        &mut stage_renderer.template_renderer,
                        font_system,
                        swash_cache,
                        &mut pixmap,
                        origin,
                        sc,
                        rsp,
                        cfg,
                        input.palette,
                        true,
                        input.pos_secs,
                        first_start,
                        *gone,
                        eff_alpha,
                    );
                }
                if let Some(ref tsp) = p_sub.translation {
                    let bot_gap = (0.06 * plan.unit).max(4.0);
                    let reveal_at = if tsp.is_note {
                        note_reveal
                    } else {
                        first_start
                    };
                    let sc = paper_strip::clamp_strip_center(
                        drawn_center.0,
                        bot_y + bot_gap + tsp.rot_hh,
                        tsp,
                        sw,
                        sh,
                    );
                    paper_strip::draw_paper_strip(
                        &mut stage_renderer.template_renderer,
                        font_system,
                        swash_cache,
                        &mut pixmap,
                        origin,
                        sc,
                        tsp,
                        cfg,
                        input.palette,
                        false,
                        input.pos_secs,
                        reveal_at,
                        *gone,
                        eff_alpha,
                    );
                }
            } else if template == EditTemplate::Editorial
                && *is_cur
                && let Some(line) = input.lines.get(e.idx)
            {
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
