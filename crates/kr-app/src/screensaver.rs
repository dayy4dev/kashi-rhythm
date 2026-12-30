use std::path::Path;

use kr_core::config::{Config, ScreensaverBgMode};
#[cfg(feature = "software-render")]
use kr_core::lyrics::model::Line;
use kr_core::stage::Stage;
use kr_platform::{OverlayWindow, Platform, ScreensaverAction, ScreensaverWindow, WindowRect};

use crate::backend::RenderBackend;

pub(crate) struct ScreensaverHost {
    window: Option<Box<dyn ScreensaverWindow>>,
    pub(crate) open: bool,
    pub(crate) stage: Stage,
}

impl ScreensaverHost {
    pub(crate) fn new() -> Self {
        let mut stage = Stage::new(0x5A6E_C0DE_CAFE_1234);
        stage.screensaver = true;
        Self {
            window: None,
            open: false,
            stage,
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
        renderer: &mut RenderBackend,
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
        let (w, h) = win.size();
        let sf = win.scale_factor();
        // Reuse the main SoftwareRenderer so opening Stage never duplicates FontSystem (~46 MB).
        renderer.set_visible(false);
        renderer.resize(w, h, sf);
        self.stage.reset_layout();
        self.open = true;
        overlay.set_tray_screensaver_open(true);
    }

    pub(crate) fn close(
        &mut self,
        overlay: &mut dyn OverlayWindow,
        renderer: &mut RenderBackend,
        restore_size: (u32, u32, f32),
    ) {
        if let Some(ref mut win) = self.window {
            // Hide before exiting fullscreen so WM_SIZE from restoring bounds cannot flash or race.
            win.set_visible(false);
            win.set_fullscreen(false);
        }
        #[cfg(feature = "software-render")]
        renderer.clear_screensaver_cache();
        renderer.resize(restore_size.0, restore_size.1, restore_size.2);
        self.stage.reset_layout();
        self.open = false;
        overlay.set_tray_screensaver_open(false);
        kr_platform::current_platform().trim_memory();
    }

    pub(crate) fn toggle(
        &mut self,
        platform: &dyn Platform,
        overlay: &mut dyn OverlayWindow,
        renderer: &mut RenderBackend,
        restore_size: (u32, u32, f32),
        cfg: &Config,
    ) {
        if self.open {
            self.close(overlay, renderer, restore_size);
        } else {
            self.open(platform, overlay, renderer, cfg);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn handle_action(
        &mut self,
        action: ScreensaverAction,
        overlay: &mut dyn OverlayWindow,
        renderer: &mut RenderBackend,
        restore_size: (u32, u32, f32),
        cfg: &mut Config,
        cfg_path: &Path,
    ) -> bool {
        match action {
            ScreensaverAction::ToggleFullscreen => {
                if !self.open {
                    return false;
                }
                if let Some(ref mut win) = self.window {
                    let next = !win.is_fullscreen();
                    win.set_fullscreen(next);
                    let (w, h) = win.size();
                    let sf = win.scale_factor();
                    renderer.resize(w, h, sf);
                    self.stage.reset_layout();
                    return true;
                }
            }
            ScreensaverAction::ExitFullscreen => {
                if !self.open {
                    return false;
                }
                if let Some(ref mut win) = self.window {
                    win.set_fullscreen(false);
                    let (w, h) = win.size();
                    let sf = win.scale_factor();
                    renderer.resize(w, h, sf);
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
                #[cfg(feature = "software-render")]
                if cfg.screensaver.bg_mode != ScreensaverBgMode::Vinyl {
                    renderer.clear_vinyl_cache();
                }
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
            ScreensaverAction::InputExit | ScreensaverAction::Close | ScreensaverAction::Closed => {
                self.close(overlay, renderer, restore_size);
            }
            ScreensaverAction::Resized { width, height } => {
                if let Some(ref win) = self.window
                    && let Some((w, h)) = resolve_screensaver_resize(
                        self.open,
                        win.is_fullscreen(),
                        (width, height),
                        win.size(),
                    )
                {
                    let sf = win.scale_factor();
                    renderer.resize(w, h, sf);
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
        renderer: &mut RenderBackend,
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
        if let Some(win) = self.window.as_mut() {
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
    }
}

/// Ignores queued Screen Saver WM_SIZE events once closed so the shared overlay renderer keeps its monitor size.
fn resolve_screensaver_resize(
    open: bool,
    fullscreen: bool,
    event_size: (u32, u32),
    win_size: (u32, u32),
) -> Option<(u32, u32)> {
    if !open {
        return None;
    }
    let (w, h) = if fullscreen { win_size } else { event_size };
    (w > 0 && h > 0).then_some((w, h))
}

#[cfg(test)]
mod tests {
    use super::resolve_screensaver_resize;

    #[test]
    fn ignores_stale_screensaver_resize_when_closed_or_fullscreen() {
        assert_eq!(
            resolve_screensaver_resize(false, false, (1280, 720), (1280, 720)),
            None
        );
        assert_eq!(
            resolve_screensaver_resize(true, true, (1264, 681), (1920, 1080)),
            Some((1920, 1080))
        );
        assert_eq!(
            resolve_screensaver_resize(true, false, (1000, 700), (1280, 720)),
            Some((1000, 700))
        );
    }
}
