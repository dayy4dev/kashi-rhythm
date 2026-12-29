use std::fs;
use std::path::Path;
use std::process::{Child, Command};
use std::time::SystemTime;

use kr_core::config::{AnimationStyle, ColorMode, Config, DisplayMode};
use kr_core::ipc::send_settings_tab;
use kr_core::stage::{RectF, Stage};
use kr_platform::{OverlayWindow, Platform};

use crate::backend::RenderBackend;

pub(crate) fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

pub(crate) fn arg_value(args: &[String], flag: &str) -> Option<String> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == flag {
            return iter.next().cloned();
        }
    }
    None
}

pub(crate) fn spawn_settings_process(slot: &mut Option<Child>) {
    spawn_settings_tab(slot, None, None);
}

pub(crate) fn spawn_settings_tab(
    slot: &mut Option<Child>,
    data_dir: Option<&Path>,
    tab: Option<&str>,
) {
    if let Some(child) = slot.as_mut() {
        match child.try_wait() {
            Ok(None) => {
                if let (Some(dir), Some(name)) = (data_dir, tab) {
                    let _ = send_settings_tab(dir, name);
                }
                return;
            }
            Ok(Some(_)) | Err(_) => *slot = None,
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cmd = Command::new(exe);
        cmd.arg("--settings");
        if let Some(name) = tab {
            cmd.args(["--tab", name]);
        }
        if let Ok(child) = cmd.spawn() {
            *slot = Some(child);
        }
    }
}

pub(crate) fn cycle_mode(cfg: &mut Config) {
    cfg.mode = match cfg.mode {
        DisplayMode::Classic => DisplayMode::Edit,
        DisplayMode::Edit => DisplayMode::Typewriter,
        DisplayMode::Typewriter => DisplayMode::Classic,
    };
}

pub(crate) fn cycle_style(cfg: &mut Config) {
    cfg.style = match cfg.style {
        AnimationStyle::Kinetic => AnimationStyle::Karaoke,
        AnimationStyle::Karaoke => AnimationStyle::Simple,
        AnimationStyle::Simple => AnimationStyle::Kinetic,
    };
}

pub(crate) fn toggle_color(cfg: &mut Config) {
    cfg.color = match cfg.color {
        ColorMode::Album => ColorMode::White,
        ColorMode::White => ColorMode::Custom,
        ColorMode::Custom => ColorMode::Album,
    };
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_hotkey(
    id: &str,
    cfg: &mut Config,
    stage: &mut Stage,
    now_secs: f64,
    overlay: &mut dyn OverlayWindow,
    renderer: &mut RenderBackend,
    overlay_visible: &mut bool,
    needs_redraw: &mut bool,
    zones_until: &mut f64,
    active_profile_name: &str,
    active_zones: &[(String, RectF)],
    eff_scale: f32,
) {
    match id {
        "toggle" => {
            *overlay_visible = !*overlay_visible;
            #[cfg(not(feature = "software-render"))]
            overlay.set_visible(*overlay_visible);
            renderer.set_visible(*overlay_visible);
            overlay.set_tray_visible_label(*overlay_visible);
            stage.toast(
                if *overlay_visible {
                    "Lyrics: Shown"
                } else {
                    "Lyrics: Hidden"
                },
                now_secs,
            );
            *needs_redraw = *overlay_visible;
        }
        "mode" => {
            cycle_mode(cfg);
            stage.reset_layout();
            stage.toast(format!("Mode: {}", cfg.mode.as_str()), now_secs);
            *needs_redraw = true;
        }
        "color" => {
            toggle_color(cfg);
            stage.toast(format!("Color: {}", cfg.color.as_str()), now_secs);
            *needs_redraw = true;
        }
        "style" => {
            cycle_style(cfg);
            stage.toast(format!("Style: {}", cfg.style.as_str()), now_secs);
            *needs_redraw = true;
        }
        "earlier" => {
            cfg.offset += 0.25;
            stage.toast(format!("Offset: {:+.2}s", cfg.offset), now_secs);
            *needs_redraw = true;
        }
        "later" => {
            cfg.offset -= 0.25;
            stage.toast(format!("Offset: {:+.2}s", cfg.offset), now_secs);
            *needs_redraw = true;
        }
        "zones" => {
            *zones_until = now_secs + 3.0;
            renderer.show_zones(active_zones, eff_scale);
            let note = if cfg.mode == DisplayMode::Edit {
                ""
            } else {
                " - Edit mode only"
            };
            stage.toast(
                format!(
                    "Zones: {} ({}{})",
                    active_profile_name,
                    active_zones.len(),
                    note
                ),
                now_secs,
            );
            *needs_redraw = true;
        }
        "capture" => {}
        _ => {}
    }
}

pub(crate) fn select_monitor(
    platform: &dyn Platform,
    wanted_key: &str,
    fallback_w: u32,
    fallback_h: u32,
    fallback_scale: f32,
) -> (i32, i32, u32, u32, f32) {
    let mons = platform.monitors();
    if let Some(m) = if wanted_key.is_empty() {
        mons.iter().find(|m| m.primary).or_else(|| mons.first())
    } else {
        mons.iter()
            .find(|m| m.key == wanted_key)
            .or_else(|| mons.iter().find(|m| m.primary))
            .or_else(|| mons.first())
    } {
        (
            m.rect.x,
            m.rect.y,
            m.rect.width,
            m.rect.height,
            m.scale_factor,
        )
    } else {
        (0, 0, fallback_w, fallback_h, fallback_scale)
    }
}
