mod sprite_cache;
mod typed;

use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::{clamp01, ease_out_back, ease_out_cubic, held_fx_with_style, lerp};
use kr_core::config::{AnimationStyle, ColorMode, Config, DisplayMode, Position};
use kr_core::lyrics::model::Line;
use kr_core::stage::{EntryTransform, Stage, StageEntry, typed_times, word_fill};
use tiny_skia::{Pixmap, Point};

use super::helpers::{
    MAX_LYRIC_ROWS, place_ruby, row_has_romaji, wrap_translation, wrap_words_capped,
};
use super::interlude::draw_interlude;
use super::sprite::{apply_horizontal_feather, blit_sprite, blit_sprite_shimmer, entry_matrix};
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
        let base_transform = entry_matrix(origin, tr, pl.rect.w, cfg.tilt_strength);

        if line.text.is_empty() {
            if is_current {
                let interlude_cols =
                    if cfg.color == ColorMode::White || cfg.color == ColorMode::Custom {
                        cols
                    } else {
                        flow_palette(album_palette, false, true)
                    };
                draw_interlude(
                    pixmap,
                    base_transform,
                    cfg.interlude_style,
                    pl.align,
                    lines,
                    entry.idx,
                    line,
                    interlude_cols,
                    now_secs,
                    pos_secs,
                    stage.track_duration_secs,
                    stage.beat_pulse(now_secs),
                    s,
                    eff_alpha,
                );
            }
            return;
        }

        let base_main_px = (34.0 * s).max(11.0);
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

        let tr_px = (main_px * cfg.translation.scale).max(8.0);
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
        let custom_mode = cfg.color == ColorMode::Custom;
        let is_chorus = pl.chorus || line.chorus;
        let is_drop = line.title_drop;
        let effective_palette = if white_mode || custom_mode {
            album_palette
        } else {
            flow_palette(album_palette, is_chorus || is_drop, false)
        };
        let custom_rgb = [cfg.text_color.r, cfg.text_color.g, cfg.text_color.b];
        let gc = if custom_mode {
            custom_rgb
        } else if is_chorus || is_drop {
            glow_color(
                mix_rgb(effective_palette[0], effective_palette[1], 0.35),
                white_mode,
            )
        } else {
            glow_color(effective_palette[0], white_mode)
        };
        let base_glow = if white_mode || custom_mode {
            0.85
        } else if is_drop {
            1.28
        } else if is_chorus {
            1.14
        } else {
            1.0
        };
        self.raster_scale = tr.mul.clamp(0.75, 3.0);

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
                let grad = (!plain && !white_mode && !custom_mode).then_some((
                    effective_palette,
                    x0,
                    row.row_w.max(1.0),
                ));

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
                    let mut glow = base_glow * (1.0 + 1.4 * hfx.glow_k)
                        + if is_drop {
                            0.38
                        } else if is_chorus {
                            0.30
                        } else {
                            0.0
                        };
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
                    } else if custom_mode {
                        custom_rgb
                    } else if white_mode {
                        WHITE_PALETTE[0]
                    } else {
                        effective_palette[0]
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
                                        let mut masked = (*lit_sp.pixmap).clone();
                                        apply_horizontal_feather(
                                            &mut masked,
                                            local_cut - feather * 0.3,
                                            local_cut + feather * 0.7,
                                        );
                                        let tmp = CachedSprite {
                                            pixmap: std::sync::Arc::new(masked),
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
}

fn flow_palette(base: [[u8; 3]; 3], is_chorus: bool, is_interlude: bool) -> [[u8; 3]; 3] {
    if is_interlude {
        [
            mix_rgb(base[1], base[2], 0.45),
            mix_rgb(base[2], base[0], 0.35),
            mix_rgb(base[0], base[1], 0.30),
        ]
    } else if is_chorus {
        [
            mix_rgb(base[0], base[1], 0.38),
            mix_rgb(base[1], base[2], 0.42),
            mix_rgb(base[2], base[0], 0.28),
        ]
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_palette_distinguishes_verse_chorus_and_interlude() {
        let base = [[220, 80, 90], [60, 180, 240], [250, 220, 120]];
        assert_eq!(flow_palette(base, false, false), base);
        let chorus = flow_palette(base, true, false);
        let interlude = flow_palette(base, false, true);
        assert_ne!(chorus, base);
        assert_ne!(interlude, base);
        assert_ne!(chorus, interlude);
    }
}
