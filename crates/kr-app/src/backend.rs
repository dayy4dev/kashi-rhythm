#[cfg(feature = "software-render")]
use std::sync::Arc;

#[cfg(feature = "software-render")]
use kr_core::config::Config;
#[cfg(feature = "software-render")]
use kr_core::lyrics::model::Line;
use kr_core::stage::RectF;
#[cfg(feature = "software-render")]
use kr_core::stage::Stage;
#[cfg(feature = "software-render")]
use kr_platform::SoftwareLayer;
use kr_platform::{OverlayWindow, Platform};
#[cfg(feature = "software-render")]
use kr_render::cover::DecodedCover;
#[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
use kr_render::{FrameInput, Renderer, WgpuRenderer};
#[cfg(feature = "software-render")]
use kr_render::{NotchInput, SoftwareRenderer};

pub(crate) struct RenderBackend {
    #[cfg(feature = "software-render")]
    renderer: SoftwareRenderer,
    #[cfg(feature = "software-render")]
    lyrics_layer: Box<dyn SoftwareLayer>,
    #[cfg(feature = "software-render")]
    notch_layer: Box<dyn SoftwareLayer>,
    #[cfg(feature = "software-render")]
    zones_layer: Box<dyn SoftwareLayer>,
    #[cfg(feature = "software-render")]
    zones_shown: bool,
    #[cfg(feature = "software-render")]
    origin_x: i32,
    #[cfg(feature = "software-render")]
    origin_y: i32,
    #[cfg(feature = "software-render")]
    last_lyrics_pos_alpha: Option<(i32, i32, u8)>,
    #[cfg(feature = "software-render")]
    lyrics_shown: bool,
    #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
    renderer: WgpuRenderer,
}

impl RenderBackend {
    pub(crate) fn new(
        platform: &dyn Platform,
        overlay: &dyn OverlayWindow,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<Self, String> {
        #[cfg(feature = "software-render")]
        {
            let _ = overlay;
            let lyrics_layer = platform.create_software_layer("Kashi Rhythm Lyrics")?;
            let notch_layer = platform.create_software_layer("Kashi Rhythm Notch")?;
            let zones_layer = platform.create_software_layer("Kashi Rhythm Zones")?;
            Ok(Self {
                renderer: SoftwareRenderer::new(width, height, scale),
                lyrics_layer,
                notch_layer,
                zones_layer,
                zones_shown: false,
                origin_x: 0,
                origin_y: 0,
                last_lyrics_pos_alpha: None,
                lyrics_shown: false,
            })
        }
        #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
        {
            let _ = platform;
            let renderer = unsafe {
                WgpuRenderer::new(
                    overlay.raw_window_handle(),
                    overlay.raw_display_handle(),
                    width,
                    height,
                    scale,
                )?
            };
            Ok(Self { renderer })
        }
    }

    pub(crate) fn backend_name(&self) -> &str {
        self.renderer.backend_name()
    }

    pub(crate) fn alpha_label(&self) -> String {
        #[cfg(feature = "software-render")]
        {
            "ULW_ALPHA".to_owned()
        }
        #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
        {
            format!("{:?}", self.renderer.alpha_mode())
        }
    }

    pub(crate) fn frame_count(&self) -> u64 {
        self.renderer.frame_count()
    }

    pub(crate) fn set_origin(&mut self, x: i32, y: i32) {
        #[cfg(feature = "software-render")]
        {
            self.origin_x = x;
            self.origin_y = y;
        }
        #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
        {
            let _ = (x, y);
        }
    }

    pub(crate) fn show_zones(&mut self, zones: &[(String, RectF)], scale: f32) {
        #[cfg(feature = "software-render")]
        {
            if let Some(frame) = self.renderer.render_zones(zones, scale) {
                self.zones_layer.present_bgra(
                    self.origin_x + frame.x,
                    self.origin_y + frame.y,
                    frame.width,
                    frame.height,
                    &frame.bgra_premul,
                    frame.global_alpha,
                );
                self.zones_shown = true;
            }
        }
        #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
        {
            let _ = (zones, scale);
        }
    }

    pub(crate) fn hide_zones(&mut self) {
        #[cfg(feature = "software-render")]
        {
            if self.zones_shown {
                self.zones_layer.hide();
                self.zones_shown = false;
            }
        }
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32, scale: f32) {
        self.renderer.resize(width, height, scale);
    }

    #[cfg(feature = "software-render")]
    pub(crate) fn set_decoded_cover(
        &mut self,
        decoded: Option<Arc<DecodedCover>>,
        blur_radius: i32,
    ) {
        self.renderer.set_decoded_cover(decoded, blur_radius);
    }

    #[cfg_attr(feature = "software-render", allow(dead_code))]
    pub(crate) fn set_cover(&mut self, bytes: Option<&[u8]>, blur_radius: i32) {
        #[cfg(feature = "software-render")]
        {
            self.renderer.set_cover(bytes, blur_radius);
        }
        #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
        {
            let _ = blur_radius;
            self.renderer.set_cover(bytes);
        }
    }

    pub(crate) fn set_visible(&mut self, visible: bool) {
        #[cfg(feature = "software-render")]
        {
            if !visible {
                self.lyrics_layer.hide();
                self.notch_layer.hide();
                self.zones_layer.hide();
                self.lyrics_shown = false;
                self.zones_shown = false;
                self.last_lyrics_pos_alpha = None;
                self.renderer.clear_caches_for_hide();
            }
        }
        #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
        {
            let _ = visible;
        }
    }

    pub(crate) fn clear_inactive_template_caches(&mut self, active: kr_core::config::EditTemplate) {
        #[cfg(feature = "software-render")]
        self.renderer.clear_inactive_template_caches(active);
        #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
        let _ = active;
    }

    pub(crate) fn clear_notch_cache(&mut self) {
        #[cfg(feature = "software-render")]
        self.renderer.clear_notch_cache();
    }

    #[cfg(feature = "software-render")]
    pub(crate) fn clear_screensaver_cache(&mut self) {
        self.renderer.clear_screensaver_cache();
    }

    #[cfg(feature = "software-render")]
    pub(crate) fn clear_vinyl_cache(&mut self) {
        self.renderer.clear_vinyl_cache();
    }

    #[cfg(feature = "software-render")]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_screensaver_frame(
        &mut self,
        cfg: &Config,
        lines: &[Line],
        stage: &mut Stage,
        now_secs: f64,
        pos_secs: f64,
        track_title: &str,
        track_artist: &str,
        clock_text: Option<&str>,
        beat_energy: f32,
        show_title_bar: bool,
        is_maximized: bool,
        hover_button: u8,
    ) -> (u32, u32, &[u8]) {
        self.renderer.render_screensaver_frame(
            cfg,
            lines,
            stage,
            now_secs,
            pos_secs,
            track_title,
            track_artist,
            clock_text,
            beat_energy,
            show_title_bar,
            is_maximized,
            hover_button,
        )
    }

