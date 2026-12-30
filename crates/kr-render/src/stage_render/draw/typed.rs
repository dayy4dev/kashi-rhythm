use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::animation::{clamp01, ease_out_back, ease_out_cubic, lerp};
use kr_core::config::{ColorMode, Config, Position};
use kr_core::lyrics::model::Line;
use kr_core::stage::{FlashState, Placement, typed_times};
use tiny_skia::{FillRule, Paint, Pixmap, Transform};

use super::super::helpers::{place_ruby, prefix_chars, round_rect_path};
use super::super::sprite::blit_sprite;
use super::{LayoutRow, StageRenderer};
use crate::colors::glow_color;

impl StageRenderer {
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
        let glow = base_glow
            + if line.title_drop {
                0.38
            } else if pl.chorus || line.chorus {
                0.30
            } else {
                0.0
            };
        let mut cursor: Option<(f32, f32)> = None;
        let mut last_end = (0.0_f32, 0.0_f32);
        let mut row_top = 0.0_f32;
        let ruby_on = cfg.romaji.enabled && !line.romaji_spans.is_empty();

        let main_w = if cfg.font_bold {
            Weight::BLACK
        } else {
            Weight::NORMAL
        };
        let rom_w = if cfg.romaji.bold {
            Weight::SEMIBOLD
        } else {
            Weight::NORMAL
        };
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
                    main_w,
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
                let sub_w =
                    Self::measure_text_width(font_system, sub, &cfg.font, main_px, main_w, false);
                cursor = Some((wx + sub_w, base_y));
            }
            if ruby_on {
                let items = place_ruby(font_system, row, x0, main_px, ruby_px, cfg, s, line);
                let ry = base_y + main_px * 0.14 + cfg.romaji.gap as f32 * s + ruby_px * 0.85;
                let r_rgb = [cfg.romaji.color.r, cfg.romaji.color.g, cfg.romaji.color.b];
                for (reading, rx, _rw, _wi, seg_start) in items {
                    if seg_start < times.len() && times[seg_start] <= pos_secs {
                        let r_out = (
                            cfg.romaji.outline,
                            cfg.romaji.outline_width,
                            [
                                cfg.romaji.outline_color.r,
                                cfg.romaji.outline_color.g,
                                cfg.romaji.outline_color.b,
                            ],
                        );
                        let rsp = self.get_or_build_sub_sprite(
                            font_system,
                            swash_cache,
                            &reading,
                            &cfg.font,
                            ruby_px,
                            rom_w,
                            cfg.romaji.italic,
                            cfg,
                            s,
                            r_rgb,
                            gc,
                            cfg.romaji.shadow,
                            r_out,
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
            if cfg.font_bold {
                Weight::BLACK
            } else {
                Weight::NORMAL
            },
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
}
