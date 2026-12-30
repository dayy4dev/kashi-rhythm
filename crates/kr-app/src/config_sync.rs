use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use kr_core::config::Config;
use kr_core::ipc::{read_overlay_enabled, read_preview_signal, read_reload_signal};
use kr_core::logs::log_line;
use kr_core::lyrics::offsets::get_track_offset;
use kr_core::playback::NowPlaying;
use kr_core::profiles::ProfileStore;
use kr_core::stage::{RectF, Stage};
use kr_platform::traits::resolve_hotkeys;
use kr_platform::{ForegroundMonitor, HotkeyManager, OverlayWindow, Platform};

use crate::actions::{file_mtime, select_monitor};
use crate::backend::RenderBackend;
use crate::discord::DiscordHandle;
use crate::media::SharedMedia;
use crate::screensaver::ScreensaverHost;

#[allow(clippy::too_many_arguments)]
pub(crate) fn poll_config_and_ipc(
    dir: &Path,
    cfg_path: &Path,
    profiles_path: &Path,
    platform: &dyn Platform,
    foreground: &mut dyn ForegroundMonitor,
    hotkeys: &mut dyn HotkeyManager,
    media_state: &Arc<Mutex<SharedMedia>>,
    track_opt: Option<&NowPlaying>,
    now_secs: f64,
    cfg: &mut Config,
    last_cfg_mtime: &mut Option<SystemTime>,
    profiles: &mut ProfileStore,
    last_profiles_mtime: &mut Option<SystemTime>,
    in_game: &mut bool,
    active_profile_key: &mut String,
    active_profile_name: &mut String,
    active_zones: &mut Vec<(String, RectF)>,
    zones_until: f64,
    cur_origin_x: &mut i32,
    cur_origin_y: &mut i32,
    cur_width: &mut u32,
    cur_height: &mut u32,
    cur_scale: &mut f32,
    stage: &mut Stage,
    overlay: &mut dyn OverlayWindow,
    renderer: &mut RenderBackend,
    screensaver: &mut ScreensaverHost,
    discord: &mut DiscordHandle,
    overlay_visible: &mut bool,
    last_preview_sig: &mut Option<String>,
    last_reload_sig: &mut Option<String>,
    last_overlay_ipc: &mut Option<bool>,
    active_track_offset: &mut f32,
    preview_track_active: &mut bool,
    card_since: &mut Option<f64>,
    needs_redraw: &mut bool,
) {
    if *overlay_visible && zones_until > now_secs {
        #[cfg(not(feature = "software-render"))]
        overlay.raise_topmost();
        renderer.raise_topmost();
    }

    let _ = in_game;
    let cur_prof_mtime = file_mtime(profiles_path);
    if cur_prof_mtime != *last_profiles_mtime {
        *last_profiles_mtime = cur_prof_mtime;
        *profiles = ProfileStore::load_or_create(profiles_path);
        let fg_now = foreground.current();
        let (pk, prof) =
            profiles.current_profile(&fg_now.exe_name, &fg_now.title, fg_now.fullscreen);
        *active_profile_key = pk.to_owned();
        *active_profile_name = prof.name.clone();
        *active_zones = prof.zone_rects(*cur_width as f32, *cur_height as f32);
        stage.zones = active_zones.iter().map(|(_, r)| *r).collect();
        if zones_until > now_secs {
            renderer.show_zones(active_zones, cfg.scale * *cur_scale);
        }
    }

    let cur_mtime = file_mtime(cfg_path);
    if cur_mtime != *last_cfg_mtime {
        *last_cfg_mtime = cur_mtime;
        let mut reloaded = Config::load_from_path(cfg_path);
        if !reloaded.translation.llm_api_key.trim().is_empty()
            && platform
                .set_secret(
                    kr_core::config::LLM_API_KEY_SECRET,
                    &reloaded.translation.llm_api_key,
                )
                .is_ok()
        {
            reloaded.translation.llm_api_key.clear();
            reloaded.translation.llm_key_rev = reloaded.translation.llm_key_rev.wrapping_add(1);
            let _ = reloaded.save_atomic(cfg_path);
            *last_cfg_mtime = file_mtime(cfg_path);
        }
        if reloaded != *cfg {
            let worker_changed = reloaded.romaji.enabled != cfg.romaji.enabled
                || reloaded.romaji.japanese != cfg.romaji.japanese
                || reloaded.romaji.korean != cfg.romaji.korean
                || reloaded.lang != cfg.lang
                || reloaded.translation.enabled != cfg.translation.enabled
                || reloaded.translation.target != cfg.translation.target
                || reloaded.translation.provider != cfg.translation.provider
                || reloaded.translation.llm_endpoint != cfg.translation.llm_endpoint
                || reloaded.translation.llm_mode != cfg.translation.llm_mode
                || reloaded.translation.llm_model != cfg.translation.llm_model
                || reloaded.translation.llm_key_rev != cfg.translation.llm_key_rev
                || reloaded.lyrics_source != cfg.lyrics_source
                || reloaded.liriqo != cfg.liriqo
                || reloaded.sources_blocked != cfg.sources_blocked
                || reloaded.sites_off != cfg.sites_off
                || reloaded.sites_other != cfg.sites_other;
            let screen_changed = reloaded.screen != cfg.screen;
            let template_changed = reloaded.edit_template != cfg.edit_template;
            let hotkeys_changed = reloaded.hotkeys != cfg.hotkeys;
            let discord_changed = reloaded.discord != cfg.discord;
            let layout_changed = reloaded.mode != cfg.mode
                || reloaded.edit_template != cfg.edit_template
                || reloaded.edit_allow_bottom != cfg.edit_allow_bottom
                || reloaded.edit_custom_pos != cfg.edit_custom_pos
                || (reloaded.edit_x - cfg.edit_x).abs() > 0.0005
                || (reloaded.edit_y - cfg.edit_y).abs() > 0.0005
                || (reloaded.block_scale - cfg.block_scale).abs() > 0.0005
                || (reloaded.paper_scale - cfg.paper_scale).abs() > 0.0005
                || (reloaded.editorial_scale - cfg.editorial_scale).abs() > 0.0005
                || reloaded.block_album != cfg.block_album
                || reloaded.block_color != cfg.block_color
                || reloaded.block_camera != cfg.block_camera
                || reloaded.block_pillars != cfg.block_pillars
                || reloaded.paper_washi != cfg.paper_washi
                || reloaded.paper_dark != cfg.paper_dark
                || reloaded.paper_translation_style != cfg.paper_translation_style
                || reloaded.font != cfg.font
                || reloaded.font_bold != cfg.font_bold
                || reloaded.romaji.bold != cfg.romaji.bold
                || reloaded.romaji.italic != cfg.romaji.italic
                || reloaded.translation.bold != cfg.translation.bold
                || reloaded.translation.italic != cfg.translation.italic
                || reloaded.position != cfg.position
                || reloaded.column_custom != cfg.column_custom
                || (reloaded.column_x - cfg.column_x).abs() > 0.0005
                || (reloaded.column_y - cfg.column_y).abs() > 0.0005
                || (reloaded.column_width - cfg.column_width).abs() > 0.0005
                || reloaded.stack != cfg.stack
                || screen_changed;
            *cfg = reloaded;
            if screen_changed {
                let (mx, my, mw, mh, ms) =
                    select_monitor(platform, &cfg.screen, *cur_width, *cur_height, *cur_scale);
                *cur_origin_x = mx;
                *cur_origin_y = my;
                *cur_width = mw;
                *cur_height = mh;
                *cur_scale = ms;
                renderer.set_origin(mx, my);
                if !screensaver.open {
                    renderer.resize(mw, mh, ms);
                }
                let fg_now = foreground.current();
                let (_, prof) =
                    profiles.current_profile(&fg_now.exe_name, &fg_now.title, fg_now.fullscreen);
                *active_zones = prof.zone_rects(*cur_width as f32, *cur_height as f32);
                stage.zones = active_zones.iter().map(|(_, r)| *r).collect();
            }
            if layout_changed {
                stage.reset_layout();
                screensaver.stage.reset_layout();
            }
            if template_changed {
                renderer.clear_inactive_template_caches(cfg.edit_template);
                platform.trim_memory();
            }
            if !cfg.card.enabled {
                renderer.clear_notch_cache();
            }
            if !cfg.romaji.enabled {
                kr_core::lyrics::romaji::evict_romaji_dicts();
                platform.trim_memory();
            } else {
                if !cfg.romaji.japanese {
                    kr_core::lyrics::romaji::evict_japanese_dict();
                }
                if !cfg.romaji.korean {
                    kr_core::lyrics::romaji::evict_korean_dict();
                }
            }
            screensaver.sync_config(cfg);
            if discord_changed {
                discord.sync_config(&cfg.discord);
            }
            overlay.set_tray_dark(cfg.settings_dark);
            if hotkeys_changed {
                let failed = hotkeys.bind(&resolve_hotkeys(&cfg.hotkeys));
                let _ = kr_core::ipc::write_hotkey_conflicts(dir, &failed);
                if !failed.is_empty() {
                    let msg = format!("Hotkeys unavailable: {}", failed.join(", "));
                    log_line(dir, "WARN", &msg);
                    stage.toast(msg, now_secs);
                } else {
                    stage.toast("Hotkeys updated", now_secs);
                }
            }
            if worker_changed && let Ok(mut guard) = media_state.lock() {
                guard.cfg = cfg.clone();
                guard.cfg_revision += 1;
            }
            *needs_redraw = true;
        }
    }

    let cur_preview_sig = read_preview_signal(dir);
    if cur_preview_sig != *last_preview_sig {
        *last_preview_sig = cur_preview_sig;
        if last_preview_sig.is_some() {
            if track_opt.is_none() {
                *preview_track_active = true;
            }
            *card_since = Some(now_secs);
            *needs_redraw = true;
        }
    }

    let cur_reload_sig = read_reload_signal(dir);
    if cur_reload_sig != *last_reload_sig {
        *last_reload_sig = cur_reload_sig;
        if last_reload_sig.is_some() {
            *active_track_offset =
                track_opt.map_or(0.0, |t| get_track_offset(dir, &t.title, &t.artist));
            if let Ok(mut guard) = media_state.lock() {
                guard.cfg_revision += 1;
            }
            *needs_redraw = true;
        }
    }

    let cur_overlay_ipc = read_overlay_enabled(dir);
    if cur_overlay_ipc != *last_overlay_ipc {
        *last_overlay_ipc = cur_overlay_ipc;
        if let Some(enabled) = cur_overlay_ipc
            && enabled != *overlay_visible
        {
            *overlay_visible = enabled;
            #[cfg(not(feature = "software-render"))]
            overlay.set_visible(*overlay_visible);
            renderer.set_visible(*overlay_visible && !screensaver.open);
            overlay.set_tray_visible_label(*overlay_visible);
            if !*overlay_visible {
                platform.trim_memory();
            }
            *needs_redraw = *overlay_visible;
        }
    }
}
