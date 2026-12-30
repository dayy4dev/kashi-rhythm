#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actions;
mod backend;
mod config_sync;
mod discord;
mod events;
mod media;
mod media_worker;
mod screensaver;

use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
use kr_core::animation::{LineMotion, compute_line_motion};
use kr_core::config::Config;
use kr_core::ipc::{
    default_data_dir, read_preview_signal, read_reload_signal, send_overlay_enabled,
    write_hotkey_conflicts,
};
use kr_core::logs::log_line;
use kr_core::lyrics::analysis::prepare_lines;
use kr_core::lyrics::model::Line;
use kr_core::lyrics::offsets::get_track_offset;
use kr_core::lyrics::romaji::{default_romaji_provider, fill_romaji_scripts};
use kr_core::notch::compute_notch_frame;
use kr_core::playback::PlaybackClock;
use kr_core::profiles::ProfileStore;
use kr_core::stage::{RectF, Stage};
use kr_platform::traits::resolve_hotkeys;
use kr_platform::{PlatformEvent, current_platform};
#[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
use kr_render::FrameInput;
use kr_render::NotchInput;

use crate::actions::{arg_value, file_mtime, select_monitor, spawn_settings_process};
use crate::backend::RenderBackend;
use crate::config_sync::poll_config_and_ipc;
use crate::discord::DiscordHandle;
use crate::events::{dispatch_hotkey, handle_tray_action};
use crate::media::SharedMedia;
use crate::media_worker::spawn_media_worker;
use crate::screensaver::ScreensaverHost;

