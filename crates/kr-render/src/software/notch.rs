use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping, Weight};
use kr_core::config::Config;
use kr_core::notch::waveform_levels;
use tiny_skia::{
    FillRule, FilterQuality, LinearGradient, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, Point,
    SpreadMode, Stroke, Transform,
};

use crate::cover::{ART_SIZE, FROST_SIZE};
use crate::{LayerFrame, NotchInput};

use super::raster::{
    build_notch_path, fmt_time, rgba_to_bgra_in_place, round_rect_path,
    stamp_buffer_single_line_clipped, stamp_buffer_single_line_clipped_fade,
};
use super::{NotchBgCacheKey, SoftwareRenderer};

impl SoftwareRenderer {
    pub(crate) fn render_notch(
        &mut self,
        cfg: &Config,
        notch: &NotchInput<'_>,
        position_secs: f64,
        duration_secs: f64,
        playing: bool,
        beat_pulse: f32,
    ) -> LayerFrame {
        let s = cfg.card.scale * self.scale_factor;
        let frame = notch.frame;
        let ear_pad = frame.ear.ceil() as i32 + 4;
        let full_w = (self.screen_w as f32).min(350.0 * s).max(220.0 * s);
        let target_w = full_w.max(frame.width);
        let target_h = (108.0 * s).max(frame.height);
        let win_w = (target_w.ceil() as i32 + ear_pad * 2).max(16) as u32;
        let win_h = (target_h.ceil() as i32 + 6).max(16) as u32;
        let win_x = (self.screen_w as i32 - win_w as i32) / 2;

        let card_opacity = cfg.card.opacity.clamp(0.35, 1.0);
        let ca = frame.content_opacity.clamp(0.0, 1.0);
        let t_left = (win_w as f32 - target_w) * 0.5;
        let pad_x = 18.0 * s;
        let cov_size = 52.0 * s;
        let cov_x = t_left + pad_x;
        let cov_y = 14.0 * s;
        let cov_r = 11.0 * s;
        let bar_w = (2.6 * s).max(2.0);
        let gap = 3.2 * s;
        let total_ww = 5.0 * bar_w + 4.0 * gap;
        let wave_x0 = t_left + target_w - pad_x - total_ww;
        let text_x = cov_x + cov_size + 13.0 * s;
        let text_w = (wave_x0 - 10.0 * s - text_x).max(40.0);
        let s_key = (s * 100.0).round() as u32;

        let bg_key = NotchBgCacheKey {
            win_w,
            win_h,
            fw_x10: (frame.width * 10.0).round() as u32,
            fh_x10: (frame.height * 10.0).round() as u32,
            rad_x10: (frame.radius * 10.0).round() as u32,
            ear_x10: (frame.ear * 10.0).round() as u32,
            ca_x100: (ca * 100.0).round() as u32,
            blur: cfg.card.blur,
            blur_radius: cfg.card.blur_radius,
            card_op_x100: (card_opacity * 100.0).round() as u32,
            frost_x100: (cfg.card.frost.clamp(0.0, 0.4) * 100.0).round() as u32,
            s_x100: s_key,
            cover_rev: self.cover_rev,
            title: notch.title.to_owned(),
            artist: notch.artist.to_owned(),
        };

        if self.cached_notch_bg_key.as_ref() != Some(&bg_key) || self.cached_notch_bg.is_none() {
            let mut bg = Pixmap::new(win_w, win_h).expect("valid notch pixmap size");
            let local_x = (win_w as f32 - frame.width) * 0.5;
            let notch_path = build_notch_path(
                local_x,
                0.0,
                frame.width,
                frame.height,
                frame.radius,
                frame.ear,
            );
            let mut clip_opt: Option<Mask> = None;

            if let Some(ref path) = notch_path {
                let mut clip_mask = Mask::new(win_w, win_h).expect("valid notch mask");
                clip_mask.fill_path(path, FillRule::Winding, true, Transform::identity());

                // 1. Backdrop (solid black or frosted glass cover tint).
                let mut paint = Paint {
                    anti_alias: true,
                    ..Default::default()
                };
                if cfg.card.blur {
                    paint.set_color_rgba8(10, 10, 14, (255.0 * card_opacity).round() as u8);
                    bg.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);

                    if let Some(ref frosted) = self.frosted_pixmap {
                        let side = (frame.width + 28.0 * s).max(frame.height + 12.0 * s);
                        let sx = side / FROST_SIZE as f32;
                        let tx = win_w as f32 * 0.5 - side * 0.5;
                        let ty = frame.height * 0.5 - side * 0.5;
                        let pp = PixmapPaint {
                            opacity: (0.58 * card_opacity).clamp(0.0, 1.0),
                            quality: FilterQuality::Bilinear,
                            ..Default::default()
                        };
                        bg.draw_pixmap(
                            0,
                            0,
                            frosted.as_ref(),
                            &pp,
                            Transform::from_scale(sx, sx).post_translate(tx, ty),
                            Some(&clip_mask),
                        );
                    } else {
                        let ac_r = (self.accent_rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                        let ac_g = (self.accent_rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                        let ac_b = (self.accent_rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                        if let Some(shader) = LinearGradient::new(
                            Point::from_xy(local_x, 0.0),
                            Point::from_xy(local_x + frame.width, frame.height),
                            vec![
                                tiny_skia::GradientStop::new(
                                    0.0,
                                    tiny_skia::Color::from_rgba8(
                                        ac_r,
                                        ac_g,
                                        ac_b,
                                        (92.0 * card_opacity) as u8,
                                    ),
                                ),
                                tiny_skia::GradientStop::new(
                                    1.0,
                                    tiny_skia::Color::from_rgba8(
                                        ac_r,
                                        ac_g,
                                        ac_b,
                                        (26.0 * card_opacity) as u8,
                                    ),
                                ),
                            ],
                            SpreadMode::Pad,
                            Transform::identity(),
                        ) {
                            paint.shader = shader;
                            bg.fill_rect(
                                tiny_skia::Rect::from_xywh(0.0, 0.0, win_w as f32, win_h as f32)
                                    .unwrap(),
                                &paint,
                                Transform::identity(),
                                Some(&clip_mask),
                            );
                        }
                    }

                    let frost = cfg.card.frost.clamp(0.0, 0.4);
                    if frost > 0.005
                        && let Some(shader) = LinearGradient::new(
                            Point::from_xy(0.0, 0.0),
                            Point::from_xy(0.0, frame.height.max(1.0)),
                            vec![
                                tiny_skia::GradientStop::new(
                                    0.0,
                                    tiny_skia::Color::from_rgba8(
                                        255,
                                        255,
                                        255,
                                        (255.0 * frost) as u8,
                                    ),
                                ),
                                tiny_skia::GradientStop::new(
                                    0.55,
                                    tiny_skia::Color::from_rgba8(
                                        255,
                                        255,
                                        255,
                                        (255.0 * frost * 0.42) as u8,
                                    ),
                                ),
                                tiny_skia::GradientStop::new(
                                    1.0,
                                    tiny_skia::Color::from_rgba8(
                                        255,
                                        255,
                                        255,
                                        (255.0 * frost * 0.18) as u8,
                                    ),
                                ),
                            ],
                            SpreadMode::Pad,
                            Transform::identity(),
                        )
                    {
                        let sp = Paint {
                            shader,
                            ..Default::default()
                        };
                        bg.fill_rect(
                            tiny_skia::Rect::from_xywh(0.0, 0.0, win_w as f32, win_h as f32)
                                .unwrap(),
                            &sp,
                            Transform::identity(),
                            Some(&clip_mask),
                        );
                    }
                } else {
                    paint.set_color_rgba8(0, 0, 0, (255.0 * card_opacity).round() as u8);
                    bg.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
                }

                // 2. Static interior (cover art + title + artist).
                if ca > 0.02 {
                    if let Some(sh) = round_rect_path(
                        cov_x - 2.0 * s,
                        cov_y + 2.0 * s,
                        cov_size + 4.0 * s,
                        cov_size + 2.0 * s,
                        cov_r + 1.5 * s,
                    ) {
                        let mut sp = Paint {
                            anti_alias: true,
                            ..Default::default()
                        };
                        sp.set_color_rgba8(0, 0, 0, (64.0 * ca) as u8);
                        bg.fill_path(
                            &sh,
                            &sp,
                            FillRule::Winding,
                            Transform::identity(),
                            Some(&clip_mask),
                        );
                    }

                    if let Some(cp) = round_rect_path(cov_x, cov_y, cov_size, cov_size, cov_r) {
                        let mut cm = Mask::new(win_w, win_h).expect("valid cover mask");
                        cm.fill_path(&cp, FillRule::Winding, true, Transform::identity());
                        cm.intersect_path(path, FillRule::Winding, true, Transform::identity());
                        if let Some(ref art) = self.cover_pixmap {
                            let scale_art = cov_size / ART_SIZE as f32;
                            let pp = PixmapPaint {
                                opacity: ca,
                                quality: FilterQuality::Bilinear,
                                ..Default::default()
                            };
                            bg.draw_pixmap(
                                0,
                                0,
                                art.as_ref(),
                                &pp,
                                Transform::from_scale(scale_art, scale_art)
                                    .post_translate(cov_x, cov_y),
                                Some(&cm),
                            );
                        } else {
                            let mut vp = Paint::default();
                            vp.set_color_rgba8(28, 28, 36, (255.0 * ca) as u8);
                            bg.fill_path(
                                &cp,
                                &vp,
                                FillRule::Winding,
                                Transform::identity(),
                                Some(&clip_mask),
                            );
                            let mut rp = Paint {
                                anti_alias: true,
                                ..Default::default()
                            };
                            let stroke = Stroke {
                                width: (0.9 * s).max(0.8),
                                ..Default::default()
                            };
                            for frac in [0.40_f32, 0.31, 0.22] {
                                let rad = cov_size * frac;
                                let mut pb = PathBuilder::new();
                                pb.push_circle(cov_x + cov_size * 0.5, cov_y + cov_size * 0.5, rad);
                                if let Some(ring) = pb.finish() {
                                    rp.set_color_rgba8(255, 255, 255, (24.0 * ca) as u8);
                                    bg.stroke_path(
                                        &ring,
                                        &rp,
                                        &stroke,
                                        Transform::identity(),
                                        Some(&cm),
                                    );
                                }
                            }
                            // Minimal musical note icon inside the vinyl sleeve fallback.
                            let ncx = cov_x + cov_size * 0.5;
                            let ncy = cov_y + cov_size * 0.5;
                            let mut nstroke = PathBuilder::new();
                            let stem_x = ncx + 3.5 * s;
                            nstroke.move_to(stem_x, ncy - 9.5 * s);
                            nstroke.line_to(stem_x, ncy + 6.5 * s);
                            nstroke.move_to(stem_x, ncy - 9.5 * s);
                            nstroke.line_to(stem_x + 7.5 * s, ncy - 6.0 * s);
                            if let Some(np) = nstroke.finish() {
                                let mut npen = Paint {
                                    anti_alias: true,
                                    ..Default::default()
                                };
                                npen.set_color_rgba8(255, 255, 255, (215.0 * ca) as u8);
                                bg.stroke_path(
                                    &np,
                                    &npen,
                                    &Stroke {
                                        width: (2.0 * s).max(1.6),
                                        line_cap: tiny_skia::LineCap::Round,
                                        line_join: tiny_skia::LineJoin::Round,
                                        ..Default::default()
                                    },
                                    Transform::identity(),
                                    Some(&cm),
                                );
                            }
                            let mut head = PathBuilder::new();
                            head.push_circle(ncx - 1.2 * s, ncy + 6.8 * s, 4.4 * s);
                            if let Some(hp) = head.finish() {
                                let mut hpaint = Paint {
                                    anti_alias: true,
                                    ..Default::default()
                                };
                                hpaint.set_color_rgba8(255, 255, 255, (225.0 * ca) as u8);
                                bg.fill_path(
                                    &hp,
                                    &hpaint,
                                    FillRule::Winding,
                                    Transform::identity(),
                                    Some(&cm),
                                );
                            }
                        }
                        let mut rim_p = Paint {
                            anti_alias: true,
                            ..Default::default()
                        };
                        rim_p.set_color_rgba8(255, 255, 255, (38.0 * ca) as u8);
                        bg.stroke_path(
                            &cp,
                            &rim_p,
                            &Stroke {
                                width: (1.0 * s).max(0.8),
                                ..Default::default()
                            },
                            Transform::identity(),
                            Some(&clip_mask),
                        );
                    }

                    let meta_key = (notch.title.to_owned(), notch.artist.to_owned(), s_key);
                    if self.cached_notch_key != meta_key {
                        let ui_family = Family::Name("Segoe UI Variable Display");
                        let title_px = (16.0 * s).max(11.0);
                        let artist_px = (13.0 * s).max(10.0);

                        let mut tb = Buffer::new(
                            &mut self.font_system,
                            Metrics::new(title_px, title_px * 1.25),
                        );
                        tb.set_size(Some(text_w), None);
                        tb.set_text(
                            notch.title,
                            &Attrs::new().family(ui_family).weight(Weight::SEMIBOLD),
                            Shaping::Advanced,
                            None,
                        );
                        tb.shape_until_scroll(&mut self.font_system, false);

                        let mut ab = Buffer::new(
                            &mut self.font_system,
                            Metrics::new(artist_px, artist_px * 1.25),
                        );
                        ab.set_size(Some(text_w), None);
                        ab.set_text(
                            notch.artist,
                            &Attrs::new().family(ui_family).weight(Weight::NORMAL),
                            Shaping::Advanced,
                            None,
                        );
                        ab.shape_until_scroll(&mut self.font_system, false);

                        self.notch_title_buf = Some(tb);
                        self.notch_artist_buf = Some(ab);
                        self.cached_notch_key = meta_key;
                    }

                    let pdata = bg.data_mut();
                    if let Some(ref tb) = self.notch_title_buf {
                        let title_w = tb.layout_runs().map(|r| r.line_w).fold(0.0_f32, f32::max);
                        let fade_w = if title_w > text_w { 28.0 * s } else { 0.0 };
                        stamp_buffer_single_line_clipped_fade(
                            &mut self.font_system,
                            &mut self.swash_cache,
                            tb,
                            text_x.round() as i32,
                            (cov_y + 6.0 * s).round() as i32,
                            (text_x + text_w).round() as i32,
                            fade_w,
                            win_w as usize,
                            win_h as usize,
                            [255, 255, 255],
                            0.96 * ca,
                            pdata,
                        );
                    }
                    if let Some(ref ab) = self.notch_artist_buf {
                        stamp_buffer_single_line_clipped(
                            &mut self.font_system,
                            &mut self.swash_cache,
                            ab,
                            text_x.round() as i32,
                            (cov_y + 28.0 * s).round() as i32,
                            (text_x + text_w).round() as i32,
                            win_w as usize,
                            win_h as usize,
                            [152, 152, 157],
                            ca,
                            pdata,
                        );
                    }
                }

                // 3. Hairline specular border on frosted notch.
                if cfg.card.blur {
                    let mut bp = Paint {
                        anti_alias: true,
                        ..Default::default()
                    };
                    bp.set_color_rgba8(255, 255, 255, 36);
                    bg.stroke_path(
                        path,
                        &bp,
                        &Stroke {
                            width: (1.0 * s).max(0.9),
                            ..Default::default()
                        },
                        Transform::identity(),
                        None,
                    );
                }
                clip_opt = Some(clip_mask);
            }

            self.cached_notch_bg = Some(bg);
            self.cached_notch_clip = clip_opt;
            self.cached_notch_bg_key = Some(bg_key);
        }

        let mut pixmap = self
            .cached_notch_bg
            .as_ref()
            .expect("cached notch bg populated")
            .clone();

        if ca > 0.02
            && let Some(ref clip_mask) = self.cached_notch_clip
        {
            // Dynamic 5-bar mini waveform.
            let wave_cy = cov_y + cov_size * 0.5;
            let levels = waveform_levels(notch.now_secs, playing, beat_pulse);
            let mut wp = Paint {
                anti_alias: true,
                ..Default::default()
            };
            wp.set_color_rgba8(
                255,
                255,
                255,
                ((if playing { 232.0 } else { 130.0 }) * ca) as u8,
            );
            for (i, amp) in levels.into_iter().enumerate() {
                let h = (18.0 * s * amp).max(bar_w);
                let bx = wave_x0 + i as f32 * (bar_w + gap);
                if let Some(bp) = round_rect_path(bx, wave_cy - h * 0.5, bar_w, h, bar_w * 0.5) {
                    pixmap.fill_path(
                        &bp,
                        &wp,
                        FillRule::Winding,
                        Transform::identity(),
                        Some(clip_mask),
                    );
                }
            }

            // Dynamic progress bar track + fill.
            let prog_y = target_h - 20.0 * s;
            let time_slot = 36.0 * s;
            let bar_left = t_left + pad_x + time_slot + 8.0 * s;
            let bar_right = t_left + target_w - pad_x - time_slot - 8.0 * s;
            let bar_w_full = (bar_right - bar_left).max(30.0);
            let bar_h = (5.5 * s).max(4.0);
            if let Some(tr) = round_rect_path(
                bar_left,
                prog_y - bar_h * 0.5,
                bar_w_full,
                bar_h,
                bar_h * 0.5,
            ) {
                let mut tp = Paint {
                    anti_alias: true,
                    ..Default::default()
                };
                tp.set_color_rgba8(56, 56, 58, (255.0 * ca) as u8);
                pixmap.fill_path(
                    &tr,
                    &tp,
                    FillRule::Winding,
                    Transform::identity(),
                    Some(clip_mask),
                );
            }
            let frac = if duration_secs > 0.0 {
                (position_secs / duration_secs).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            if frac > 0.005 {
                let fw = (bar_w_full * frac).max(bar_h);
                if let Some(fp) =
                    round_rect_path(bar_left, prog_y - bar_h * 0.5, fw, bar_h, bar_h * 0.5)
                {
                    let mut fpaint = Paint {
                        anti_alias: true,
                        ..Default::default()
                    };
                    fpaint.set_color_rgba8(174, 174, 178, (255.0 * ca) as u8);
                    pixmap.fill_path(
                        &fp,
                        &fpaint,
                        FillRule::Winding,
                        Transform::identity(),
                        Some(clip_mask),
                    );
                }
            }

            // Dynamic elapsed/total time labels (re-shaped only once per second).
            let pos_i = if duration_secs > 0.0 {
                position_secs.clamp(0.0, duration_secs).floor() as i64
            } else {
                position_secs.max(0.0).floor() as i64
            };
            let dur_i = if duration_secs > 0.0 {
                duration_secs.floor() as i64
            } else {
                -1
            };
            if self.notch_time_key != (pos_i, dur_i, s_key) {
                let time_px = (11.5 * s).max(9.0);
                let attrs = Attrs::new()
                    .family(Family::Name("Segoe UI Variable Text"))
                    .weight(Weight::MEDIUM);
                let mut eb =
                    Buffer::new(&mut self.font_system, Metrics::new(time_px, time_px * 1.25));
                eb.set_size(None, None);
                eb.set_text(&fmt_time(pos_i), &attrs, Shaping::Basic, None);
                eb.shape_until_scroll(&mut self.font_system, false);

                let mut totb =
                    Buffer::new(&mut self.font_system, Metrics::new(time_px, time_px * 1.25));
                totb.set_size(None, None);
                let total_text = if dur_i >= 0 {
                    fmt_time(dur_i)
                } else {
                    "--:--".to_owned()
                };
                totb.set_text(&total_text, &attrs, Shaping::Basic, None);
                totb.shape_until_scroll(&mut self.font_system, false);

                self.notch_elapsed_buf = Some(eb);
                self.notch_total_buf = Some(totb);
                self.notch_time_key = (pos_i, dur_i, s_key);
            }

            let pdata = pixmap.data_mut();
            let time_y = (prog_y - (11.5 * s).max(9.0) * 0.62).round() as i32;
            if let Some(ref eb) = self.notch_elapsed_buf {
                stamp_buffer_single_line_clipped(
                    &mut self.font_system,
                    &mut self.swash_cache,
                    eb,
                    (t_left + pad_x).round() as i32,
                    time_y,
                    win_w as i32,
                    win_w as usize,
                    win_h as usize,
                    [142, 142, 147],
                    ca,
                    pdata,
                );
            }
            if let Some(ref totb) = self.notch_total_buf {
                let tw = totb.layout_runs().map(|r| r.line_w).fold(0.0_f32, f32::max);
                stamp_buffer_single_line_clipped(
                    &mut self.font_system,
                    &mut self.swash_cache,
                    totb,
                    (t_left + target_w - pad_x - tw).round() as i32,
                    time_y,
                    win_w as i32,
                    win_w as usize,
                    win_h as usize,
                    [142, 142, 147],
                    ca,
                    pdata,
                );
            }
        }

        // Convert tiny-skia premultiplied RGBA -> Win32 premultiplied BGRA in place.
        let mut bgra = pixmap.take();
        rgba_to_bgra_in_place(&mut bgra);
        LayerFrame {
            x: win_x,
            y: 0,
            width: win_w,
            height: win_h,
            bgra_premul: bgra,
            global_alpha: (frame.opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
        }
    }
}