    pub(crate) fn raise_topmost(&mut self) {
        #[cfg(feature = "software-render")]
        {
            self.lyrics_layer.raise_topmost();
            self.notch_layer.raise_topmost();
            self.zones_layer.raise_topmost();
        }
    }

    #[cfg(feature = "software-render")]
    pub(crate) fn measure_block(
        &mut self,
        cfg: &Config,
        scale: f32,
        line: &Line,
        maxw: f32,
    ) -> (f32, f32) {
        self.renderer.measure_block(cfg, scale, line, maxw)
    }

    #[cfg(feature = "software-render")]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_stage(
        &mut self,
        cfg: &Config,
        lines: &[Line],
        stage: &mut Stage,
        now_secs: f64,
        pos_secs: f64,
        overlay_alpha: f32,
        card_rect: Option<RectF>,
        notch: Option<&NotchInput<'_>>,
        position_secs: f64,
        duration_secs: f64,
        playing: bool,
        beat_pulse: f32,
        redraw_lyrics: bool,
        redraw_notch: bool,
    ) {
        if redraw_lyrics {
            let lyrics = self.renderer.render_stage_lyrics(
                cfg,
                lines,
                stage,
                now_secs,
                pos_secs,
                overlay_alpha,
                card_rect,
            );
            if let Some(frame) = lyrics {
                let dx = self.origin_x + frame.x;
                let dy = self.origin_y + frame.y;
                self.lyrics_layer.present_bgra(
                    dx,
                    dy,
                    frame.width,
                    frame.height,
                    &frame.bgra_premul,
                    frame.global_alpha,
                );
                self.lyrics_shown = true;
                self.last_lyrics_pos_alpha = Some((dx, dy, frame.global_alpha));
            } else if self.lyrics_shown {
                self.lyrics_layer.hide();
                self.lyrics_shown = false;
                self.last_lyrics_pos_alpha = None;
            }
        }
        if redraw_notch {
            let notch_frame = self.renderer.render_stage_notch(
                cfg,
                notch,
                position_secs,
                duration_secs,
                playing,
                beat_pulse,
            );
            if let Some(nframe) = notch_frame {
                self.notch_layer.present_bgra(
                    self.origin_x + nframe.x,
                    self.origin_y + nframe.y,
                    nframe.width,
                    nframe.height,
                    &nframe.bgra_premul,
                    nframe.global_alpha,
                );
            } else {
                self.notch_layer.hide();
                self.renderer.clear_notch_cache();
            }
        }
    }

    #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
    pub(crate) fn render(&mut self, input: &FrameInput<'_>) -> Result<(), String> {
        self.renderer.render(input)
    }
}
