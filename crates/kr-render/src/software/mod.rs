mod lyrics;
mod notch;
mod raster;
mod screensaver;
mod vinyl;

use std::collections::HashSet;
use std::sync::Arc;

use cosmic_text::{Buffer, FontSystem, SwashCache};
use kr_core::config::{Config, RgbColor};
use kr_core::lyrics::model::Line;
use tiny_skia::{Mask, Pixmap};

use crate::colors::NEUTRAL_PALETTE;
use crate::cover::{ART_SIZE, DecodedCover, FROST_SIZE};
use crate::fonts::{create_font_system, ensure_script_fonts, ensure_user_font};
use crate::stage_render::{StageRenderInput, StageRenderer};
use crate::{FrameInput, LayerFrame, NotchInput};

use raster::rgba_to_premul_pixmap;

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
    decoded_cover: Option<Arc<DecodedCover>>,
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
    ss_cache: screensaver::ScreensaverCache,
    loaded_script_bits: u8,
    loaded_user_fonts: HashSet<String>,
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
            ss_cache: screensaver::ScreensaverCache::default(),
            loaded_script_bits: 0,
            loaded_user_fonts: HashSet::new(),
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

    pub(super) fn ensure_text_fonts(&mut self, text: &str) {
        if ensure_script_fonts(&mut self.font_system, text, &mut self.loaded_script_bits) {
            self.stage_renderer.clear_cache();
            self.cached_lyrics_key = None;
            self.cached_lyrics_base = None;
            self.clear_notch_cache();
            self.ss_cache.clear_text_caches();
        }
    }

    pub(super) fn ensure_cfg_font(&mut self, family: &str) {
        if ensure_user_font(&mut self.font_system, family, &mut self.loaded_user_fonts) {
            self.stage_renderer.clear_cache();
            self.swash_cache = SwashCache::new();
            self.cached_lyrics_key = None;
            self.cached_lyrics_base = None;
            self.clear_notch_cache();
            self.ss_cache.clear_text_caches();
        }
    }

    pub fn measure_block(
        &mut self,
        cfg: &Config,
        scale: f32,
        line: &Line,
        maxw: f32,
    ) -> (f32, f32) {
        self.ensure_cfg_font(&cfg.font);
        self.ensure_text_fonts(&line.text);
        if !line.romaji.is_empty() {
            self.ensure_text_fonts(&line.romaji);
        }
        if !line.translation.is_empty() {
            self.ensure_text_fonts(&line.translation);
        }
        StageRenderer::measure_block(&mut self.font_system, cfg, scale, line, maxw)
    }

    pub fn clear_stage_cache(&mut self) {
        self.stage_renderer.clear_cache();
    }

    pub fn clear_inactive_template_caches(&mut self, active: kr_core::config::EditTemplate) {
        self.stage_renderer.clear_inactive_template_caches(active);
    }

    pub fn clear_notch_cache(&mut self) {
        self.cached_notch_bg_key = None;
        self.cached_notch_bg = None;
        self.cached_notch_clip = None;
        self.cached_notch_key = (String::new(), String::new(), 0);
        self.notch_title_buf = None;
        self.notch_artist_buf = None;
        self.notch_time_key = (-1, -1, 0);
        self.notch_elapsed_buf = None;
        self.notch_total_buf = None;
    }

    pub fn clear_screensaver_cache(&mut self) {
        self.ss_cache.clear_all();
    }

    pub fn clear_vinyl_cache(&mut self) {
        self.ss_cache.clear_vinyl();
    }

    pub fn clear_caches_for_hide(&mut self) {
        self.stage_renderer.clear_cache();
        self.swash_cache = SwashCache::new();
        self.cached_lyrics_key = None;
        self.cached_lyrics_base = None;
        self.clear_notch_cache();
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
        self.ensure_cfg_font(&cfg.font);
        if let Some(ref cur) = stage.cur
            && let Some(line) = lines.get(cur.idx)
        {
            self.ensure_text_fonts(&line.text);
            if !line.adlib.is_empty() {
                self.ensure_text_fonts(&line.adlib);
            }
            if !line.translation.is_empty() {
                self.ensure_text_fonts(&line.translation);
            }
        }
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

    pub fn set_cover(&mut self, bytes: Option<&[u8]>, blur_radius: i32) {
        let decoded = bytes.and_then(DecodedCover::decode).map(Arc::new);
        self.set_decoded_cover(decoded, blur_radius);
    }

    pub fn set_decoded_cover(&mut self, decoded: Option<Arc<DecodedCover>>, blur_radius: i32) {
        let Some(decoded) = decoded else {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::software::raster::box_blur_3pass;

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
