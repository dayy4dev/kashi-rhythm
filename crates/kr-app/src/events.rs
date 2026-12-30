use std::path::Path;
use std::process::Child;
use std::time::SystemTime;

use kr_core::config::Config;
use kr_core::ipc::{send_overlay_enabled, send_reload_signal};
use kr_core::lyrics::cache::cache_path;
use kr_core::lyrics::model::Line;
use kr_core::lyrics::offsets::{MAX_TRACK_OFFSET_SECS, MIN_TRACK_OFFSET_SECS, set_track_offset};
use kr_core::playback::NowPlaying;
use kr_core::profiles::{GameProfile, ProfileStore, capture_path};
use kr_core::stage::{RectF, Stage};
use kr_platform::{ForegroundMonitor, OverlayWindow, Platform, TrayAction, WindowRect};

use crate::actions::{file_mtime, handle_hotkey, spawn_settings_tab};
use crate::backend::RenderBackend;
use crate::screensaver::ScreensaverHost;

fn profile_display_name(exe_name: &str) -> String {
    exe_name
        .strip_suffix(".exe")
        .or_else(|| exe_name.strip_suffix(".EXE"))
        .unwrap_or(exe_name)
        .to_owned()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn capture_active_screen(
    dir: &Path,
    profiles_path: &Path,
    platform: &dyn Platform,
    foreground: &mut dyn ForegroundMonitor,
    profiles: &mut ProfileStore,
    last_profiles_mtime: &mut Option<SystemTime>,
    active_profile_key: &str,
    rect: WindowRect,
    stage: &mut Stage,
    now_h: f64,
) {
    let fg_now = foreground.current();
    let save_key = if !fg_now.exe_name.is_empty() && fg_now.fullscreen {
        if !profiles.jeux.contains_key(&fg_now.exe_name) {
            let display = profile_display_name(&fg_now.exe_name);
            profiles.jeux.insert(
                fg_now.exe_name.clone(),
                GameProfile {
                    name: display,
                    zones_interdites: profiles.jeu_inconnu.zones_interdites.clone(),
                    ..Default::default()
                },
            );
            let _ = profiles.save_atomic(profiles_path);
            *last_profiles_mtime = file_mtime(profiles_path);
        }
        fg_now.exe_name
    } else {
        active_profile_key.to_owned()
    };
    match platform.capture_screen(rect).and_then(|(cw, ch, rgba)| {
        let dest = capture_path(dir, &save_key);
        kr_render::cover::save_capture_jpeg(&dest, cw, ch, &rgba)
    }) {
        Ok(()) => stage.toast(format!("Captured: {save_key}"), now_h),
        Err(err) => stage.toast(format!("Capture failed: {err}"), now_h),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_hotkey(
    id: &str,
    dir: &Path,
    profiles_path: &Path,
    platform: &dyn Platform,
    foreground: &mut dyn ForegroundMonitor,
    profiles: &mut ProfileStore,
    last_profiles_mtime: &mut Option<SystemTime>,
    active_profile_key: &str,
    active_profile_name: &str,
    active_zones: &[(String, RectF)],
    track_opt: Option<&NowPlaying>,
    active_track_offset: &mut f32,
    rect: WindowRect,
    cfg: &mut Config,
    stage: &mut Stage,
    overlay: &mut dyn OverlayWindow,
    renderer: &mut RenderBackend,
    screensaver: &mut ScreensaverHost,
    overlay_visible: &mut bool,
    last_overlay_ipc: &mut Option<bool>,
    needs_redraw: &mut bool,
    zones_until: &mut f64,
    cur_scale: f32,
    now_h: f64,
) {
    let eff_s = cfg.scale * cur_scale;
    if id == "toggle" {
        *overlay_visible = !*overlay_visible;
        #[cfg(not(feature = "software-render"))]
        overlay.set_visible(*overlay_visible);
        renderer.set_visible(*overlay_visible && !screensaver.open);
        overlay.set_tray_visible_label(*overlay_visible);
        if !*overlay_visible {
            platform.trim_memory();
        }
        let _ = send_overlay_enabled(dir, *overlay_visible);
        *last_overlay_ipc = Some(*overlay_visible);
        stage.toast(
            if *overlay_visible {
                "Lyrics: Shown"
            } else {
                "Lyrics: Hidden"
            },
            now_h,
        );
        *needs_redraw = *overlay_visible;
    } else if id == "screensaver" {
        screensaver.toggle(
            platform,
            overlay,
            renderer,
            (rect.width, rect.height, cur_scale),
            cfg,
        );
        renderer.set_visible(*overlay_visible && !screensaver.open);
        *needs_redraw = true;
    } else if id == "refetch" {
        if let Some(track) = track_opt {
            let path = cache_path(&dir.join("cache"), &track.title, &track.artist);
            let _ = std::fs::remove_file(path);
            let _ = send_reload_signal(dir);
            stage.toast("Re-fetching lyrics...", now_h);
        } else {
            stage.toast("No active track", now_h);
        }
        *needs_redraw = true;
    } else if id == "earlier" || id == "later" {
        let delta = if id == "earlier" { 0.25_f32 } else { -0.25_f32 };
        if let Some(track) = track_opt.filter(|t| !t.title.trim().is_empty()) {
            let next = ((*active_track_offset + delta)
                .clamp(MIN_TRACK_OFFSET_SECS, MAX_TRACK_OFFSET_SECS)
                * 100.0)
                .round()
                / 100.0;
            *active_track_offset = next;
            let _ = set_track_offset(dir, &track.title, &track.artist, next);
            stage.toast(format!("Track Offset: {next:+.2}s"), now_h);
        } else {
            cfg.offset = ((cfg.offset + delta).clamp(-5.0, 5.0) * 100.0).round() / 100.0;
            stage.toast(format!("Global Offset: {:+.2}s", cfg.offset), now_h);
        }
        *needs_redraw = true;
    } else if id == "capture" {
        capture_active_screen(
            dir,
            profiles_path,
            platform,
            foreground,
            profiles,
            last_profiles_mtime,
            active_profile_key,
            rect,
            stage,
            now_h,
        );
        *needs_redraw = true;
    } else {
        handle_hotkey(
            id,
            cfg,
            stage,
            now_h,
            overlay,
            renderer,
            overlay_visible,
            needs_redraw,
            zones_until,
            active_profile_name,
            active_zones,
            eff_s,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_tray_action(
    action: TrayAction,
    dir: &Path,
    platform: &dyn Platform,
    cfg: &Config,
    local_lines: &[Line],
    pos_secs: f64,
    has_track: bool,
    now_secs: f64,
    restore_size: (u32, u32, f32),
    stage: &mut Stage,
    overlay: &mut dyn OverlayWindow,
    renderer: &mut RenderBackend,
    screensaver: &mut ScreensaverHost,
    settings_child: &mut Option<Child>,
    overlay_visible: &mut bool,
    last_overlay_ipc: &mut Option<bool>,
    sync_paused: &mut bool,
    preview_track_active: &mut bool,
    card_since: &mut Option<f64>,
    needs_redraw: &mut bool,
    should_quit: &mut bool,
) {
    match action {
        TrayAction::ToggleOverlay => {
            *overlay_visible = !*overlay_visible;
            #[cfg(not(feature = "software-render"))]
            overlay.set_visible(*overlay_visible);
            renderer.set_visible(*overlay_visible && !screensaver.open);
            overlay.set_tray_visible_label(*overlay_visible);
            let _ = send_overlay_enabled(dir, *overlay_visible);
            *last_overlay_ipc = Some(*overlay_visible);
            *needs_redraw = *overlay_visible;
        }
        TrayAction::ToggleSyncPause => {
            *sync_paused = !*sync_paused;
            overlay.set_tray_sync_paused(*sync_paused);
            stage.toast(
                if *sync_paused {
                    "Lyric sync paused"
                } else {
                    "Lyric sync resumed"
                },
                now_secs,
            );
            *needs_redraw = true;
        }
        TrayAction::CopyLyricLine => {
            if let Some(idx) = stage.line_to_show(local_lines, pos_secs)
                && let Some(line) = local_lines.get(idx)
            {
                let ok = overlay.copy_to_clipboard(&line.text);
                stage.toast(
                    if ok {
                        "Copied lyric line"
                    } else {
                        "Clipboard unavailable"
                    },
                    now_secs,
                );
            } else {
                stage.toast("No active lyric line", now_secs);
            }
            *needs_redraw = true;
        }
        TrayAction::OpenUpdate => spawn_settings_tab(settings_child, Some(dir), Some("updates")),
        TrayAction::OpenSettings => spawn_settings_tab(settings_child, Some(dir), None),
        TrayAction::ToggleScreensaver => {
            screensaver.toggle(platform, overlay, renderer, restore_size, cfg);
            renderer.set_visible(*overlay_visible && !screensaver.open);
            *needs_redraw = true;
        }
        TrayAction::PreviewNotch => {
            if !has_track {
                *preview_track_active = true;
            }
            *card_since = Some(now_secs);
            *needs_redraw = true;
        }
        TrayAction::ToggleAutoStart => {
            #[cfg(windows)]
            {
                let next = !kr_platform::windows::overlay::is_auto_start_enabled();
                match kr_platform::windows::overlay::set_auto_start_enabled(next) {
                    Ok(()) => stage.toast(
                        if next {
                            "Run on Startup enabled"
                        } else {
                            "Run on Startup disabled"
                        },
                        now_secs,
                    ),
                    Err(err) => stage.toast(err, now_secs),
                }
                *needs_redraw = true;
            }
        }
        TrayAction::Quit => *should_quit = true,
    }
}

#[cfg(test)]
mod tests {
    use super::profile_display_name;

    #[test]
    fn strips_exe_suffix_case_insensitively() {
        assert_eq!(profile_display_name("Valorant.exe"), "Valorant");
        assert_eq!(profile_display_name("FC27.EXE"), "FC27");
        assert_eq!(profile_display_name("CustomGame"), "CustomGame");
    }
}