const PREVIEW_TITLE: &str = "Kawaikutegomen (feat. capi)";
const PREVIEW_ARTIST: &str = "HoneyWorks";
const PREVIEW_DURATION_SECS: f64 = 248.0;
const PREVIEW_START_POS_SECS: f64 = 23.0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--settings") {
        let initial_tab = arg_value(&args, "--tab");
        let code = kr_ui::run_settings_panel_tab(initial_tab.as_deref());
        std::process::exit(code);
    }

    let open_settings_on_start = args.iter().any(|arg| arg == "--open-settings");
    let smoke_secs: Option<u64> = arg_value(&args, "--smoke-seconds").and_then(|v| v.parse().ok());
    let demo_line = arg_value(&args, "--demo-line");
    let demo_translation = arg_value(&args, "--demo-translation");
    let demo_romaji = args.iter().any(|arg| arg == "--demo-romaji");
    let preview_notch = args.iter().any(|arg| arg == "--preview-notch");
    let preview_update = arg_value(&args, "--preview-update");
    let platform = current_platform();

    let Some(_instance_guard) = platform.try_single_instance("KashiRhythm") else {
        eprintln!("Another instance of follow-the-lyrics is already running.");
        return;
    };

    let dir = default_data_dir();
    let cfg_path = dir.join("config.json");
    let mut cfg = Config::load_from_path(&cfg_path);
    if !cfg.translation.llm_api_key.trim().is_empty()
        && platform
            .set_secret(
                kr_core::config::LLM_API_KEY_SECRET,
                &cfg.translation.llm_api_key,
            )
            .is_ok()
    {
        cfg.translation.llm_api_key.clear();
        cfg.translation.llm_key_rev = cfg.translation.llm_key_rev.wrapping_add(1);
        let _ = cfg.save_atomic(&cfg_path);
    }
    let mut last_cfg_mtime = file_mtime(&cfg_path);
    let mut last_preview_sig = read_preview_signal(&dir);
    let mut last_reload_sig = read_reload_signal(&dir);
    let mut active_track_offset: f32 = 0.0;
    let mut sync_paused = false;
    let mut frozen_pos_secs: f64 = 0.0;
    let update_tag_slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    if cfg.auto_update_check {
        let slot = Arc::clone(&update_tag_slot);
        let _ = thread::Builder::new()
            .name("kr-tray-update".to_owned())
            .spawn(move || {
                if let kr_core::updater::UpdateStatus::Available(info) =
                    kr_core::updater::check_latest_release()
                    && let Ok(mut g) = slot.lock()
                {
                    *g = Some(info.tag);
                }
            });
    }
    let _ = send_overlay_enabled(&dir, true);
    let mut last_overlay_ipc = Some(true);
    if demo_translation.is_some() {
        cfg.translation.enabled = true;
    }
    if demo_romaji {
        cfg.romaji.enabled = true;
    }

    #[cfg(feature = "software-render")]
    let mut overlay = match platform.create_event_host("Kashi Rhythm Overlay") {
        Ok(win) => win,
        Err(err) => {
            eprintln!("Failed to create event host window: {err}");
            std::process::exit(1);
        }
    };
    #[cfg(not(feature = "software-render"))]
    let mut overlay = match platform.create_overlay("Kashi Rhythm Overlay") {
        Ok(win) => win,
        Err(err) => {
            eprintln!("Failed to create overlay window: {err}");
            std::process::exit(1);
        }
    };
    if let Err(err) = overlay.attach_tray("Kashi Rhythm") {
        log_line(&dir, "WARN", &format!("Tray icon warning: {err}"));
        eprintln!("Tray icon warning: {err}");
    }
    overlay.set_tray_dark(cfg.settings_dark);
    if let Some(tag) = preview_update.as_deref() {
        overlay.set_tray_update(Some(tag));
    }
    if let Some((iw, ih, irgba)) =
        kr_render::cover::decode_thumbnail_rgba(include_bytes!("../../../assets/icon_64.png"), 64)
    {
        overlay.set_tray_app_icon(iw, ih, irgba);
    }
    #[cfg(windows)]
    if cfg.auto_start && !kr_platform::windows::overlay::is_auto_start_enabled() {
        let _ = kr_platform::windows::overlay::set_auto_start_enabled(true);
    }

    let (width, height) = overlay.size();
    let scale = overlay.scale_factor();
    let mut renderer =
        match RenderBackend::new(platform.as_ref(), overlay.as_ref(), width, height, scale) {
            Ok(r) => r,
            Err(err) => {
                eprintln!("Failed to initialize renderer: {err}");
                std::process::exit(1);
            }
        };

    let mut hotkeys = platform.create_hotkey_manager();
    let failed_hotkeys = hotkeys.bind(&resolve_hotkeys(&cfg.hotkeys));
    let mut foreground = platform.create_foreground_monitor();
    let mut beat_listener = if demo_line.is_none() {
        match platform.create_beat_listener() {
            Ok(b) => Some(b),
            Err(err) => {
                log_line(&dir, "WARN", &format!("Audio beat listener warning: {err}"));
                eprintln!("Audio beat listener warning: {err}");
                None
            }
        }
    } else {
        None
    };
    let mut beat_count = 0u64;

    let media_state = Arc::new(Mutex::new(SharedMedia {
        track: None,
        track_at: Instant::now(),
        lines: Vec::new(),
        cover_bytes: None,
        cover_revision: 0,
        track_revision: 0,
        cfg: cfg.clone(),
        cfg_revision: 0,
        enrich_gen: 0,
        upgrading: false,
        sources: Vec::new(),
        error: None,
    }));
    let media_running = Arc::new(AtomicBool::new(true));
    let media_wake = Arc::new((Mutex::new(()), std::sync::Condvar::new()));
    let media_state_bg = Arc::clone(&media_state);
    let media_running_bg = Arc::clone(&media_running);
    let media_wake_bg = Arc::clone(&media_wake);
    let cache_dir = dir.join("cache");
    let skip_smtc = demo_line.is_some();

    let smtc_thread = (!skip_smtc)
        .then(|| spawn_media_worker(media_state_bg, media_running_bg, media_wake_bg, cache_dir))
        .flatten();
    let mut discord = DiscordHandle::new(dir.clone());
    if !skip_smtc {
        discord.sync_config(&cfg.discord);
    }

    let demo_storage = demo_line.map(|text| {
        let mut line = Line::new(0.0, text);
        // Keep demo previews visible indefinitely instead of fading out via done_fade.
        line.end_secs = Some(86_400.0);
        if let Some(tr) = demo_translation {
            line.translation = tr;
        }
        if cfg.romaji.enabled {
            let romaji = default_romaji_provider();
            fill_romaji_scripts(
                std::slice::from_mut(&mut line),
                romaji.as_ref(),
                cfg.romaji.japanese,
                cfg.romaji.korean,
            );
            println!(
                "DEMO_ROMAJI full=\"{}\" spans={:?}",
                line.romaji,
                line.romaji_spans
                    .iter()
                    .map(|sp| (&line.text[sp.byte_start..sp.byte_end], &sp.reading))
                    .collect::<Vec<_>>()
            );
        }
        line
    });

    let started = Instant::now();
    let mut clock = PlaybackClock::new(0.0);
    let mut stage = Stage::default();
    let mut screensaver = ScreensaverHost::new();
    let mut local_lines: Vec<Line> = if let Some(ref d) = demo_storage {
        vec![d.clone()]
    } else {
        Vec::new()
    };
    let mut local_rev = 0u64;
    let mut local_cover_rev = 0u64;
    let mut last_active_idx: Option<usize> = None;
    #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
    let mut line_started_at = 0.0_f64;
    let mut last_tick_secs = 0.0_f64;
    let mut overlay_alpha = if demo_storage.is_some() {
        1.0_f32
    } else {
        0.0_f32
    };
    let (init_x, init_y, init_w, init_h, init_scale) =
        select_monitor(platform.as_ref(), &cfg.screen, width, height, scale);
    renderer.set_origin(init_x, init_y);
    renderer.resize(init_w, init_h, init_scale);
    let mut cur_origin_x = init_x;
    let mut cur_origin_y = init_y;
    let mut cur_width = init_w;
    let mut cur_height = init_h;
    let mut cur_scale = init_scale;
    let mut overlay_visible = true;
    let mut needs_redraw = true;
    let mut prev_stage_animating = false;
    let mut prev_alpha_fading = false;
    let mut prev_notch_visible = false;
    let mut settings_child: Option<Child> = None;
    let mut last_notch_draw_secs = -1.0_f64;
    let mut last_notch_prog_sec = -1i64;
    let mut last_tray_progress = -1.0_f32;
    let mut last_tray_playing = false;
    let mut last_ipc_poll_secs = -1.0_f64;
    #[cfg(feature = "software-render")]
    let mut last_idle_check_secs = -1.0_f64;
    let mut last_trim_secs = -10.0_f64;
    let mut prev_playing = false;
    let mut startup_trimmed = false;
    let mut card_since: Option<f64> = preview_notch.then_some(0.0);
    let mut last_notch_track_key: Option<String> = None;
    let mut preview_track_active = preview_notch;
    let profiles_path = dir.join("profiles.json");
    let mut profiles = ProfileStore::load_or_create(&profiles_path);
    let mut last_profiles_mtime = file_mtime(&profiles_path);
    let init_fg = foreground.current();
    let mut in_game = init_fg.fullscreen;
    let (init_pk, init_prof) =
        profiles.current_profile(&init_fg.exe_name, &init_fg.title, init_fg.fullscreen);
    let mut active_profile_key = init_pk.to_owned();
    let mut active_profile_name = init_prof.name.clone();
    let mut active_zones = init_prof.zone_rects(cur_width as f32, cur_height as f32);
    stage.zones = active_zones.iter().map(|(_, r)| *r).collect();
    let mut zones_until = -1.0_f64;
    if !local_lines.is_empty() {
        let wl = prepare_lines(&mut local_lines, "", "");
        stage.reset_track(wl);
    }

    let start_msg = format!(
        "follow-the-lyrics v{} | platform={} | renderer={} | alpha={} | beat={} | size={}x{}@{:.2}x | preview_notch={}",
        env!("CARGO_PKG_VERSION"),
        platform.name(),
        renderer.backend_name(),
        renderer.alpha_label(),
        if beat_listener.is_some() {
            "wasapi"
        } else {
            "off"
        },
        width,
        height,
        scale,
        preview_notch
    );
    log_line(&dir, "INFO", &start_msg);
    println!("{start_msg}");
    let _ = write_hotkey_conflicts(&dir, &failed_hotkeys);
    if !failed_hotkeys.is_empty() {
        let msg = format!("Hotkeys already in use by another app: {failed_hotkeys:?}");
        log_line(&dir, "WARN", &msg);
        eprintln!("{msg}");
    }
    if open_settings_on_start && smoke_secs.is_none() && demo_storage.is_none() {
        spawn_settings_process(&mut settings_child);
    }

    loop {
        let now_secs = started.elapsed().as_secs_f64();
        let dt = (now_secs - last_tick_secs).clamp(0.0, 0.1) as f32;
        last_tick_secs = now_secs;

        if zones_until > 0.0 && now_secs >= zones_until {
            zones_until = -1.0;
            renderer.hide_zones();
        }

        if let Some(ref mut listener) = beat_listener
            && let Some(strength) = listener.poll_beat()
        {
            stage.trigger_beat(strength, now_secs, cfg.beat);
            if cfg.beat {
                beat_count += 1;
                if cfg.beat_text {
                    needs_redraw = true;
                }
            }
        }

        let (track_opt, track_at, rev_changed) = if demo_storage.is_some() {
            (None, started, false)
        } else if let Ok(mut guard) = media_state.lock() {
            let changed = guard.track_revision != local_rev;
            if guard.cover_revision != local_cover_rev {
                local_cover_rev = guard.cover_revision;
                let raw_cover = guard.cover_bytes.take();
                #[cfg(feature = "software-render")]
                {
                    let decoded = raw_cover
                        .as_deref()
                        .and_then(kr_render::cover::DecodedCover::decode)
                        .map(Arc::new);
                    if let Some(ref d) = decoded {
                        let (cw, ch, rgba) = d.thumbnail_64();
                        let (acc, btn, deep) =
                            kr_render::colors::album_accent_triplet(Some(d.palette[0]));
                        overlay.set_tray_cover(Some((cw, ch, rgba)));
                        overlay.set_tray_accent(acc, btn, deep);
                    } else {
                        let (acc, btn, deep) = kr_render::colors::IDLE_ACCENT_TRIPLET;
                        overlay.set_tray_cover(None);
                        overlay.set_tray_accent(acc, btn, deep);
                    }
                    renderer.set_decoded_cover(decoded, cfg.card.blur_radius);
                }
                #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
                {
                    renderer.set_cover(raw_cover.as_deref(), cfg.card.blur_radius);
                    if let Some((cw, ch, rgba, primary)) = raw_cover
                        .as_deref()
                        .and_then(|bytes| kr_render::cover::decode_cover_thumb(bytes, 64))
                    {
                        let (acc, btn, deep) =
                            kr_render::colors::album_accent_triplet(Some(primary));
                        overlay.set_tray_cover(Some((cw, ch, rgba)));
                        overlay.set_tray_accent(acc, btn, deep);
                    } else {
                        let (acc, btn, deep) = kr_render::colors::IDLE_ACCENT_TRIPLET;
                        overlay.set_tray_cover(None);
                        overlay.set_tray_accent(acc, btn, deep);
                    }
                }
                drop(raw_cover);
                if now_secs - last_trim_secs >= 3.0 {
                    platform.trim_memory();
                    last_trim_secs = now_secs;
                }
                needs_redraw = true;
            }
            if changed {
                local_lines = guard.lines.clone();
                let (title, artist) = guard
                    .track
                    .as_ref()
                    .map_or(("", ""), |t| (t.title.as_str(), t.artist.as_str()));
                let word_lines = prepare_lines(&mut local_lines, title, artist);
                active_track_offset = if title.is_empty() {
                    0.0
                } else {
                    get_track_offset(&dir, title, artist)
                };
                overlay.set_tray_track(title, artist);
                if guard.track.is_none() {
                    let (acc, btn, deep) = kr_render::colors::IDLE_ACCENT_TRIPLET;
                    overlay.set_tray_cover(None);
                    overlay.set_tray_accent(acc, btn, deep);
                }
                stage.reset_track(word_lines.clone());
                screensaver.stage.reset_track(word_lines);
                local_rev = guard.track_revision;
                last_active_idx = None;
                if let Some(ref tr) = guard.track {
                    let next_key = tr.cache_key();
                    if last_notch_track_key.as_deref() != Some(next_key.as_str()) {
                        last_notch_track_key = Some(next_key);
                        preview_track_active = false;
                        card_since = Some(now_secs);
                    }
                } else if !preview_track_active {
                    last_notch_track_key = None;
                    card_since = None;
                }
                needs_redraw = true;
            }
            (guard.track.clone(), guard.track_at, changed)
        } else {
            (None, started, false)
        };

        let (duration_secs, playing) = if let Some(ref np) = track_opt {
            let at_secs = track_at.saturating_duration_since(started).as_secs_f64();
            if rev_changed {
                clock.reset(np.position_secs, np.playing, at_secs, np.speed as f64);
            } else {
                clock.sync(
                    np.position_secs,
                    np.playing,
                    at_secs,
                    now_secs,
                    np.speed as f64,
                    (np.duration_secs > 0.0).then_some(np.duration_secs),
                );
            }
            (np.duration_secs, np.playing)
        } else if preview_track_active {
            (PREVIEW_DURATION_SECS, true)
        } else {
            (0.0, false)
        };
        let stage_end = (duration_secs > 0.0)
            .then_some((duration_secs + cfg.offset as f64 + active_track_offset as f64).max(0.0));
        stage.track_duration_secs = stage_end;
        screensaver.stage.track_duration_secs = stage_end;

        let raw_pos_secs = if track_opt.is_some() {
            (clock.position(now_secs) + cfg.offset as f64 + active_track_offset as f64).max(0.0)
        } else if demo_storage.is_some() {
            now_secs
        } else if preview_track_active {
            (PREVIEW_START_POS_SECS + card_since.map_or(0.0, |t0| now_secs - t0))
                .min(PREVIEW_DURATION_SECS)
        } else {
            0.0
        };
        if !sync_paused {
            frozen_pos_secs = raw_pos_secs;
        }
        let pos_secs = if sync_paused {
            frozen_pos_secs
        } else {
            raw_pos_secs
        };
        if !skip_smtc {
            let discord_pos = if track_opt.is_some() {
                clock.position(now_secs).max(0.0)
            } else {
                0.0
            };
            discord.update_track(track_opt.as_ref(), discord_pos);
        }
        if let Ok(mut guard) = update_tag_slot.lock()
            && let Some(tag) = guard.take()
        {
            overlay.set_tray_update(Some(&tag));
        }
        let tray_frac = if track_opt.is_some() && duration_secs > 0.0 {
            (pos_secs / duration_secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let tray_playing = track_opt.is_some() && playing;
        if rev_changed
            || tray_playing != last_tray_playing
            || (tray_frac - last_tray_progress).abs() >= 0.005
        {
            last_tray_playing = tray_playing;
            last_tray_progress = tray_frac;
            overlay.set_tray_playback(tray_frac, tray_playing);
        }
        let notch_pos_secs = if preview_track_active && track_opt.is_none() {
            (PREVIEW_START_POS_SECS + card_since.map_or(0.0, |t0| now_secs - t0))
                .min(PREVIEW_DURATION_SECS)
        } else {
            pos_secs
        };
        #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
        let eff_scale = cfg.scale * cur_scale;
        let lyric_scale = cfg.effective_edit_scale() * cur_scale;
        let main_lh = (34.0 * lyric_scale).max(11.0) * 1.05;
        let active_idx = if demo_storage.is_some() {
            Some(0)
        } else {
            stage.line_to_show(&local_lines, pos_secs)
        };
        if active_idx != last_active_idx || (active_idx.is_some() && stage.cur.is_none()) {
            last_active_idx = active_idx;
            #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
            {
                line_started_at = now_secs;
            }
            let card_rect_est = (cfg.card.enabled
                && (cfg.card.always_show
                    || card_since.is_some_and(|t0| ((now_secs - t0) as f32) < cfg.card.duration)))
            .then(|| {
                let notch_scale = cfg.card.scale * cur_scale;
                let w = (350.0 * notch_scale)
                    .min((cur_width as f32 - 40.0 * notch_scale).max(220.0 * notch_scale));
                RectF::new((cur_width as f32 - w) * 0.5, 0.0, w, 108.0 * notch_scale)
            });
            #[cfg(feature = "software-render")]
            stage.advance(
                &local_lines,
                active_idx,
                now_secs,
                cur_width as f32,
                cur_height as f32,
                lyric_scale,
                main_lh,
                &cfg,
                card_rect_est,
                in_game,
                |line, maxw| renderer.measure_block(&cfg, lyric_scale, line, maxw),
            );
            #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
            stage.advance(
                &local_lines,
                active_idx,
                now_secs,
                cur_width as f32,
                cur_height as f32,
                lyric_scale,
                main_lh,
                &cfg,
                card_rect_est,
                in_game,
                |line, _| (line.text.chars().count() as f32 * 22.0, main_lh),
            );
            needs_redraw = true;
        }

        stage.tick_particles_with_exit(dt, pos_secs, now_secs, cfg.effective_exit_secs());
        if screensaver.open {
            screensaver.stage.tick_particles(dt, pos_secs, now_secs);
        }

        let (notch_title, notch_artist) = if let Some(ref np) = track_opt {
            (np.title.as_str(), np.artist.as_str())
        } else if preview_track_active {
            (PREVIEW_TITLE, PREVIEW_ARTIST)
        } else {
            ("", "")
        };
        let notch_visible =
            if cfg.card.enabled && (!notch_title.is_empty() || !notch_artist.is_empty()) {
                if let Some(t0) = card_since {
                    let elapsed = (now_secs - t0) as f32;
                    if cfg.card.always_show || elapsed < cfg.card.duration {
                        true
                    } else {
                        card_since = None;
                        preview_track_active = false;
                        needs_redraw = true;
                        false
                    }
                } else if cfg.card.always_show {
                    card_since = Some(now_secs);
                    true
                } else {
                    false
                }
            } else {
                false
            };

        if let Some(ref mut listener) = beat_listener {
            listener.set_active(cfg.beat && playing && (overlay_visible || screensaver.open));
        }
        if prev_playing && !playing && now_secs - last_trim_secs >= 1.5 {
            platform.trim_memory();
            last_trim_secs = now_secs;
        }
        prev_playing = playing;
        if !startup_trimmed && now_secs >= 6.0 {
            platform.trim_memory();
            startup_trimmed = true;
            last_trim_secs = now_secs;
        }

        let want_lyrics = overlay_visible
            && (demo_storage.is_some()
                || (track_opt.is_some() && playing && !local_lines.is_empty())
                || notch_visible
                || stage.toast_active(now_secs));
        let target_alpha = if want_lyrics { 1.0_f32 } else { 0.0_f32 };
        let alpha_prev = overlay_alpha;
        overlay_alpha += (target_alpha - overlay_alpha)
            * (1.0 - (-dt * if want_lyrics { 8.0 } else { 4.0 }).exp());
        let alpha_fading = (target_alpha - overlay_alpha).abs() > 0.002
            || (overlay_alpha - alpha_prev).abs() > 0.001;
        let alpha_settled = prev_alpha_fading && !alpha_fading;
        prev_alpha_fading = alpha_fading;
        let stage_animating = if demo_storage.is_some() {
            now_secs < 1.5 || stage.toast_active(now_secs)
        } else {
            (overlay_visible && stage.is_animating(&local_lines, now_secs, pos_secs, &cfg))
                || (screensaver.open
                    && (screensaver
                        .stage
                        .is_animating(&local_lines, now_secs, pos_secs, &cfg)
                        || (cfg.screensaver.bg_mode == kr_core::config::ScreensaverBgMode::Vinyl
                            && playing)))
        };
        let stage_settled = prev_stage_animating && !stage_animating;
        prev_stage_animating = stage_animating;
        let notch_state_changed = notch_visible != prev_notch_visible;
        prev_notch_visible = notch_visible;
        let notch_elapsed = card_since.map_or(0.0, |t0| (now_secs - t0).max(0.0));
        let notch_morphing = notch_visible
            && (notch_elapsed < 0.5
                || (!cfg.card.always_show
                    && notch_elapsed > (cfg.card.duration - 0.55).max(0.0) as f64));
        let notch_prog_sec = notch_pos_secs.floor() as i64;
        let notch_interval = if notch_morphing { 0.032 } else { 0.050 };
        let notch_due = notch_visible
            && ((playing && now_secs - last_notch_draw_secs >= notch_interval)
                || notch_prog_sec != last_notch_prog_sec);
        let redraw_lyrics =
            needs_redraw || stage_animating || stage_settled || alpha_fading || alpha_settled;
        let redraw_notch = needs_redraw || notch_state_changed || notch_due;

        #[cfg(feature = "software-render")]
        {
            if !screensaver.open
                && cfg.screensaver.auto_idle_mins > 0
                && playing
                && now_secs - last_idle_check_secs >= 1.0
            {
                last_idle_check_secs = now_secs;
                if platform.system_idle_secs() >= cfg.screensaver.auto_idle_mins as u64 * 60 {
                    screensaver.open(platform.as_ref(), overlay.as_mut(), &mut renderer, &cfg);
                }
            }
            if screensaver.open && (redraw_lyrics || redraw_notch || playing) {
                let beat_pulse = if cfg.beat {
                    stage.beat_pulse(now_secs)
                } else {
                    0.0
                };
                let (ss_title, ss_artist) = track_opt
                    .as_ref()
                    .map_or(("", ""), |t| (t.title.as_str(), t.artist.as_str()));
                screensaver.render_if_open(
                    platform.as_ref(),
                    &mut renderer,
                    &cfg,
                    &local_lines,
                    now_secs,
                    pos_secs,
                    ss_title,
                    ss_artist,
                    beat_pulse,
                );
            }
        }

        if (redraw_lyrics || redraw_notch) && overlay_visible && !screensaver.open {
            if redraw_notch {
                last_notch_draw_secs = now_secs;
                last_notch_prog_sec = notch_prog_sec;
            }
            let notch_scale = cfg.card.scale * cur_scale;
            let notch_in = notch_visible.then(|| {
                let elapsed = (now_secs - card_since.unwrap_or(now_secs)) as f32;
                let frame = compute_notch_frame(
                    cur_width as f32,
                    notch_scale,
                    cfg.card.duration,
                    cfg.card.always_show,
                    elapsed,
                );
                NotchInput {
                    frame,
                    title: notch_title,
                    artist: notch_artist,
                    now_secs: now_secs as f32,
                }
            });
            let card_rect = notch_visible.then(|| {
                let w = (350.0 * notch_scale)
                    .min((cur_width as f32 - 40.0 * notch_scale).max(220.0 * notch_scale));
                RectF::new((cur_width as f32 - w) * 0.5, 0.0, w, 108.0 * notch_scale)
            });
            #[cfg(feature = "software-render")]
            {
                let beat_pulse = if cfg.beat {
                    stage.beat_pulse(now_secs)
                } else {
                    0.0
                };
                renderer.render_stage(
                    &cfg,
                    &local_lines,
                    &mut stage,
                    now_secs,
                    pos_secs,
                    overlay_alpha,
                    card_rect,
                    notch_in.as_ref(),
                    notch_pos_secs,
                    duration_secs,
                    playing,
                    beat_pulse,
                    redraw_lyrics,
                    redraw_notch,
                );
            }
            #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
            {
                let _ = card_rect;
                let active_line_ref = active_idx.and_then(|i| local_lines.get(i));
                let line_motion = if let Some(line) = active_line_ref {
                    compute_line_motion(
                        line,
                        cfg.mode,
                        cfg.style,
                        (now_secs - line_started_at) as f32,
                        pos_secs,
                        playing || demo_storage.is_some(),
                        eff_scale,
                    )
                } else {
                    LineMotion {
                        opacity: 1.0,
                        offset_y_px: 0.0,
                        revealed_chars: None,
                        sung_chars: None,
                        animating: false,
                    }
                };
                let input = FrameInput {
                    config: &cfg,
                    active_line: active_line_ref,
                    line_motion,
                    notch: notch_in,
                    position_secs: pos_secs,
                    duration_secs,
                    playing,
                    beat_pulse: stage.beat_pulse(now_secs),
                };
                if let Err(err) = renderer.render(&input) {
                    eprintln!("Render error: {err}");
                }
            }
            needs_redraw = false;
        }

        if let Some(limit) = smoke_secs
            && started.elapsed() >= Duration::from_secs(limit)
        {
            let fg = foreground.current();
            let ram_mb = platform.process_memory_mb().unwrap_or(0.0);
            let (track_summary, line_count, sources, smtc_err) = media_state
                .lock()
                .map(|g| {
                    let t = g
                        .track
                        .as_ref()
                        .map(|n| format!("{} - {} ({:?})", n.artist, n.title, n.playing))
                        .unwrap_or_else(|| "none".to_owned());
                    (t, g.lines.len(), g.sources.clone(), g.error.clone())
                })
                .unwrap_or_else(|_| ("lock-error".to_owned(), 0, Vec::new(), None));
            println!(
                "SMOKE_OK elapsed={:.2}s ram_mb={:.2} frames={} beats={} lyrics_lines={} fg={} fullscreen={} smtc_track=\"{}\" smtc_sources={:?} smtc_err={:?}",
                started.elapsed().as_secs_f32(),
                ram_mb,
                renderer.frame_count(),
                beat_count,
                line_count,
                fg.exe_name,
                fg.fullscreen,
                track_summary,
                sources,
                smtc_err
            );
            break;
        }

        // Animate stage transitions at ~60 FPS; pace steady notch waveform at ~20 FPS.
        let vinyl_active = screensaver.open
            && cfg.screensaver.bg_mode == kr_core::config::ScreensaverBgMode::Vinyl
            && playing;
        let frame_ms = (started.elapsed().as_secs_f64() - now_secs).max(0.0) * 1000.0;
        let pace = |target: u32| Some((target as f64 - frame_ms).round().max(1.0) as u32);
        let wait_ms = if vinyl_active {
            pace(22)
        } else if stage_animating || (overlay_visible && alpha_fading) {
            pace(16)
        } else if overlay_visible && notch_morphing {
            pace(33)
        } else if overlay_visible && notch_visible && playing {
            pace(50)
        } else if overlay_visible && playing && !local_lines.is_empty() {
            pace(120)
        } else {
            Some(500)
        };
        let events = overlay.wait_events(wait_ms);
        let mut should_quit = false;

        for event in events {
            match event {
                PlatformEvent::Resized {
                    width,
                    height,
                    scale_factor,
                } => {
                    if width > 0 && height > 0 {
                        cur_width = width;
                        cur_height = height;
                    }
                    cur_scale = scale_factor;
                    if !screensaver.open {
                        renderer.resize(cur_width, cur_height, cur_scale);
                    }
                    let fg_now = foreground.current();
                    let (_, prof) = profiles.current_profile(
                        &fg_now.exe_name,
                        &fg_now.title,
                        fg_now.fullscreen,
                    );
                    active_zones = prof.zone_rects(cur_width as f32, cur_height as f32);
                    stage.zones = active_zones.iter().map(|(_, r)| *r).collect();
                    needs_redraw = true;
                }
                PlatformEvent::RedrawRequested => {
                    needs_redraw = true;
                }
                PlatformEvent::ForegroundChanged => {
                    if overlay_visible {
                        #[cfg(not(feature = "software-render"))]
                        overlay.raise_topmost();
                        renderer.raise_topmost();
                    }
                    let fg_now = foreground.current();
                    in_game = fg_now.fullscreen;
                    let (pk, prof) = profiles.current_profile(
                        &fg_now.exe_name,
                        &fg_now.title,
                        fg_now.fullscreen,
                    );
                    if pk != active_profile_key {
                        active_profile_key = pk.to_owned();
                        active_profile_name = prof.name.clone();
                        active_zones = prof.zone_rects(cur_width as f32, cur_height as f32);
                        stage.zones = active_zones.iter().map(|(_, r)| *r).collect();
                        stage.reset_layout();
                        needs_redraw = true;
                        if zones_until > started.elapsed().as_secs_f64() {
                            renderer.show_zones(&active_zones, cfg.scale * cur_scale);
                        }
                    }
                }
                PlatformEvent::HotkeyPressed(id) => {
                    let now_h = started.elapsed().as_secs_f64();
                    let rect = kr_platform::WindowRect {
                        x: cur_origin_x,
                        y: cur_origin_y,
                        width: cur_width,
                        height: cur_height,
                    };
                    dispatch_hotkey(
                        &id,
                        &dir,
                        &profiles_path,
                        platform.as_ref(),
                        foreground.as_mut(),
                        &mut profiles,
                        &mut last_profiles_mtime,
                        &active_profile_key,
                        &active_profile_name,
                        &active_zones,
                        track_opt.as_ref(),
                        &mut active_track_offset,
                        rect,
                        &mut cfg,
                        &mut stage,
                        overlay.as_mut(),
                        &mut renderer,
                        &mut screensaver,
                        &mut overlay_visible,
                        &mut last_overlay_ipc,
                        &mut needs_redraw,
                        &mut zones_until,
                        cur_scale,
                        now_h,
                    );
                }
                PlatformEvent::Tray(action) => {
                    handle_tray_action(
                        action,
                        &dir,
                        platform.as_ref(),
                        &cfg,
                        &local_lines,
                        pos_secs,
                        track_opt.is_some(),
                        started.elapsed().as_secs_f64(),
                        (cur_width, cur_height, cur_scale),
                        &mut stage,
                        overlay.as_mut(),
                        &mut renderer,
                        &mut screensaver,
                        &mut settings_child,
                        &mut overlay_visible,
                        &mut last_overlay_ipc,
                        &mut sync_paused,
                        &mut preview_track_active,
                        &mut card_since,
                        &mut needs_redraw,
                        &mut should_quit,
                    );
                }
                PlatformEvent::Screensaver(action) => {
                    let was_open = screensaver.open;
                    if screensaver.handle_action(
                        action,
                        overlay.as_mut(),
                        &mut renderer,
                        (cur_width, cur_height, cur_scale),
                        &mut cfg,
                        &cfg_path,
                    ) {
                        needs_redraw = true;
                    }
                    if screensaver.open != was_open {
                        renderer.set_visible(overlay_visible && !screensaver.open);
                        needs_redraw = true;
                    }
                }
                PlatformEvent::Quit => should_quit = true,
            }
        }

        while let Some(id) = hotkeys.poll_pressed() {
            let now_h = started.elapsed().as_secs_f64();
            let rect = kr_platform::WindowRect {
                x: cur_origin_x,
                y: cur_origin_y,
                width: cur_width,
                height: cur_height,
            };
            dispatch_hotkey(
                &id,
                &dir,
                &profiles_path,
                platform.as_ref(),
                foreground.as_mut(),
                &mut profiles,
                &mut last_profiles_mtime,
                &active_profile_key,
                &active_profile_name,
                &active_zones,
                track_opt.as_ref(),
                &mut active_track_offset,
                rect,
                &mut cfg,
                &mut stage,
                overlay.as_mut(),
                &mut renderer,
                &mut screensaver,
                &mut overlay_visible,
                &mut last_overlay_ipc,
                &mut needs_redraw,
                &mut zones_until,
                cur_scale,
                now_h,
            );
        }

        let poll_ipc = last_ipc_poll_secs < 0.0 || now_secs - last_ipc_poll_secs >= 0.5;
        if poll_ipc {
            last_ipc_poll_secs = now_secs;
            poll_config_and_ipc(
                &dir,
                &cfg_path,
                &profiles_path,
                platform.as_ref(),
                foreground.as_mut(),
                hotkeys.as_mut(),
                &media_state,
                track_opt.as_ref(),
                started.elapsed().as_secs_f64(),
                &mut cfg,
                &mut last_cfg_mtime,
                &mut profiles,
                &mut last_profiles_mtime,
                &mut in_game,
                &mut active_profile_key,
                &mut active_profile_name,
                &mut active_zones,
                zones_until,
                &mut cur_origin_x,
                &mut cur_origin_y,
                &mut cur_width,
                &mut cur_height,
                &mut cur_scale,
                &mut stage,
                overlay.as_mut(),
                &mut renderer,
                &mut screensaver,
                &mut discord,
                &mut overlay_visible,
                &mut last_preview_sig,
                &mut last_reload_sig,
                &mut last_overlay_ipc,
                &mut active_track_offset,
                &mut preview_track_active,
                &mut card_since,
                &mut needs_redraw,
            );
        }

        if should_quit {
            break;
        }
    }

    if let Some(mut child) = settings_child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    drop(beat_listener);
    discord.shutdown();
    media_running.store(false, Ordering::Relaxed);
    if let Ok(_g) = media_wake.0.lock() {
        media_wake.1.notify_all();
    }
    if let Some(handle) = smtc_thread {
        let _ = handle.join();
    }
}
