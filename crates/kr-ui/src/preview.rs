use std::time::Instant;

use egui::{ColorImage, TextureHandle, TextureOptions};
use kr_core::config::{AnimationStyle, Config, DisplayMode, Position};
use kr_core::lyrics::model::Line;
use kr_core::notch::compute_notch_frame;
use kr_core::stage::Stage;
use kr_render::{NotchInput, SoftwareRenderer};

pub(crate) struct LiveNotchPreview {
    renderer: SoftwareRenderer,
    last_cover_rev: u64,
    last_blur_radius: i32,
    tex: Option<TextureHandle>,
    rgba_scratch: Vec<u8>,
    started: Instant,
}

impl LiveNotchPreview {
    pub(crate) fn new() -> Self {
        Self {
            renderer: SoftwareRenderer::new(620, 200, 1.0),
            last_cover_rev: u64::MAX,
            last_blur_radius: i32::MIN,
            tex: None,
            rgba_scratch: Vec::new(),
            started: Instant::now(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render(
        &mut self,
        ctx: &egui::Context,
        cfg: &Config,
        title: &str,
        artist: &str,
        cover_bytes: Option<&[u8]>,
        cover_rev: u64,
        position_secs: f64,
        duration_secs: f64,
        playing: bool,
    ) -> Option<(TextureHandle, egui::Vec2)> {
        if cover_rev != self.last_cover_rev || cfg.card.blur_radius != self.last_blur_radius {
            self.last_cover_rev = cover_rev;
            self.last_blur_radius = cfg.card.blur_radius;
            self.renderer.set_cover(cover_bytes, cfg.card.blur_radius);
        }
        // Render using the independent notch scale so slider changes update live.
        let mut preview_cfg = cfg.clone();
        preview_cfg.card.enabled = true;
        preview_cfg.card.always_show = true;
        preview_cfg.card.scale = cfg.card.scale.clamp(0.6, 1.6);

        let frame = compute_notch_frame(620.0, preview_cfg.card.scale, 10.0, true, 5.0);
        let now_secs = self.started.elapsed().as_secs_f32();
        let notch_in = NotchInput {
            frame,
            title,
            artist,
            now_secs,
        };
        let layer = self.renderer.render_stage_notch(
            &preview_cfg,
            Some(&notch_in),
            position_secs,
            duration_secs,
            playing,
            if playing {
                ((now_secs * 3.0).sin().abs()) * 0.35
            } else {
                0.0
            },
        )?;
        let w = layer.width as usize;
        let h = layer.height as usize;
        // Crop transparent top rows so the notch preview attaches flush to the top stage edge.
        let mut top_y = 0usize;
        while top_y < h {
            let row = top_y * w * 4;
            if (0..w).any(|x| layer.bgra_premul[row + x * 4 + 3] > 2) {
                break;
            }
            top_y += 1;
        }
        if top_y >= h {
            top_y = 0;
        }
        let ch = (h - top_y).max(1);
        // `render_stage_notch` outputs premultiplied BGRA; convert to premultiplied RGBA for egui.
        self.rgba_scratch.resize(w * ch * 4, 0);
        let rgba = &mut self.rgba_scratch;
        for y in 0..ch {
            let src_row = (top_y + y) * w * 4;
            let dst_row = y * w * 4;
            for x in 0..w {
                let si = src_row + x * 4;
                let di = dst_row + x * 4;
                rgba[di] = layer.bgra_premul[si + 2];
                rgba[di + 1] = layer.bgra_premul[si + 1];
                rgba[di + 2] = layer.bgra_premul[si];
                rgba[di + 3] = layer.bgra_premul[si + 3];
            }
        }
        let img = ColorImage::from_rgba_premultiplied([w, ch], rgba);
        let tex = match self.tex.as_mut() {
            Some(existing) => {
                existing.set(img, TextureOptions::LINEAR);
                existing.clone()
            }
            None => {
                let handle = ctx.load_texture("kr_real_notch_preview", img, TextureOptions::LINEAR);
                self.tex = Some(handle.clone());
                handle
            }
        };
        Some((tex, egui::vec2(w as f32, ch as f32)))
    }
}

pub(crate) struct LiveTextFxPreview {
    renderer: SoftwareRenderer,
    stage: Stage,
    last_key: String,
    last_cover_rev: u64,
    tex: Option<TextureHandle>,
    tex_size: egui::Vec2,
    rgba_scratch: Vec<u8>,
}

impl LiveTextFxPreview {
    pub(crate) fn new() -> Self {
        Self {
            renderer: SoftwareRenderer::new(460, 160, 1.0),
            stage: Stage::default(),
            last_key: String::new(),
            last_cover_rev: u64::MAX,
            tex: None,
            tex_size: egui::vec2(460.0, 160.0),
            rgba_scratch: Vec::new(),
        }
    }

    pub(crate) fn render(
        &mut self,
        ctx: &egui::Context,
        cfg: &Config,
        sample: &str,
        cover_bytes: Option<&[u8]>,
        cover_rev: u64,
    ) -> Option<(TextureHandle, egui::Vec2)> {
        if cover_rev != self.last_cover_rev {
            self.last_cover_rev = cover_rev;
            self.renderer.set_cover(cover_bytes, cfg.card.blur_radius);
        }
        let key = format!(
            "{sample}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            cfg.font,
            cfg.color.as_str(),
            cfg.text_color.to_hex(),
            cfg.shadow.enabled,
            (cfg.shadow.opacity * 100.0).round() as i32,
            (cfg.shadow.blur * 100.0).round() as i32,
            cfg.shadow.offset_x,
            cfg.shadow.offset_y,
            cfg.shadow.color.to_hex(),
            cfg.glow.enabled,
            (cfg.glow.intensity * 100.0).round() as i32,
            cfg.outline.enabled,
            (cfg.outline.width * 100.0).round() as i32,
            cfg.outline.color.to_hex(),
            cfg.depth.enabled,
            cfg.depth.layers,
            cfg.depth.offset_x,
            cfg.depth.offset_y,
            cfg.depth.color.to_hex(),
            cover_rev,
            (cfg.scale * 100.0).round() as i32,
        );
        if key == self.last_key
            && let Some(tex) = &self.tex
        {
            return Some((tex.clone(), self.tex_size));
        }
        self.last_key = key;

        let mut pcfg = cfg.clone();
        pcfg.mode = DisplayMode::Classic;
        pcfg.position = Position::Center;
        pcfg.style = AnimationStyle::Simple;
        pcfg.scale = (cfg.scale * 1.15).clamp(0.85, 1.15);
        pcfg.column_custom = true;
        pcfg.column_x = 0.04;
        pcfg.column_y = 0.14;
        pcfg.column_width = 0.92;
        pcfg.romaji.enabled = false;
        pcfg.translation.enabled = false;
        pcfg.particles = false;
        pcfg.beat_text = false;
        pcfg.title_drop = kr_core::config::TitleDropMode::Never;

        let line = Line::new(0.0, sample);
        let lines = [line];
        self.renderer.clear_stage_cache();
        self.stage.reset_layout();
        self.stage.advance(
            &lines,
            Some(0),
            0.0,
            460.0,
            160.0,
            1.0,
            44.0,
            &pcfg,
            None,
            false,
            |l, mw| self.renderer.measure_block(&pcfg, 1.0, l, mw),
        );
        let layer = self.renderer.render_stage_lyrics(
            &pcfg,
            &lines,
            &mut self.stage,
            1.0,
            0.5,
            1.0,
            None,
        )?;

        let w = layer.width as usize;
        let h = layer.height as usize;
        // Find tight vertical ink bounds (including shadow/glow) so the preview stays vertically centered.
        let mut min_y = h;
        let mut max_y = 0usize;
        for y in 0..h {
            let row = y * w * 4;
            if (0..w).any(|x| layer.bgra_premul[row + x * 4 + 3] > 2) {
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
        let (y0, y1) = if min_y <= max_y {
            let pad = 12usize;
            (min_y.saturating_sub(pad), (max_y + 1 + pad).min(h))
        } else {
            (0, h)
        };
        let ch = (y1 - y0).max(1);
        self.rgba_scratch.resize(w * ch * 4, 0);
        let rgba = &mut self.rgba_scratch;
        for y in 0..ch {
            let src_row = (y0 + y) * w * 4;
            let dst_row = y * w * 4;
            for x in 0..w {
                let si = src_row + x * 4;
                let di = dst_row + x * 4;
                rgba[di] = layer.bgra_premul[si + 2];
                rgba[di + 1] = layer.bgra_premul[si + 1];
                rgba[di + 2] = layer.bgra_premul[si];
                rgba[di + 3] = layer.bgra_premul[si + 3];
            }
        }
        let img = ColorImage::from_rgba_premultiplied([w, ch], rgba);
        self.tex_size = egui::vec2(w as f32, ch as f32);
        let tex = match self.tex.as_mut() {
            Some(existing) => {
                existing.set(img, TextureOptions::LINEAR);
                existing.clone()
            }
            None => {
                let handle = ctx.load_texture("kr_real_fx_preview", img, TextureOptions::LINEAR);
                self.tex = Some(handle.clone());
                handle
            }
        };
        Some((tex, self.tex_size))
    }
}
