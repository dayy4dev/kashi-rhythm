use std::path::Path;
#[cfg(feature = "software-render")]
use std::sync::Arc;

use kr_core::config::{Config, ScreensaverBgMode};
#[cfg(feature = "software-render")]
use kr_core::lyrics::model::Line;
use kr_core::stage::Stage;
use kr_platform::{OverlayWindow, Platform, ScreensaverAction, ScreensaverWindow, WindowRect};
#[cfg(feature = "software-render")]
use kr_render::SoftwareRenderer;
#[cfg(feature = "software-render")]
use kr_render::cover::DecodedCover;

pub(crate) struct ScreensaverHost {
    window: Option<Box<dyn ScreensaverWindow>>,
    pub(crate) open: bool,
    pub(crate) stage: Stage,
    #[cfg(feature = "software-render")]
    renderer: Option<SoftwareRenderer>,
    #[cfg(feature = "software-render")]
    decoded_cover: Option<Arc<DecodedCover>>,
    #[cfg(feature = "software-render")]
    cover_blur_radius: i32,
}

impl ScreensaverHost {
    pub(crate) fn new() -> Self {
        let mut stage = Stage::new(0x5A6E_C0DE_CAFE_1234);
        stage.screensaver = true;
        Self {
            window: None,
            open: false,
            stage,
            #[cfg(feature = "software-render")]
            renderer: None,
            #[cfg(feature = "software-render")]
            decoded_cover: None,
            #[cfg(feature = "software-render")]
            cover_blur_radius: 16,
        }
    }

    #[cfg(feature = "software-render")]
    pub(crate) fn set_decoded_cover(
        &mut self,
        decoded: Option<Arc<DecodedCover>>,
        blur_radius: i32,
    ) {
        self.decoded_cover = decoded;
        self.cover_blur_radius = blur_radius;
        if let Some(ref mut renderer) = self.renderer {
            renderer.set_decoded_cover(self.decoded_cover.clone(), blur_radius);
        }
    }

    #[cfg_attr(feature = "software-render", allow(dead_code))]
    pub(crate) fn set_cover(&mut self, _bytes: Option<&[u8]>, _blur_radius: i32) {
        #[cfg(feature = "software-render")]
        {
            let decoded = _bytes.and_then(DecodedCover::decode).map(Arc::new);
            self.set_decoded_cover(decoded, _blur_radius);
        }
    }

    pub(crate) fn sync_config(&mut self, cfg: &Config) {
        if let Some(ref mut win) = self.window {
            win.set_hide_cursor(cfg.screensaver.hide_cursor);
            win.set_exit_on_input(cfg.screensaver.exit_on_input);
            win.set_clock_checked(cfg.screensaver.show_clock);
            win.set_track_checked(cfg.screensaver.show_track);
            win.set_beat_pulse_checked(cfg.screensaver.beat_pulse);
        }
    }

    pub(crate) fn open(
        &mut self,
        platform: &dyn Platform,
        overlay: &mut dyn OverlayWindow,
        cfg: &Config,
    ) {
        if self.open {
            return;
        }
        if self.window.is_none() {
            match platform.create_screensaver_window("Kashi Rhythm Stage") {
                Ok(win) => self.window = Some(win),
                Err(_) => return,
            }
        }
        let Some(ref mut win) = self.window else {
            return;
        };
        win.set_hide_cursor(cfg.screensaver.hide_cursor);
        win.set_exit_on_input(cfg.screensaver.exit_on_input);
        win.set_clock_checked(cfg.screensaver.show_clock);
        win.set_track_checked(cfg.screensaver.show_track);
        win.set_beat_pulse_checked(cfg.screensaver.beat_pulse);
        if !cfg.screensaver.monitor.is_empty()
            && let Some(mon) = platform
                .monitors()
                .into_iter()
                .find(|m| m.key == cfg.screensaver.monitor)
        {
            let target_w = ((mon.rect.width as f32) * 0.72).round().max(640.0) as u32;
            let target_h = ((mon.rect.height as f32) * 0.72).round().max(400.0) as u32;
            let x = mon.rect.x + ((mon.rect.width.saturating_sub(target_w)) / 2) as i32;
            let y = mon.rect.y + ((mon.rect.height.saturating_sub(target_h)) / 2) as i32;
            win.set_bounds(WindowRect {
                x,
                y,
                width: target_w,
                height: target_h,
            });
        }
        win.set_visible(true);
        if cfg.screensaver.start_fullscreen {
            win.set_fullscreen(true);
        }
        let (_w, _h) = win.size();
        let _sf = win.scale_factor();
        #[cfg(feature = "software-render")]
        {
            let mut r = SoftwareRenderer::new(_w, _h, _sf);
            r.set_decoded_cover(self.decoded_cover.clone(), self.cover_blur_radius);
            self.renderer = Some(r);
        }
        self.stage.reset_layout();
        self.open = true;
        overlay.set_tray_screensaver_open(true);
    }

