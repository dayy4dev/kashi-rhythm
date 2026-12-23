use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::{clamp01, ease_out_back, ease_out_cubic, held_fx_with_style, lerp};
use kr_core::config::{AnimationStyle, ColorMode, Config, DisplayMode, Position};
use kr_core::lyrics::model::Line;
use kr_core::stage::{
    EntryTransform, FlashState, Placement, Stage, StageEntry, typed_times, word_fill,
};
use tiny_skia::{FillRule, Paint, Pixmap, Point, Transform};

use super::helpers::{
    MAX_LYRIC_ROWS, draw_dots, place_ruby, prefix_chars, rgb_arr_u32, rgb_u32, round_rect_path,
    row_has_romaji, wrap_translation, wrap_words_capped,
};
use super::sprite::{
    apply_horizontal_feather, blit_sprite, blit_sprite_shimmer, build_sprite, entry_matrix,
};
use super::{CachedSprite, LayoutRow, SPRITE_CACHE_CAP, SpriteKey, StageRenderer};
use crate::colors::{WHITE_PALETTE, glow_color, mix_rgb};

impl StageRenderer {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_entry(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        pixmap: &mut Pixmap,
        origin: (f32, f32),
        cfg: &Config,
        lines: &[Line],
        entry: &StageEntry,
        line: &Line,
        tr: EntryTransform,
        eff_alpha: f32,
        is_current: bool,
        s: f32,
        cols: [[u8; 3]; 3],
        album_palette: [[u8; 3]; 3],
        now_secs: f64,
        pos_secs: f64,
        stage: &mut Stage,
    ) {
        let pl = entry.place;
        let base_transform = entry_matrix(origin, tr, pl.rect.w);

        if line.text.is_empty() {
            if is_current {
                draw_dots(
                    pixmap,
                    base_transform,
                    pl.align,
                    cols,
                    now_secs,
                    stage.beat_pulse(now_secs),
                    s,
                    eff_alpha,
                );
            }
            return;
        }

        let base_main_px = (34.0 * s).max(14.0);
        let (rows, main_px) = wrap_words_capped(
            font_system,
            &line.text,
            &cfg.font,
            base_main_px,
            pl.maxw,
            MAX_LYRIC_ROWS,
        );
        let main_lh = main_px * 1.05;
        let ascent = main_px * 0.84;
        if rows.is_empty() {
            return;
        }
        let label_px = (14.0 * s).max(10.0);
        let label_h = if !line.singer.is_empty() {
            label_px * 1.15
        } else {
            0.0
        };
        let ruby_px = (main_px * cfg.romaji.scale).max(9.0);
        let ruby_on = cfg.romaji.enabled && !line.romaji_spans.is_empty();
        let ruby_h = if ruby_on {
            ruby_px * 1.1 + (cfg.romaji.gap as f32 * s).max(0.0)
        } else {
            0.0
        };
        let row_steps: Vec<f32> = rows
            .iter()
            .map(|r| {
                main_lh
                    + if ruby_on && row_has_romaji(r, &line.text, line) {
                        ruby_h
                    } else {
                        0.0
                    }
            })
            .collect();

        let tr_px = (main_px * cfg.translation.scale).max(9.0);
        let tr_gap = (cfg.translation.gap as f32 * s).max(0.0);
        let tr_texts = if is_current && cfg.translation.enabled && !line.translation.is_empty() {
            wrap_translation(
                font_system,
                &line.translation,
                &cfg.font,
                tr_px,
                cfg.translation.italic,
                pl.maxw,
            )
        } else {
            Vec::new()
        };
        let trans_h = if tr_texts.is_empty() {
            0.0
        } else {
            tr_gap + tr_px * 1.15 * tr_texts.len() as f32
        };

        let stack = Stage::stacked(cfg) && rows.len() > 1;
        let row_keys: Vec<Vec<(String, usize)>> = rows
            .iter()
            .map(|r| r.words.iter().map(|w| (w.text.clone(), w.cstart)).collect())
            .collect();
        let (hero_row, scales) = if stack {
            stage.row_scales(line, &row_keys)
        } else {
            (0, vec![1.0; rows.len()])
        };
        let rows_h: f32 = row_steps
            .iter()
            .zip(scales.iter())
            .map(|(st, sc)| st * sc)
            .sum();
        let total_h = rows_h + label_h + trans_h;
        let block_t = base_transform.pre_translate(0.0, -total_h * 0.5);

        let white_mode = cfg.color == ColorMode::White;
        let gc = glow_color(album_palette[0], white_mode);
        let base_glow = if white_mode { 0.85 } else { 1.0 };
        self.raster_scale = tr.mul.clamp(0.75, 3.0);

        // Optional uppercase singer label.
        if !line.singer.is_empty() {
            let lbl = line.singer.to_uppercase();
            let lw = Self::measure_text_width(
                font_system,
                &lbl,
                "Segoe UI Variable Text",
                label_px,
                Weight::BOLD,
                false,
            );
            let lx = match pl.align {
                Position::Left => 0.0,
                Position::Right => -lw,
                Position::Center => -lw * 0.5,
            };
            let sprite = self.get_or_build_sprite(
                font_system,
                swash_cache,
                &lbl,
                "Segoe UI Variable Text",
                label_px,
                Weight::BOLD,
                false,
                cfg,
                s,
                cols[0],
                gc,
                if is_current { 0.35 } else { 0.0 },
                true,
                None,
                false,
                white_mode,
            );
            blit_sprite(
                pixmap,
                &sprite,
                block_t.pre_translate(lx, label_px * 0.85),
                eff_alpha,
            );
        }

        let content_t = block_t.pre_translate(0.0, label_h);
        let timed = is_current && line.chars.is_some();
        let mut last_row_end = (0.0_f32, 0.0_f32);

        if is_current && cfg.mode == DisplayMode::Typewriter {
            last_row_end = self.draw_typed(
                font_system,
                swash_cache,
                pixmap,
                content_t,
                cfg,
                lines,
                entry.idx,
                line,
                &rows,
                &row_steps,
                ascent,
                main_px,
                ruby_px,
                pl,
                s,
                cols,
                gc,
                base_glow,
                white_mode,
                eff_alpha,
                now_secs,
                pos_secs,
            );
        } else {
            let mut row_top = 0.0_f32;
            for (r, row) in rows.iter().enumerate() {
                let x0 = match pl.align {
                    Position::Left => 0.0,
                    Position::Right => -row.row_w,
                    Position::Center => -row.row_w * 0.5,
                };
                let rs = scales[r];
                self.raster_scale = (tr.mul * rs).clamp(0.75, 3.0);
                let row_t = content_t.pre_translate(0.0, row_top).pre_scale(rs, rs);
                let plain = stack && r != hero_row;
                let grad =
                    (!plain && !white_mode).then_some((album_palette, x0, row.row_w.max(1.0)));

                // Collect karaoke wipe info for this row when active.
                let mut karaoke_fill_x: Option<f32> = None;
                if is_current && cfg.style == AnimationStyle::Karaoke && timed {
                    for w in &row.words {
                        let wf = word_fill(line, w.cstart, w.text.chars().count(), pos_secs);
                        if wf > 0.0 {
                            karaoke_fill_x = Some(x0 + w.x + w.w * wf);
                        }
                    }
                }

                for w in &row.words {
                    let wx = x0 + w.x;
                    if !is_current {
                        let sp = self.get_or_build_sprite(
                            font_system,
                            swash_cache,
                            &w.text,
                            &cfg.font,
                            main_px,
                            Weight::BLACK,
                            false,
                            cfg,
                            s,
                            [255, 255, 255],
                            gc,
                            0.12,
                            true,
                            None,
                            false,
                            white_mode,
                        );
                        blit_sprite(
                            pixmap,
                            &sp,
                            row_t.pre_translate(wx, ascent),
                            eff_alpha * 0.92,
                        );
                        continue;
                    }

                    let hfx = if timed {
                        held_fx_with_style(line.word_meta_at(w.cstart), pos_secs, cfg.held_style)
                    } else {
                        Default::default()
                    };
                    let mut glow =
                        base_glow * (1.0 + 1.4 * hfx.glow_k) + if pl.chorus { 0.25 } else { 0.0 };
                    if plain {
                        glow *= 0.4;
                    } else if stack {
                        glow *= 1.25;
                    }

                    let cxw = wx + w.w * 0.5;
                    let cyw = ascent - ascent * 0.35;
                    let mut wt = row_t;
                    if hfx.scale != 1.0
                        || hfx.dx != 0.0
                        || hfx.dy != 0.0
                        || hfx.scale_x != 1.0
                        || hfx.rot_deg != 0.0
                    {
                        wt = wt
                            .pre_translate(cxw + hfx.dx, cyw + hfx.dy)
                            .pre_rotate(hfx.rot_deg)
                            .pre_scale(hfx.scale * hfx.scale_x, hfx.scale)
                            .pre_translate(-cxw, -cyw);
                    }

                    if cfg.particles
                        && hfx.glow_k > 0.15
                        && let Some(meta) = line.word_meta_at(w.cstart)
                        && pos_secs <= meta.end
                    {
                        let mut p0 = Point::from_xy(wx + w.w * 0.5, ascent * 0.5);
                        wt.map_point(&mut p0);
                        stage.spawn_particles(
                            p0.x + origin.0 - w.w * 0.4,
                            p0.y + origin.1 - ascent * 0.3,
                            w.w * 0.8,
                            ascent * 0.6,
                            hfx.glow_k,
                            s,
                        );
                    }

                    let plain_rgb = if plain {
                        [255, 255, 255]
                    } else if white_mode {
                        WHITE_PALETTE[0]
                    } else {
                        album_palette[0]
                    };
                    let word_grad = grad.map(|(pal, gx0, gw)| (pal, gx0 - wx, gw));

                    match cfg.style {
                        AnimationStyle::Kinetic => {
                            let start = if timed {
                                line.chars
                                    .as_ref()
                                    .and_then(|c| c.get(w.cstart))
                                    .map_or(line.time_secs, |ct| ct.start)
                            } else {
                                line.time_secs + w.word_index as f64 * 0.06
                            };
                            let k = clamp01(((pos_secs - start) / 0.3) as f32);
                            if k <= 0.0 {
                                continue;
                            }
                            let e = ease_out_back(k);
                            let rot0 = (((w.cstart * 37) % 25) as f32) - 12.0;
                            let sc_k = lerp(1.45, 1.0, e);
                            let kt = wt
                                .pre_translate(cxw, cyw)
                                .pre_rotate(rot0 * (1.0 - e))
                                .pre_scale(sc_k, sc_k)
                                .pre_translate(-cxw, -cyw + 22.0 * (1.0 - e));
                            let wa = eff_alpha * ease_out_cubic(clamp01(k * 1.7));
                            let sp = self.get_or_build_sprite(
                                font_system,
                                swash_cache,
                                &w.text,
                                &cfg.font,
                                main_px,
                                Weight::BLACK,
                                false,
                                cfg,
                                s,
                                plain_rgb,
                                gc,
                                glow,
                                true,
                                word_grad,
                                !plain && stack,
                                white_mode,
                            );
                            let blit_a = wa * if plain { 0.88 } else { 1.0 };
                            if hfx.shimmer >= 0.0 && !plain {
                                blit_sprite_shimmer(
                                    pixmap,
                                    &sp,
                                    kt.pre_translate(wx, ascent),
                                    blit_a,
                                    hfx.shimmer,
                                );
                            } else {
                                blit_sprite(pixmap, &sp, kt.pre_translate(wx, ascent), blit_a);
                            }
                        }
                        AnimationStyle::Simple => {
                            let sp = self.get_or_build_sprite(
                                font_system,
                                swash_cache,
                                &w.text,
                                &cfg.font,
                                main_px,
                                Weight::BLACK,
                                false,
                                cfg,
                                s,
                                plain_rgb,
                                gc,
                                glow,
                                true,
                                word_grad,
                                !plain && stack,
                                white_mode,
                            );
                            let blit_a = eff_alpha * if plain { 0.88 } else { 1.0 };
                            if hfx.shimmer >= 0.0 && !plain {
                                blit_sprite_shimmer(
                                    pixmap,
                                    &sp,
                                    wt.pre_translate(wx, ascent),
                                    blit_a,
                                    hfx.shimmer,
                                );
                            } else {
                                blit_sprite(pixmap, &sp, wt.pre_translate(wx, ascent), blit_a);
                            }
                        }
                        AnimationStyle::Karaoke => {
                            if !timed {
                                let sp = self.get_or_build_sprite(
                                    font_system,
                                    swash_cache,
                                    &w.text,
                                    &cfg.font,
                                    main_px,
                                    Weight::BLACK,
                                    false,
                                    cfg,
                                    s,
                                    plain_rgb,
                                    gc,
                                    glow,
                                    true,
                                    word_grad,
                                    !plain && stack,
                                    white_mode,
                                );
                                blit_sprite(pixmap, &sp, wt.pre_translate(wx, ascent), eff_alpha);
                            } else {
                                // Dim unsung base word.
                                let dim_sp = self.get_or_build_sprite(
                                    font_system,
                                    swash_cache,
                                    &w.text,
                                    &cfg.font,
                                    main_px,
                                    Weight::BLACK,
                                    false,
                                    cfg,
                                    s,
                                    [255, 255, 255],
                                    gc,
                                    0.0,
                                    true,
                                    None,
                                    false,
                                    white_mode,
                                );
                                blit_sprite(
                                    pixmap,
                                    &dim_sp,
                                    wt.pre_translate(wx, ascent),
                                    eff_alpha * 0.42,
                                );

                                // Feathered lit word wipe.
                                let wf =
                                    word_fill(line, w.cstart, w.text.chars().count(), pos_secs);
                                if wf > 0.0 {
                                    let lit_sp = self.get_or_build_sprite(
                                        font_system,
                                        swash_cache,
                                        &w.text,
                                        &cfg.font,
                                        main_px,
                                        Weight::BLACK,
                                        false,
                                        cfg,
                                        s,
                                        plain_rgb,
                                        gc,
                                        glow,
                                        false,
                                        word_grad,
                                        !plain && stack,
                                        white_mode,
                                    );
                                    if wf >= 0.995 {
                                        blit_sprite(
                                            pixmap,
                                            &lit_sp,
                                            wt.pre_translate(wx, ascent),
                                            eff_alpha,
                                        );
                                    } else {
                                        let fill_x = karaoke_fill_x.unwrap_or(wx + w.w * wf);
                                        let local_cut =
                                            (fill_x - wx) * lit_sp.raster_scale + lit_sp.pad;
                                        let feather =
                                            (main_px * lit_sp.raster_scale * 0.25).max(4.0);
                                        let mut masked = lit_sp.pixmap.clone();
                                        apply_horizontal_feather(
                                            &mut masked,
                                            local_cut - feather * 0.3,
                                            local_cut + feather * 0.7,
                                        );
                                        let tmp = CachedSprite {
                                            pixmap: masked,
                                            ..lit_sp
                                        };
                                        blit_sprite(
                                            pixmap,
                                            &tmp,
                                            wt.pre_translate(wx, ascent),
                                            eff_alpha,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }

                // Under-ruby romaji anchored below each Japanese span on this row.
                if is_current && ruby_on {
                    let items = place_ruby(font_system, row, x0, main_px, ruby_px, cfg, s, line);
                    let ry = ascent + main_px * 0.14 + cfg.romaji.gap as f32 * s + ruby_px * 0.85;
                    let r_rgb = [cfg.romaji.color.r, cfg.romaji.color.g, cfg.romaji.color.b];
                    let r_shadow = cfg.romaji.shadow;
                    for (reading, rx, _rw, word_i, seg_start) in items {
                        let a_mul = match cfg.style {
                            AnimationStyle::Kinetic => {
                                let st = if timed {
                                    line.chars
                                        .as_ref()
                                        .and_then(|c| c.get(seg_start))
                                        .map_or(line.time_secs + word_i as f64 * 0.06, |ct| {
                                            ct.start
                                        })
                                } else {
                                    line.time_secs + word_i as f64 * 0.06
                                };
                                let k = clamp01(((pos_secs - st) / 0.25) as f32);
                                if k <= 0.0 {
                                    continue;
                                }
                                ease_out_cubic(k)
                            }
                            AnimationStyle::Karaoke if timed => {
                                let started = line
                                    .chars
                                    .as_ref()
                                    .and_then(|c| c.get(seg_start))
                                    .is_some_and(|ct| ct.start <= pos_secs);
                                if started { 1.0 } else { 0.65 }
                            }
                            _ => 1.0,
                        };
                        let rsp = self.get_or_build_sprite(
                            font_system,
                            swash_cache,
                            &reading,
                            &cfg.font,
                            ruby_px,
                            Weight::SEMIBOLD,
                            cfg.romaji.italic,
                            cfg,
                            s,
                            r_rgb,
                            gc,
                            0.0,
                            r_shadow,
                            None,
                            false,
                            white_mode,
                        );
                        blit_sprite(
                            pixmap,
                            &rsp,
                            row_t.pre_translate(rx, ry),
                            eff_alpha * cfg.romaji.opacity * a_mul,
                        );
                    }
                }

                last_row_end = ((x0 + row.row_w) * rs, row_top + ascent * rs);
                row_top += row_steps[r] * rs;
            }
        }

        // Optional tilted adlib suffix `(...)`.
        self.raster_scale = tr.mul.clamp(0.75, 3.0);
        if is_current && !line.adlib.is_empty() {
            let mut ad_t = line.adlib_time_secs.unwrap_or(line.time_secs);
            if cfg.mode == DisplayMode::Typewriter
                && let Some(&last_t) = typed_times(lines, entry.idx).last()
            {
                ad_t = ad_t.max(last_t);
            }
            let k = if timed || cfg.mode == DisplayMode::Typewriter {
                clamp01(((pos_secs - ad_t) / 0.3) as f32)
            } else {
                1.0
            };
            if k > 0.0 {
                let af_px = (main_px * 0.6).max(9.0);
                let ox = last_row_end.0 + 12.0 * s;
                let oy = last_row_end.1 - main_lh * 0.45;
                let ad_text = format!("({})", line.adlib);
                let ad_rgb = mix_rgb(cols[2], [255, 255, 255], 0.45);
                let asp = self.get_or_build_sprite(
                    font_system,
                    swash_cache,
                    &ad_text,
                    &cfg.font,
                    af_px,
                    Weight::SEMIBOLD,
                    true,
                    cfg,
                    s,
                    ad_rgb,
                    gc,
                    0.5,
                    true,
                    None,
                    false,
                    white_mode,
                );
                let mut right_pt = Point::from_xy(ox + asp.text_w, oy);
                content_t.map_point(&mut right_pt);
                let margin = 16.0 * s;
                let max_x = pixmap.width() as f32 - margin;
                let wrap_below = right_pt.x > max_x;
                let (draw_x, draw_y, tilt_deg) = if wrap_below {
                    let wy = last_row_end.1 + af_px * 0.55;
                    let wx = match pl.align {
                        Position::Left => 0.0,
                        Position::Right => -asp.text_w,
                        Position::Center => -asp.text_w * 0.5,
                    };
                    (wx, wy, 0.0)
                } else {
                    (ox, oy, -6.0)
                };
                let mut at = content_t
                    .pre_translate(draw_x, draw_y)
                    .pre_rotate(tilt_deg)
                    .pre_translate(0.0, -8.0 * (1.0 - ease_out_cubic(k)));
                // Keep wrapped ad-libs clamped inside the visible pixmap horizontally.
                let mut p_left = Point::from_xy(0.0, 0.0);
                let mut p_right = Point::from_xy(asp.text_w, 0.0);
                at.map_point(&mut p_left);
                at.map_point(&mut p_right);
                if p_right.x > max_x {
                    at = at.post_translate(max_x - p_right.x, 0.0);
                } else if p_left.x < margin {
                    at = at.post_translate(margin - p_left.x, 0.0);
                }
                let ad_alpha = eff_alpha * 0.92 * ease_out_cubic(k);
                blit_sprite(pixmap, &asp, at, ad_alpha);

                if cfg.romaji.enabled && !line.adlib_romaji.is_empty() {
                    let ar_px = (ruby_px * 0.78).max(8.0);
                    let r_rgb = [cfg.romaji.color.r, cfg.romaji.color.g, cfg.romaji.color.b];
                    let ar_sp = self.get_or_build_sprite(
                        font_system,
                        swash_cache,
                        &line.adlib_romaji,
                        &cfg.font,
                        ar_px,
                        Weight::SEMIBOLD,
                        cfg.romaji.italic,
                        cfg,
                        s,
                        r_rgb,
                        gc,
                        0.0,
                        cfg.romaji.shadow,
                        None,
                        false,
                        white_mode,
                    );
                    let ar_x = (asp.text_w - ar_sp.text_w) * 0.5;
                    let ar_y = af_px * 0.35 + ar_px * 0.85 + (cfg.romaji.gap as f32 * s).max(0.0);
                    blit_sprite(
                        pixmap,
                        &ar_sp,
                        at.pre_translate(ar_x, ar_y),
                        ad_alpha * cfg.romaji.opacity,
                    );
                }
            }
        }

        // Translation rows below main + ruby.
        if !tr_texts.is_empty() {
            let tr_rgb = [
                cfg.translation.color.r,
                cfg.translation.color.g,
                cfg.translation.color.b,
            ];
            for (i, text) in tr_texts.iter().enumerate() {
                let tw = Self::measure_text_width(
                    font_system,
                    text,
                    &cfg.font,
                    tr_px,
                    Weight::SEMIBOLD,
                    cfg.translation.italic,
                );
                let tx = match pl.align {
                    Position::Left => 0.0,
                    Position::Right => -tw,
                    Position::Center => -tw * 0.5,
                };
                let ty = rows_h + tr_gap + tr_px * 0.85 + i as f32 * tr_px * 1.15;
                let tsp = self.get_or_build_sprite(
                    font_system,
                    swash_cache,
                    text,
                    &cfg.font,
                    tr_px,
                    Weight::SEMIBOLD,
                    cfg.translation.italic,
                    cfg,
                    s,
                    tr_rgb,
                    gc,
                    0.0,
                    cfg.translation.shadow,
                    None,
                    false,
                    white_mode,
                );
                blit_sprite(
                    pixmap,
                    &tsp,
                    content_t.pre_translate(tx, ty),
                    eff_alpha * cfg.translation.opacity,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_typed(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        pixmap: &mut Pixmap,
        content_t: Transform,
        cfg: &Config,
        lines: &[Line],
        idx: usize,
        line: &Line,
        rows: &[LayoutRow],
        row_steps: &[f32],
        ascent: f32,
        main_px: f32,
        ruby_px: f32,
        pl: Placement,
        s: f32,
        cols: [[u8; 3]; 3],
        gc: [u8; 3],
        base_glow: f32,
        white_mode: bool,
        eff_alpha: f32,
        now_secs: f64,
        pos_secs: f64,
    ) -> (f32, f32) {
        let times = typed_times(lines, idx);
        let glow = base_glow + if pl.chorus { 0.25 } else { 0.0 };
        let mut cursor: Option<(f32, f32)> = None;
        let mut last_end = (0.0_f32, 0.0_f32);
        let mut row_top = 0.0_f32;
        let ruby_on = cfg.romaji.enabled && !line.romaji_spans.is_empty();

        for (r, row) in rows.iter().enumerate() {
            let x0 = match pl.align {
                Position::Left => 0.0,
                Position::Right => -row.row_w,
                Position::Center => -row.row_w * 0.5,
            };
            let base_y = row_top + ascent;
            row_top += row_steps[r];
            if cursor.is_none() {
                cursor = Some((x0, base_y));
            }
            for w in &row.words {
                let wlen = w.text.chars().count();
                let vis = (w.cstart..(w.cstart + wlen).min(times.len()))
                    .filter(|&i| times[i] <= pos_secs)
                    .count();
                if vis == 0 {
                    continue;
                }
                let sub = prefix_chars(&w.text, vis);
                let grad = (!white_mode).then_some((cols, -w.x, row.row_w.max(1.0)));
                let sp = self.get_or_build_sprite(
                    font_system,
                    swash_cache,
                    sub,
                    &cfg.font,
                    main_px,
                    Weight::BLACK,
                    false,
                    cfg,
                    s,
                    cols[0],
                    gc,
                    glow,
                    true,
                    grad,
                    false,
                    white_mode,
                );
                let wx = x0 + w.x;
                blit_sprite(pixmap, &sp, content_t.pre_translate(wx, base_y), eff_alpha);
                let sub_w = Self::measure_text_width(
                    font_system,
                    sub,
                    &cfg.font,
                    main_px,
                    Weight::BLACK,
                    false,
                );
                cursor = Some((wx + sub_w, base_y));
            }
            if ruby_on {
                let items = place_ruby(font_system, row, x0, main_px, ruby_px, cfg, s, line);
                let ry = base_y + main_px * 0.14 + cfg.romaji.gap as f32 * s + ruby_px * 0.85;
                let r_rgb = [cfg.romaji.color.r, cfg.romaji.color.g, cfg.romaji.color.b];
                for (reading, rx, _rw, _wi, seg_start) in items {
                    if seg_start < times.len() && times[seg_start] <= pos_secs {
                        let rsp = self.get_or_build_sprite(
                            font_system,
                            swash_cache,
                            &reading,
                            &cfg.font,
                            ruby_px,
                            Weight::SEMIBOLD,
                            cfg.romaji.italic,
                            cfg,
                            s,
                            r_rgb,
                            gc,
                            0.0,
                            cfg.romaji.shadow,
                            None,
                            false,
                            white_mode,
                        );
                        blit_sprite(
                            pixmap,
                            &rsp,
                            content_t.pre_translate(rx, ry),
                            eff_alpha * cfg.romaji.opacity,
                        );
                    }
                }
            }
            last_end = (x0 + row.row_w, base_y);
        }

        let typing = times.last().is_some_and(|&lt| pos_secs < lt + 0.15);
        if let Some((cx, cy)) = cursor
            && (typing || ((now_secs * 2.4) as i64).rem_euclid(2) == 0)
        {
            let rx = cx + 4.0 * s;
            let ry = cy - ascent * 0.8;
            let rw = 4.0 * s;
            let rh = ascent * 0.95;
            for (grow, alpha) in [(7.0 * s, 40u8), (3.0 * s, 90u8)] {
                if let Some(p) =
                    round_rect_path(rx - grow, ry - grow * 0.5, rw + grow * 2.0, rh + grow, grow)
                {
                    let mut gp = Paint {
                        anti_alias: true,
                        ..Default::default()
                    };
                    gp.set_color_rgba8(gc[0], gc[1], gc[2], (alpha as f32 * eff_alpha) as u8);
                    pixmap.fill_path(&p, &gp, FillRule::Winding, content_t, None);
                }
            }
            if let Some(p) = round_rect_path(rx, ry, rw, rh, 1.5 * s) {
                let mut cp = Paint {
                    anti_alias: true,
                    ..Default::default()
                };
                cp.set_color_rgba8(
                    cols[0][0],
                    cols[0][1],
                    cols[0][2],
                    (255.0 * eff_alpha) as u8,
                );
                pixmap.fill_path(&p, &cp, FillRule::Winding, content_t, None);
            }
        }
        last_end
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_flash(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        pixmap: &mut Pixmap,
        origin: (f32, f32),
        cfg: &Config,
        flash: &FlashState,
        pos_secs: f64,
        overlay_alpha: f32,
        beat_pulse: f32,
        cols: [[u8; 3]; 3],
        album_palette: [[u8; 3]; 3],
    ) {
        if pos_secs < flash.start {
            return;
        }
        let k = clamp01(((pos_secs - flash.start) / 0.38) as f32);
        let out = clamp01(((flash.end - pos_secs) / 0.6) as f32);
        let a = ease_out_cubic(clamp01(k * 1.6)) * out;
        if a <= 0.004 {
            return;
        }
        let sc = lerp(1.4, 1.0, ease_out_back(k))
            * (1.0 + 0.02 * beat_pulse)
            * (1.0 + 0.05 * (1.0 - out));
        let white_mode = cfg.color == ColorMode::White;
        let gc = glow_color(album_palette[0], white_mode);
        self.raster_scale = 1.0;
        let draw_px = flash.font_px.clamp(12.0, 180.0);
        let sp = self.get_or_build_sprite(
            font_system,
            swash_cache,
            &flash.text,
            &cfg.font,
            draw_px,
            Weight::BLACK,
            false,
            cfg,
            cfg.scale,
            cols[0],
            gc,
            1.5,
            true,
            (!white_mode).then_some((album_palette, 0.0, flash.rect.w.max(1.0))),
            true,
            white_mode,
        );
        let scale_fix = flash.font_px / draw_px;
        let cx = flash.rect.center_x() - origin.0;
        let cy = flash.rect.center_y() - origin.1;
        let t = Transform::identity()
            .pre_translate(cx, cy)
            .pre_rotate(flash.rot_deg)
            .pre_scale(sc * scale_fix, sc * scale_fix)
            .pre_translate(-sp.text_w * 0.5, sp.ascent * 0.36);
        blit_sprite(pixmap, &sp, t, (overlay_alpha * a * 0.95).clamp(0.0, 1.0));
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn get_or_build_sprite(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        text: &str,
        font_name: &str,
        px_size: f32,
        weight: Weight,
        italic: bool,
        cfg: &Config,
        scale: f32,
        fill_rgb: [u8; 3],
        glow_rgb: [u8; 3],
        glow_mult: f32,
        shadow_enable: bool,
        grad: Option<([[u8; 3]; 3], f32, f32)>,
        is_hero: bool,
        white_mode: bool,
    ) -> CachedSprite {
        self.lru_clock = self.lru_clock.wrapping_add(1);
        let raster_scale = self.raster_scale.clamp(0.75, 3.0);
        let key = SpriteKey {
            text: text.to_owned(),
            font: font_name.to_owned(),
            px_size: px_size.round() as u32,
            weight: weight.0,
            italic,
            shadow_on: shadow_enable && cfg.shadow.enabled,
            shadow_op_x100: (cfg.shadow.opacity * 100.0).round() as u32,
            shadow_blur_x100: (cfg.shadow.blur * 100.0).round() as u32,
            shadow_dx: cfg.shadow.offset_x,
            shadow_dy: cfg.shadow.offset_y,
            shadow_col: rgb_u32(cfg.shadow.color),
            glow_on: glow_mult > 0.01 && cfg.glow.enabled,
            glow_int_x100: (cfg.glow.intensity * glow_mult * 100.0).round() as u32,
            outline_on: cfg.outline.enabled && cfg.outline.width >= 0.3,
            outline_w_x10: (cfg.outline.width * 10.0).round() as u32,
            outline_col: rgb_u32(cfg.outline.color),
            fill_key: rgb_arr_u32(fill_rgb),
            glow_col: rgb_arr_u32(glow_rgb),
            grad_a: grad.map_or(0, |(p, _, _)| rgb_arr_u32(p[0])),
            grad_b: grad.map_or(0, |(p, _, _)| rgb_arr_u32(p[1])),
            grad_c: grad.map_or(0, |(p, _, _)| rgb_arr_u32(p[2])),
            grad_x0_x10: grad.map_or(0, |(_, x0, _)| (x0 * 10.0).round() as i32),
            grad_w_x10: grad.map_or(0, |(_, _, gw)| (gw * 10.0).round() as i32),
            raster_scale_x100: (raster_scale * 100.0).round() as u32,
            white_mode,
            is_hero,
            use_gradient: grad.is_some(),
        };

        if let Some(hit) = self.sprites.get_mut(&key) {
            hit.last_used = self.lru_clock;
            return hit.clone();
        }

        let sp = build_sprite(
            font_system,
            swash_cache,
            text,
            font_name,
            px_size,
            raster_scale,
            weight,
            italic,
            cfg,
            scale,
            fill_rgb,
            glow_rgb,
            glow_mult,
            shadow_enable,
            grad,
            is_hero,
            white_mode,
            self.lru_clock,
        );
        if self.sprites.len() >= SPRITE_CACHE_CAP
            && let Some(oldest_key) = self
                .sprites
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone())
        {
            self.sprites.remove(&oldest_key);
        }
        self.sprites.insert(key, sp.clone());
        sp
    }
}
