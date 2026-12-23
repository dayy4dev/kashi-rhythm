mod notch;
mod raster;
mod screensaver;

use cosmic_text::{
    Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight,
};
use kr_core::config::{ColorMode, Config, Position, RgbColor};
use kr_core::lyrics::model::Line;
use tiny_skia::{Mask, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::colors::NEUTRAL_PALETTE;
use crate::cover::{ART_SIZE, DecodedCover, FROST_SIZE};
use crate::fonts::create_font_system;
use crate::stage_render::{StageRenderInput, StageRenderer};
use crate::{FrameInput, LayerFrame, NotchInput};

use raster::{
    box_blur_3pass, composite_premul_rgba, composite_tinted_mask, dilate_mask, find_span_anchor,
    prefix_chars, rgba_to_bgra_in_place, rgba_to_premul_pixmap, stamp_buffer,
    stamp_buffer_single_line_clipped,
};

const LYRICS_PAD_PX: i32 = 34;

#[derive(Debug, PartialEq, Eq)]
struct LyricsCacheKey {
    text: String,
    tr: String,
    font: String,
    scale_x100: u32,
    position: u8,
    color_mode: u8,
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
    romaji_on: bool,
    romaji_scale_x100: u32,
    romaji_gap: i32,
    romaji_op_x100: u32,
    romaji_italic: bool,
    romaji_shadow: bool,
    romaji_col: u32,
    tr_on: bool,
    tr_scale_x100: u32,
    tr_gap: i32,
    tr_op_x100: u32,
    tr_italic: bool,
    tr_shadow: bool,
    tr_col: u32,
    revealed_chars: Option<usize>,
    sung_chars: Option<usize>,
    accent_u32: u32,
    screen_w: u32,
    screen_h: u32,
}

fn color_u32(c: RgbColor) -> u32 {
    ((c.r as u32) << 16) | ((c.g as u32) << 8) | (c.b as u32)
}

fn accent_u32(rgb: [f32; 3]) -> u32 {
    let r = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u32;
    (r << 16) | (g << 8) | b
}

#[derive(Debug, PartialEq, Eq)]
struct NotchBgCacheKey {
    win_w: u32,
    win_h: u32,
    fw_x10: u32,
    fh_x10: u32,
    rad_x10: u32,
    ear_x10: u32,
    ca_x100: u32,
    blur: bool,
    blur_radius: i32,
    card_op_x100: u32,
    frost_x100: u32,
    s_x100: u32,
    cover_rev: u64,
    title: String,
    artist: String,
}

pub struct SoftwareOutputs {
    pub lyrics: Option<LayerFrame>,
    pub lyrics_dirty: bool,
    pub notch: Option<LayerFrame>,
}

pub struct SoftwareRenderer {
    screen_w: u32,
    screen_h: u32,
    scale_factor: f32,
    font_system: FontSystem,
    swash_cache: SwashCache,
    decoded_cover: Option<DecodedCover>,
    cover_pixmap: Option<Pixmap>,
    frosted_pixmap: Option<Pixmap>,
    cover_rev: u64,
    cached_blur_radius: i32,
    accent_rgb: [f32; 3],
    palette: [[u8; 3]; 3],
    stage_renderer: StageRenderer,
    cached_lyrics_key: Option<LyricsCacheKey>,
    cached_lyrics_base: Option<(i32, i32, u32, u32, Vec<u8>)>, // (x, base_y, w, h, bgra)
    cached_notch_bg_key: Option<NotchBgCacheKey>,
    cached_notch_bg: Option<Pixmap>,
    cached_notch_clip: Option<Mask>,
    cached_notch_key: (String, String, u32),
    notch_title_buf: Option<Buffer>,
    notch_artist_buf: Option<Buffer>,
    notch_time_key: (i64, i64, u32),
    notch_elapsed_buf: Option<Buffer>,
    notch_total_buf: Option<Buffer>,
    frame_count: u64,
}

impl SoftwareRenderer {
    pub fn new(width: u32, height: u32, scale_factor: f32) -> Self {
        Self {
            screen_w: width.max(1),
            screen_h: height.max(1),
            scale_factor,
            font_system: create_font_system(),
            swash_cache: SwashCache::new(),
            decoded_cover: None,
            cover_pixmap: None,
            frosted_pixmap: None,
            cover_rev: 0,
            cached_blur_radius: -1,
            accent_rgb: [0.45, 0.72, 1.0],
            palette: NEUTRAL_PALETTE,
            stage_renderer: StageRenderer::new(),
            cached_lyrics_key: None,
            cached_lyrics_base: None,
            cached_notch_bg_key: None,
            cached_notch_bg: None,
            cached_notch_clip: None,
            cached_notch_key: (String::new(), String::new(), 0),
            notch_title_buf: None,
            notch_artist_buf: None,
            notch_time_key: (-1, -1, 0),
            notch_elapsed_buf: None,
            notch_total_buf: None,
            frame_count: 0,
        }
    }

    pub fn backend_name(&self) -> &'static str {
        "Software (tiny-skia + cosmic-text)"
    }

    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    pub fn resize(&mut self, width: u32, height: u32, scale_factor: f32) {
        if width > 0 {
            self.screen_w = width;
        }
        if height > 0 {
            self.screen_h = height;
        }
        self.scale_factor = scale_factor;
        self.cached_lyrics_key = None;
        self.cached_notch_bg_key = None;
    }

    pub fn palette(&self) -> [[u8; 3]; 3] {
        self.palette
    }

    pub fn measure_block(
        &mut self,
        cfg: &Config,
        scale: f32,
        line: &Line,
        maxw: f32,
    ) -> (f32, f32) {
        StageRenderer::measure_block(&mut self.font_system, cfg, scale, line, maxw)
    }

    pub fn clear_stage_cache(&mut self) {
        self.stage_renderer.clear_cache();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_stage_lyrics(
        &mut self,
        cfg: &Config,
        lines: &[Line],
        stage: &mut kr_core::stage::Stage,
        now_secs: f64,
        pos_secs: f64,
        overlay_alpha: f32,
        card_rect: Option<kr_core::stage::RectF>,
    ) -> Option<LayerFrame> {
        let mut s_input = StageRenderInput {
            screen_w: self.screen_w,
            screen_h: self.screen_h,
            scale_factor: self.scale_factor,
            cfg,
            lines,
            stage,
            now_secs,
            pos_secs,
            overlay_alpha,
            palette: self.palette,
            card_rect,
        };
        let lyrics =
            self.stage_renderer
                .render(&mut self.font_system, &mut self.swash_cache, &mut s_input);
        self.frame_count += 1;
        lyrics
    }

    pub fn render_stage_notch(
        &mut self,
        cfg: &Config,
        notch: Option<&NotchInput<'_>>,
        position_secs: f64,
        duration_secs: f64,
        playing: bool,
        beat_pulse: f32,
    ) -> Option<LayerFrame> {
        if self.decoded_cover.is_some() && self.cached_blur_radius != cfg.card.blur_radius {
            if let Some(ref decoded) = self.decoded_cover {
                let frosted = decoded.frosted_rgba(cfg.card.blur_radius);
                self.frosted_pixmap = rgba_to_premul_pixmap(FROST_SIZE, FROST_SIZE, &frosted);
            }
            self.cached_blur_radius = cfg.card.blur_radius;
            self.cached_notch_bg_key = None;
        }
        notch.and_then(|n| {
            cfg.card.enabled.then(|| {
                self.render_notch(cfg, n, position_secs, duration_secs, playing, beat_pulse)
            })
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_stage(
        &mut self,
        cfg: &Config,
        lines: &[Line],
        stage: &mut kr_core::stage::Stage,
        now_secs: f64,
        pos_secs: f64,
        overlay_alpha: f32,
        card_rect: Option<kr_core::stage::RectF>,
        notch: Option<&NotchInput<'_>>,
        position_secs: f64,
        duration_secs: f64,
        playing: bool,
        beat_pulse: f32,
    ) -> (Option<LayerFrame>, Option<LayerFrame>) {
        let lyrics = self.render_stage_lyrics(
            cfg,
            lines,
            stage,
            now_secs,
            pos_secs,
            overlay_alpha,
            card_rect,
        );
        let notch_frame = self.render_stage_notch(
            cfg,
            notch,
            position_secs,
            duration_secs,
            playing,
            beat_pulse,
        );
        (lyrics, notch_frame)
    }

    /// Renders red translucent forbidden HUD zones and the dashed 50% line
    /// for the temporary `Ctrl+Alt+Z` preview overlay.
    pub fn render_zones(
        &mut self,
        zones: &[(String, kr_core::stage::RectF)],
        scale: f32,
    ) -> Option<LayerFrame> {
        let w = self.screen_w;
        let h = self.screen_h;
        let mut pixmap = Pixmap::new(w, h)?;
        let s = scale.max(0.5);

        let mut fill_paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        fill_paint.set_color_rgba8(255, 40, 40, 55);
        let mut stroke_paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        stroke_paint.set_color_rgba8(255, 70, 70, 220);
        let stroke = Stroke {
            width: (2.0 * s).max(1.5),
            ..Default::default()
        };

        let ui_px = (13.0 * s).max(10.0);
        let ui_family = Family::Name("Segoe UI Variable Text");
        for (name, r) in zones {
            if let Some(rect) = tiny_skia::Rect::from_xywh(r.x, r.y, r.w, r.h) {
                pixmap.fill_rect(rect, &fill_paint, Transform::identity(), None);
                let mut pb = PathBuilder::new();
                pb.push_rect(rect);
                if let Some(path) = pb.finish() {
                    pixmap.stroke_path(&path, &stroke_paint, &stroke, Transform::identity(), None);
                }
            }
            if !name.is_empty() {
                let mut buf = Buffer::new(&mut self.font_system, Metrics::new(ui_px, ui_px * 1.2));
                buf.set_size(Some((r.w - 16.0 * s).max(40.0)), None);
                buf.set_text(
                    name,
                    &Attrs::new().family(ui_family).weight(Weight::SEMIBOLD),
                    Shaping::Advanced,
                    None,
                );
                buf.shape_until_scroll(&mut self.font_system, false);
                stamp_buffer_single_line_clipped(
                    &mut self.font_system,
                    &mut self.swash_cache,
                    &buf,
                    (r.x + 8.0 * s).round() as i32,
                    (r.y + 6.0 * s).round() as i32,
                    (r.right() - 6.0 * s).round() as i32,
                    w as usize,
                    h as usize,
                    [255, 255, 255],
                    0.92,
                    pixmap.data_mut(),
                );
            }
        }

        // Dashed horizontal guide line at UPPER_FRAC (50% of screen height).
        let mid_y = h as f32 * kr_core::stage::UPPER_FRAC;
        let mut dash = PathBuilder::new();
        let dash_len = 14.0 * s;
        let gap_len = 10.0 * s;
        let mut x = 0.0_f32;
        while x < w as f32 {
            dash.move_to(x, mid_y);
            dash.line_to((x + dash_len).min(w as f32), mid_y);
            x += dash_len + gap_len;
        }
        if let Some(path) = dash.finish() {
            let mut guide_paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            guide_paint.set_color_rgba8(120, 200, 255, 160);
            pixmap.stroke_path(
                &path,
                &guide_paint,
                &Stroke {
                    width: (1.5 * s).max(1.0),
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
        }

        let mut bgra = pixmap.take();
        rgba_to_bgra_in_place(&mut bgra);
        Some(LayerFrame {
            x: 0,
            y: 0,
            width: w,
            height: h,
            bgra_premul: bgra,
            global_alpha: 255,
        })
    }

    pub fn set_cover(&mut self, bytes: Option<&[u8]>, blur_radius: i32) {
        let Some(raw) = bytes else {
            self.decoded_cover = None;
            self.cover_pixmap = None;
            self.frosted_pixmap = None;
            self.cover_rev = self.cover_rev.wrapping_add(1);
            self.cached_blur_radius = -1;
            self.accent_rgb = [0.45, 0.72, 1.0];
            self.palette = NEUTRAL_PALETTE;
            self.cached_lyrics_key = None;
            self.cached_notch_bg_key = None;
            return;
        };
        let Some(decoded) = DecodedCover::decode(raw) else {
            self.decoded_cover = None;
            self.cover_pixmap = None;
            self.frosted_pixmap = None;
            self.cover_rev = self.cover_rev.wrapping_add(1);
            self.cached_blur_radius = -1;
            self.accent_rgb = [0.45, 0.72, 1.0];
            self.palette = NEUTRAL_PALETTE;
            self.cached_lyrics_key = None;
            self.cached_notch_bg_key = None;
            return;
        };
        self.cover_pixmap = rgba_to_premul_pixmap(ART_SIZE, ART_SIZE, &decoded.art_rgba);
        let frosted = decoded.frosted_rgba(blur_radius);
        self.frosted_pixmap = rgba_to_premul_pixmap(FROST_SIZE, FROST_SIZE, &frosted);
        self.cover_rev = self.cover_rev.wrapping_add(1);
        self.accent_rgb = decoded.accent_rgb;
        self.palette = decoded.palette;
        self.cached_blur_radius = blur_radius;
        self.decoded_cover = Some(decoded);
        self.cached_lyrics_key = None;
        self.cached_notch_bg_key = None;
    }

    pub fn render_layers(&mut self, input: &FrameInput<'_>) -> SoftwareOutputs {
        let cfg = input.config;
        if self.decoded_cover.is_some() && self.cached_blur_radius != cfg.card.blur_radius {
            if let Some(ref decoded) = self.decoded_cover {
                let frosted = decoded.frosted_rgba(cfg.card.blur_radius);
                self.frosted_pixmap = rgba_to_premul_pixmap(FROST_SIZE, FROST_SIZE, &frosted);
            }
            self.cached_blur_radius = cfg.card.blur_radius;
        }

        let (lyrics, lyrics_dirty) = if let Some(line) = input.active_line
            && !line.text.is_empty()
        {
            self.render_lyrics(
                cfg,
                line,
                input.line_motion.revealed_chars,
                input.line_motion.sung_chars,
                input.line_motion.offset_y_px,
                input.line_motion.opacity,
            )
        } else {
            self.cached_lyrics_key = None;
            self.cached_lyrics_base = None;
            (None, true)
        };

        let notch = input.notch.as_ref().and_then(|n| {
            cfg.card.enabled.then(|| {
                self.render_notch(
                    cfg,
                    n,
                    input.position_secs,
                    input.duration_secs,
                    input.playing,
                    input.beat_pulse,
                )
            })
        });

        self.frame_count += 1;
        SoftwareOutputs {
            lyrics,
            lyrics_dirty,
            notch,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_lyrics(
        &mut self,
        cfg: &Config,
        line: &Line,
        revealed_chars: Option<usize>,
        sung_chars: Option<usize>,
        offset_y_px: f32,
        opacity: f32,
    ) -> (Option<LayerFrame>, bool) {
        let s = cfg.scale * self.scale_factor;
        let tr_text = if cfg.translation.enabled {
            line.translation.as_str()
        } else {
            ""
        };
        let key = LyricsCacheKey {
            text: line.text.clone(),
            tr: tr_text.to_owned(),
            font: cfg.font.clone(),
            scale_x100: (s * 100.0).round() as u32,
            position: match cfg.position {
                Position::Left => 0,
                Position::Center => 1,
                Position::Right => 2,
            },
            color_mode: u8::from(cfg.color == ColorMode::White),
            shadow_on: cfg.shadow.enabled,
            shadow_op_x100: (cfg.shadow.opacity * 100.0).round() as u32,
            shadow_blur_x100: (cfg.shadow.blur * 100.0).round() as u32,
            shadow_dx: cfg.shadow.offset_x,
            shadow_dy: cfg.shadow.offset_y,
            shadow_col: color_u32(cfg.shadow.color),
            glow_on: cfg.glow.enabled,
            glow_int_x100: (cfg.glow.intensity * 100.0).round() as u32,
            outline_on: cfg.outline.enabled,
            outline_w_x10: (cfg.outline.width * 10.0).round() as u32,
            outline_col: color_u32(cfg.outline.color),
            romaji_on: cfg.romaji.enabled && !line.romaji_spans.is_empty(),
            romaji_scale_x100: (cfg.romaji.scale * 100.0).round() as u32,
            romaji_gap: cfg.romaji.gap,
            romaji_op_x100: (cfg.romaji.opacity * 100.0).round() as u32,
            romaji_italic: cfg.romaji.italic,
            romaji_shadow: cfg.romaji.shadow,
            romaji_col: color_u32(cfg.romaji.color),
            tr_on: !tr_text.is_empty(),
            tr_scale_x100: (cfg.translation.scale * 100.0).round() as u32,
            tr_gap: cfg.translation.gap,
            tr_op_x100: (cfg.translation.opacity * 100.0).round() as u32,
            tr_italic: cfg.translation.italic,
            tr_shadow: cfg.translation.shadow,
            tr_col: color_u32(cfg.translation.color),
            revealed_chars,
            sung_chars,
            accent_u32: accent_u32(self.accent_rgb),
            screen_w: self.screen_w,
            screen_h: self.screen_h,
        };

        let mut dirty = false;
        if self.cached_lyrics_key.as_ref() != Some(&key) || self.cached_lyrics_base.is_none() {
            let built = self.rasterize_lyrics(cfg, line, tr_text, revealed_chars, sung_chars);
            self.cached_lyrics_base = built;
            self.cached_lyrics_key = Some(key);
            dirty = true;
        }

        let global_alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        let frame = self
            .cached_lyrics_base
            .as_ref()
            .map(|(x, base_y, w, h, bgra)| LayerFrame {
                x: *x,
                y: *base_y + offset_y_px.round() as i32,
                width: *w,
                height: *h,
                bgra_premul: bgra.clone(),
                global_alpha,
            });
        (frame, dirty)
    }

    fn rasterize_lyrics(
        &mut self,
        cfg: &Config,
        line: &Line,
        tr_text: &str,
        revealed_chars: Option<usize>,
        sung_chars: Option<usize>,
    ) -> Option<(i32, i32, u32, u32, Vec<u8>)> {
        let s = cfg.scale * self.scale_factor;
        let main_px = (44.0 * s).max(16.0);
        let main_lh = main_px * 1.18;
        let tr_px = (main_px * cfg.translation.scale).max(12.0);
        let tr_lh = tr_px * 1.25;
        let ruby_px = (main_px * cfg.romaji.scale).max(9.0);
        let ruby_lh = ruby_px * 1.2;
        let max_w = (self.screen_w as f32 * 0.78).max(200.0);

        let visible_text = match revealed_chars {
            Some(n) => prefix_chars(&line.text, n),
            None => line.text.as_str(),
        };
        let visible_bytes = visible_text.len();

        let align = match cfg.position {
            Position::Left => Some(Align::Left),
            Position::Center => Some(Align::Center),
            Position::Right => Some(Align::Right),
        };
        let family = if cfg.font.is_empty() {
            Family::SansSerif
        } else {
            Family::Name(&cfg.font)
        };

        let mut main_buf = Buffer::new(&mut self.font_system, Metrics::new(main_px, main_lh));
        main_buf.set_size(Some(max_w), None);
        let main_attrs = Attrs::new().family(family).weight(Weight::BOLD);
        if let Some(sung_n) = sung_chars {
            let split = prefix_chars(visible_text, sung_n).len();
            let (sung, unsung) = visible_text.split_at(split);
            let mut rich = Vec::with_capacity(2);
            if !sung.is_empty() {
                rich.push((
                    sung,
                    main_attrs.clone().color(Color::rgba(255, 255, 255, 255)),
                ));
            }
            if !unsung.is_empty() {
                rich.push((
                    unsung,
                    main_attrs.clone().color(Color::rgba(255, 255, 255, 115)),
                ));
            }
            main_buf.set_rich_text(rich, &main_attrs, Shaping::Advanced, align);
        } else {
            main_buf.set_text(visible_text, &main_attrs, Shaping::Advanced, align);
        }
        main_buf.shape_until_scroll(&mut self.font_system, false);

        let main_lines = main_buf.layout_runs().count().max(1) as f32;
        let main_w = main_buf
            .layout_runs()
            .map(|r| r.line_w)
            .fold(0.0_f32, f32::max);

        // Shape ruby under-spans anchored to each matching Japanese run.
        let mut ruby_placements: Vec<(Buffer, f32, f32)> = Vec::new();
        let mut max_ruby_right = 0.0_f32;
        if cfg.romaji.enabled && !line.romaji_spans.is_empty() {
            let ruby_attrs = Attrs::new().family(family).style(if cfg.romaji.italic {
                Style::Italic
            } else {
                Style::Normal
            });
            let gap = cfg.romaji.gap as f32 * s;
            for span in &line.romaji_spans {
                if span.reading.is_empty() || span.byte_end > visible_bytes {
                    continue;
                }
                let Some((cx, line_top)) =
                    find_span_anchor(&main_buf, span.byte_start, span.byte_end)
                else {
                    continue;
                };
                let mut rbuf = Buffer::new(&mut self.font_system, Metrics::new(ruby_px, ruby_lh));
                rbuf.set_size(None, None);
                rbuf.set_text(&span.reading, &ruby_attrs, Shaping::Advanced, None);
                rbuf.shape_until_scroll(&mut self.font_system, false);
                let rw = rbuf.layout_runs().map(|r| r.line_w).fold(0.0_f32, f32::max);
                let rx = (cx - rw * 0.5).max(0.0);
                max_ruby_right = max_ruby_right.max(rx + rw);
                ruby_placements.push((rbuf, rx, line_top + main_lh + gap));
            }
        }
        let ruby_extra_h = if !ruby_placements.is_empty() {
            ruby_lh + (cfg.romaji.gap as f32 * s).max(0.0)
        } else {
            0.0
        };

        let mut tr_buf_opt = None;
        let mut tr_w = 0.0_f32;
        let mut tr_h = 0.0_f32;
        if !tr_text.is_empty() {
            let mut tb = Buffer::new(&mut self.font_system, Metrics::new(tr_px, tr_lh));
            tb.set_size(Some(max_w), None);
            let tr_attrs = Attrs::new()
                .family(family)
                .style(if cfg.translation.italic {
                    Style::Italic
                } else {
                    Style::Normal
                });
            tb.set_text(tr_text, &tr_attrs, Shaping::Advanced, align);
            tb.shape_until_scroll(&mut self.font_system, false);
            tr_w = tb.layout_runs().map(|r| r.line_w).fold(0.0_f32, f32::max);
            let tr_lines = tb.layout_runs().count().max(1) as f32;
            tr_h = tr_lines * tr_lh + (cfg.translation.gap as f32 * s).max(0.0);
            tr_buf_opt = Some(tb);
        }

        let content_w = if cfg.position == Position::Left {
            main_w.max(max_ruby_right).max(tr_w)
        } else {
            max_w
        };
        let content_h = main_lines * main_lh + ruby_extra_h + tr_h;
        let pad = (LYRICS_PAD_PX as f32 * s).ceil() as i32;
        let buf_w = (content_w.ceil() as i32 + pad * 2).clamp(1, self.screen_w as i32) as usize;
        let buf_h = (content_h.ceil() as i32 + pad * 2).clamp(1, self.screen_h as i32) as usize;

        let mut main_mask = vec![0u8; buf_w * buf_h];
        let mut main_fg_rgba = vec![0u8; buf_w * buf_h * 4];
        stamp_buffer(
            &mut self.font_system,
            &mut self.swash_cache,
            &main_buf,
            pad,
            pad,
            buf_w,
            buf_h,
            [255, 255, 255],
            1.0,
            Some(&mut main_mask),
            &mut main_fg_rgba,
        );

        let mut sub_mask = vec![0u8; buf_w * buf_h];
        let mut sub_fg_rgba = vec![0u8; buf_w * buf_h * 4];

        let ruby_rgb = [cfg.romaji.color.r, cfg.romaji.color.g, cfg.romaji.color.b];
        for (rbuf, rx, ry) in &ruby_placements {
            let m_opt = cfg.romaji.shadow.then_some(sub_mask.as_mut_slice());
            stamp_buffer(
                &mut self.font_system,
                &mut self.swash_cache,
                rbuf,
                pad + rx.round() as i32,
                pad + ry.round() as i32,
                buf_w,
                buf_h,
                ruby_rgb,
                cfg.romaji.opacity,
                m_opt,
                &mut sub_fg_rgba,
            );
        }

        if let Some(ref tb) = tr_buf_opt {
            let tr_rgb = [
                cfg.translation.color.r,
                cfg.translation.color.g,
                cfg.translation.color.b,
            ];
            let tr_y = pad
                + (main_lines * main_lh + ruby_extra_h + cfg.translation.gap as f32 * s).round()
                    as i32;
            let m_opt = cfg.translation.shadow.then_some(sub_mask.as_mut_slice());
            stamp_buffer(
                &mut self.font_system,
                &mut self.swash_cache,
                tb,
                pad,
                tr_y,
                buf_w,
                buf_h,
                tr_rgb,
                cfg.translation.opacity,
                m_opt,
                &mut sub_fg_rgba,
            );
        }

        let mut canvas_bgra = vec![0u8; buf_w * buf_h * 4];

        // 1. Main shadow (sharp or smooth 3-pass box blur Gaussian).
        let shadow_on = cfg.shadow.enabled && cfg.shadow.opacity > 0.01;
        let s_rgb = [cfg.shadow.color.r, cfg.shadow.color.g, cfg.shadow.color.b];
        let s_dx = (cfg.shadow.offset_x as f32 * s).round() as i32;
        let s_dy = (cfg.shadow.offset_y as f32 * s).round() as i32;
        if shadow_on {
            let s_blur_r = (cfg.shadow.blur * 4.5 * s).round() as usize;
            let s_alpha = if s_blur_r == 0 {
                main_mask.clone()
            } else {
                box_blur_3pass(&main_mask, buf_w, buf_h, s_blur_r.min(12))
            };
            composite_tinted_mask(
                &mut canvas_bgra,
                buf_w,
                buf_h,
                &s_alpha,
                s_dx,
                s_dy,
                s_rgb,
                cfg.shadow.opacity,
            );
        }

        // 2. Main dual-layer glow (smooth Gaussian, ONLY on main text).
        if cfg.glow.enabled && cfg.glow.intensity > 0.01 {
            let g_rgb = if cfg.color == ColorMode::White {
                [255, 255, 255]
            } else {
                [
                    (self.accent_rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (self.accent_rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                    (self.accent_rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                ]
            };
            let tight_r = ((3.5 * s).round() as usize).clamp(1, 10);
            let wide_r = ((11.0 * s).round() as usize).clamp(2, 22);
            let tight = box_blur_3pass(&main_mask, buf_w, buf_h, tight_r);
            let wide = box_blur_3pass(&main_mask, buf_w, buf_h, wide_r);
            let g_int = cfg.glow.intensity.clamp(0.0, 2.0);
            composite_tinted_mask(
                &mut canvas_bgra,
                buf_w,
                buf_h,
                &wide,
                0,
                0,
                g_rgb,
                (0.55 * g_int).min(1.0),
            );
            composite_tinted_mask(
                &mut canvas_bgra,
                buf_w,
                buf_h,
                &tight,
                0,
                0,
                g_rgb,
                (0.50 * g_int).min(1.0),
            );
        }

        // 3. Main outline (8-direction dilation).
        if cfg.outline.enabled && cfg.outline.width >= 0.3 {
            let rad = (cfg.outline.width * s).round().max(1.0) as i32;
            let o_mask = dilate_mask(&main_mask, buf_w, buf_h, rad.min(6));
            let o_rgb = [
                cfg.outline.color.r,
                cfg.outline.color.g,
                cfg.outline.color.b,
            ];
            composite_tinted_mask(&mut canvas_bgra, buf_w, buf_h, &o_mask, 0, 0, o_rgb, 1.0);
        }

        // 4. Crisp main text layer.
        composite_premul_rgba(&mut canvas_bgra, &main_fg_rgba);

        // 5. Secondary text shadow (romaji + translation, NO glow/outline).
        if shadow_on && sub_mask.iter().any(|&a| a > 0) {
            let s_blur_r = (cfg.shadow.blur * 3.0 * s).round() as usize;
            let s_alpha = if s_blur_r == 0 {
                sub_mask
            } else {
                box_blur_3pass(&sub_mask, buf_w, buf_h, s_blur_r.min(8))
            };
            composite_tinted_mask(
                &mut canvas_bgra,
                buf_w,
                buf_h,
                &s_alpha,
                s_dx,
                s_dy,
                s_rgb,
                cfg.shadow.opacity,
            );
        }

        // 6. Crisp secondary text layer.
        composite_premul_rgba(&mut canvas_bgra, &sub_fg_rgba);

        let left = match cfg.position {
            Position::Left => (48.0 * s).round() as i32 - pad,
            Position::Center => ((self.screen_w as f32 - max_w) * 0.5).round() as i32 - pad,
            Position::Right => {
                (self.screen_w as f32 - max_w - 48.0 * s).max(16.0).round() as i32 - pad
            }
        };
        let top = ((self.screen_h as f32 * 0.72 - content_h * 0.5).max(40.0)).round() as i32 - pad;

        Some((left, top, buf_w as u32, buf_h as u32, canvas_bgra))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_blur_3pass_preserves_flat_region_and_softens_impulse() {
        let mut src = vec![0u8; 21 * 21];
        src[10 * 21 + 10] = 255;
        let blurred = box_blur_3pass(&src, 21, 21, 4);
        assert!(blurred[10 * 21 + 10] < 255);
        assert!(blurred[10 * 21 + 11] > 0);

        let flat = vec![128u8; 16 * 16];
        let flat_out = box_blur_3pass(&flat, 16, 16, 4);
        assert_eq!(flat_out[8 * 16 + 8], 128);
    }

    #[test]
    fn resize_ignores_zero_dimensions() {
        let mut r = SoftwareRenderer::new(1920, 1080, 1.0);
        r.resize(0, 0, 1.25);
        assert_eq!(r.screen_w, 1920);
        assert_eq!(r.screen_h, 1080);
        assert_eq!(r.scale_factor, 1.25);
    }
}