    pub(crate) fn close(&mut self, overlay: &mut dyn OverlayWindow) {
        if let Some(ref mut win) = self.window {
            win.set_fullscreen(false);
            win.set_visible(false);
        }
        #[cfg(feature = "software-render")]
        {
            self.renderer = None;
        }
        self.stage.reset_layout();
        self.open = false;
        overlay.set_tray_screensaver_open(false);
        kr_platform::current_platform().trim_memory();
    }

    pub(crate) fn toggle(
        &mut self,
        platform: &dyn Platform,
        overlay: &mut dyn OverlayWindow,
        cfg: &Config,
    ) {
        if self.open {
            self.close(overlay);
        } else {
            self.open(platform, overlay, cfg);
        }
    }

    pub(crate) fn handle_action(
        &mut self,
        action: ScreensaverAction,
        overlay: &mut dyn OverlayWindow,
        cfg: &mut Config,
        cfg_path: &Path,
    ) -> bool {
        match action {
            ScreensaverAction::ToggleFullscreen => {
                if let Some(ref mut win) = self.window {
                    let next = !win.is_fullscreen();
                    win.set_fullscreen(next);
                    let (_w, _h) = win.size();
                    let _sf = win.scale_factor();
                    #[cfg(feature = "software-render")]
                    if let Some(ref mut r) = self.renderer {
                        r.resize(_w, _h, _sf);
                    }
                    self.stage.reset_layout();
                    return true;
                }
            }
            ScreensaverAction::ExitFullscreen => {
                if let Some(ref mut win) = self.window {
                    win.set_fullscreen(false);
                    let (_w, _h) = win.size();
                    let _sf = win.scale_factor();
                    #[cfg(feature = "software-render")]
                    if let Some(ref mut r) = self.renderer {
                        r.resize(_w, _h, _sf);
                    }
                    self.stage.reset_layout();
                    return true;
                }
            }
            ScreensaverAction::CycleBgMode => {
                cfg.screensaver.bg_mode = match cfg.screensaver.bg_mode {
                    ScreensaverBgMode::Solid => ScreensaverBgMode::Gradient,
                    ScreensaverBgMode::Gradient => ScreensaverBgMode::Cover,
                    ScreensaverBgMode::Cover => ScreensaverBgMode::Vinyl,
                    ScreensaverBgMode::Vinyl => ScreensaverBgMode::Solid,
                };
                let _ = cfg.save_atomic(cfg_path);
                return true;
            }
            ScreensaverAction::ToggleClock => {
                cfg.screensaver.show_clock = !cfg.screensaver.show_clock;
                self.sync_config(cfg);
                let _ = cfg.save_atomic(cfg_path);
                return true;
            }
            ScreensaverAction::ToggleTrackInfo => {
                cfg.screensaver.show_track = !cfg.screensaver.show_track;
                self.sync_config(cfg);
                let _ = cfg.save_atomic(cfg_path);
                return true;
            }
            ScreensaverAction::ToggleBeatPulse => {
                cfg.screensaver.beat_pulse = !cfg.screensaver.beat_pulse;
                self.sync_config(cfg);
                let _ = cfg.save_atomic(cfg_path);
                return true;
            }
            ScreensaverAction::InputExit | ScreensaverAction::Close => {
                self.close(overlay);
            }
            ScreensaverAction::Closed => {
                self.close(overlay);
            }
            ScreensaverAction::Resized { width, height } => {
                if let Some(ref win) = self.window {
                    let _sf = win.scale_factor();
                    #[cfg(feature = "software-render")]
                    if let Some(ref mut r) = self.renderer {
                        r.resize(width, height, _sf);
                    }
                    #[cfg(not(feature = "software-render"))]
                    let _ = (width, height);
                    self.stage.reset_layout();
                    return true;
                }
            }
        }
        false
    }

    #[cfg(feature = "software-render")]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_if_open(
        &mut self,
        platform: &dyn Platform,
        cfg: &Config,
        lines: &[Line],
        now_secs: f64,
        pos_secs: f64,
        track_title: &str,
        track_artist: &str,
        beat_energy: f32,
    ) {
        if !self.open {
            return;
        }
        #[cfg(feature = "software-render")]
        if let (Some(win), Some(renderer)) = (self.window.as_mut(), self.renderer.as_mut()) {
            let clock = if cfg.screensaver.show_clock {
                platform.local_time_hh_mm()
            } else {
                None
            };
            let show_title_bar = !win.is_fullscreen();
            let is_maximized = win.is_maximized();
            let hover_button = win.hovered_chrome_button();
            let (w, h, bgra) = renderer.render_screensaver_frame(
                cfg,
                lines,
                &mut self.stage,
                now_secs,
                pos_secs,
                track_title,
                track_artist,
                clock.as_deref(),
                beat_energy,
                show_title_bar,
                is_maximized,
                hover_button,
            );
            win.present_opaque_bgra(w, h, bgra);
        }
        #[cfg(not(feature = "software-render"))]
        {
            let _ = (
                platform,
                cfg,
                lines,
                now_secs,
                pos_secs,
                track_title,
                track_artist,
                beat_energy,
            );
        }
    }
}
