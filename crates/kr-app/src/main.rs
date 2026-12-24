#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actions;
mod backend;
mod media;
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
    default_data_dir, read_overlay_enabled, read_preview_signal, read_reload_signal,
    send_overlay_enabled,
};
use kr_core::logs::log_line;
use kr_core::lyrics::analysis::prepare_lines;
use kr_core::lyrics::model::Line;
use kr_core::lyrics::offsets::get_track_offset;
use kr_core::lyrics::providers::{LyricsClient, has_word_timings};
use kr_core::lyrics::romaji::{default_romaji_provider, fill_romaji_scripts};
use kr_core::notch::compute_notch_frame;
use kr_core::playback::{NowPlaying, PlaybackClock};
use kr_core::profiles::{GameProfile, ProfileStore, capture_path};
use kr_core::sites::SiteGuard;
use kr_core::stage::{RectF, Stage};
use kr_platform::traits::default_hotkeys;
use kr_platform::{PlatformEvent, TrayAction, current_platform};
#[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
use kr_render::FrameInput;
use kr_render::NotchInput;

use crate::actions::{
    arg_value, file_mtime, handle_hotkey, select_monitor, spawn_settings_process,
};
use crate::backend::RenderBackend;
use crate::media::{SharedMedia, fetch_track_lyrics, spawn_word_sync_upgrade};
use crate::screensaver::ScreensaverHost;

const PREVIEW_TITLE: &str = "Kawaikutegomen (feat. capi)";
const PREVIEW_ARTIST: &str = "HoneyWorks";
const PREVIEW_DURATION_SECS: f64 = 248.0;
const PREVIEW_START_POS_SECS: f64 = 23.0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--settings") {
        let code = kr_ui::run_settings_panel();
        std::process::exit(code);
    }

    let smoke_secs: Option<u64> = arg_value(&args, "--smoke-seconds").and_then(|v| v.parse().ok());
    let demo_line = arg_value(&args, "--demo-line");
    let demo_translation = arg_value(&args, "--demo-translation");
    let demo_romaji = args.iter().any(|arg| arg == "--demo-romaji");
    let preview_notch = args.iter().any(|arg| arg == "--preview-notch");
    let platform = current_platform();

    let Some(_instance_guard) = platform.try_single_instance("KashiRhythm") else {
        eprintln!("Another instance of follow-the-lyrics is already running.");
        return;
    };

    let dir = default_data_dir();
    let cfg_path = dir.join("config.json");
    let mut cfg = Config::load_from_path(&cfg_path);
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
    let failed_hotkeys = hotkeys.bind(&default_hotkeys());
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
        upgrading: false,
        sources: Vec::new(),
        error: None,
    }));
    let media_running = Arc::new(AtomicBool::new(true));
    let media_state_bg = Arc::clone(&media_state);
    let media_running_bg = Arc::clone(&media_running);
    let cache_dir = dir.join("cache");
    let skip_smtc = demo_line.is_some();

    let smtc_thread = (!skip_smtc)
        .then(|| {
            thread::Builder::new()
                .name("kr-media-worker".to_owned())
                .spawn(move || {
                    let platform = current_platform();
                    let mut session = match platform.create_media_session() {
                        Ok(s) => s,
                        Err(err) => {
                            if let Ok(mut guard) = media_state_bg.lock() {
                                guard.error = Some(err);
                            }
                            return;
                        }
                    };
                    let client = LyricsClient::new();
                    let romaji = default_romaji_provider();
                    let mut last_key = String::new();
                    let mut last_cfg_rev = 0u64;
                    let mut bg_cfg = media_state_bg
                        .lock()
                        .map(|g| g.cfg.clone())
                        .unwrap_or_default();
                    let mut site_guard =
                        SiteGuard::new(bg_cfg.sites_off.clone(), bg_cfg.sites_other);
                    let mut cached_lines: Vec<Line> = Vec::new();
                    let mut cached_cover: Option<Vec<u8>> = None;
                    let mut last_sources_poll = Instant::now() - Duration::from_secs(10);
                    let mut cached_sources: Vec<String> = Vec::new();

                    while media_running_bg.load(Ordering::Relaxed) {
                        let mut cfg_changed = false;
                        if let Ok(guard) = media_state_bg.lock()
                            && guard.cfg_revision != last_cfg_rev
                        {
                            bg_cfg = guard.cfg.clone();
                            last_cfg_rev = guard.cfg_revision;
                            site_guard.update(bg_cfg.sites_off.clone(), bg_cfg.sites_other);
                            cfg_changed = true;
                        }

                        let raw_track = session.now_playing(&bg_cfg.sources_blocked);
                        let track = raw_track.filter(|np| {
                            if !np.site.is_empty() {
                                site_guard.enabled(&np.site)
                            } else {
                                let (allowed, _sid) =
                                    site_guard.allows(&np.app_id, &np.title, &np.artist, &[]);
                                allowed
                            }
                        });
                        if last_sources_poll.elapsed() >= Duration::from_secs(5) {
                            cached_sources = session.sources();
                            last_sources_poll = Instant::now();
                        }
                        let sources = cached_sources.clone();
                        let read_at = Instant::now();
                        let mut rev_bump = false;
                        let mut upgrade_target: Option<(NowPlaying, String, bool)> = None;

                        if let Some(ref np) = track {
                            let key = np.cache_key();
                            if key != last_key || cfg_changed {
                                let new_track = key != last_key;
                                last_key = key.clone();
                                if new_track {
                                    // Clear old lyrics/flash immediately so the previous song never lingers during fetch.
                                    cached_lines.clear();
                                    cached_cover = session.cover_bytes(&bg_cfg.sources_blocked);
                                    if let Ok(mut guard) = media_state_bg.lock() {
                                        guard.track = Some(np.clone());
                                        guard.track_at = read_at;
                                        guard.sources = sources.clone();
                                        guard.lines.clear();
                                        guard.cover_bytes = cached_cover.clone();
                                        guard.cover_revision += 1;
                                        guard.track_revision += 1;
                                    }
                                }
                                let fetched = fetch_track_lyrics(
                                    &client,
                                    romaji.as_ref(),
                                    &cache_dir,
                                    np,
                                    &bg_cfg,
                                );
                                cached_lines = fetched;
                                if bg_cfg.liriqo && !has_word_timings(&cached_lines) {
                                    upgrade_target =
                                        Some((np.clone(), key, !cached_lines.is_empty()));
                                }
                                rev_bump = true;
                            }
                        } else if !last_key.is_empty() {
                            last_key.clear();
                            cached_lines.clear();
                            cached_cover = None;
                            rev_bump = true;
                        }

                        if let Ok(mut guard) = media_state_bg.lock() {
                            guard.track = track;
                            guard.track_at = read_at;
                            guard.sources = sources;
                            if rev_bump {
                                guard.lines = cached_lines.clone();
                                guard.cover_bytes = cached_cover.clone();
                                guard.cover_revision += 1;
                                guard.track_revision += 1;
                            }
                        }
                        if let Some((up_track, up_key, had_lines)) = upgrade_target {
                            spawn_word_sync_upgrade(
                                Arc::clone(&media_state_bg),
                                Arc::clone(&media_running_bg),
                                cache_dir.clone(),
                                up_track,
                                up_key,
                                bg_cfg.clone(),
                                had_lines,
                            );
                        }
                        thread::sleep(Duration::from_millis(1000));
                    }
                })
                .ok()
        })
        .flatten();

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
    let mut prev_notch_visible = false;
    let mut settings_child: Option<Child> = None;
    let mut last_notch_draw_secs = -1.0_f64;
    let mut last_notch_prog_sec = -1i64;
    let mut last_ipc_poll_secs = -1.0_f64;
    let mut card_since: Option<f64> = preview_notch.then_some(0.0);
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
    if !failed_hotkeys.is_empty() {
        let msg = format!("Hotkeys already in use by another app: {failed_hotkeys:?}");
        log_line(&dir, "WARN", &msg);
        eprintln!("{msg}");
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
        } else if let Ok(guard) = media_state.lock() {
            let changed = guard.track_revision != local_rev;
            if guard.cover_revision != local_cover_rev {
                local_cover_rev = guard.cover_revision;
                renderer.set_cover(guard.cover_bytes.as_deref(), cfg.card.blur_radius);
                screensaver.set_cover(guard.cover_bytes.as_deref(), cfg.card.blur_radius);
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
                stage.reset_track(word_lines.clone());
                screensaver.stage.reset_track(word_lines);
                local_rev = guard.track_revision;
                last_active_idx = None;
                if guard.track.is_some() {
                    preview_track_active = false;
                    card_since = Some(now_secs);
                } else if !preview_track_active {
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
        if let Ok(mut guard) = update_tag_slot.lock()
            && let Some(tag) = guard.take()
        {
            overlay.set_tray_update(Some(&tag));
        }
        let notch_pos_secs = if preview_track_active && track_opt.is_none() {
            (PREVIEW_START_POS_SECS + card_since.map_or(0.0, |t0| now_secs - t0))
                .min(PREVIEW_DURATION_SECS)
        } else {
            pos_secs
        };
        let eff_scale = cfg.scale * cur_scale;
        let main_lh = (34.0 * eff_scale).max(14.0) * 1.05;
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
            let card_rect_est = cfg.card.enabled.then(|| {
                let w = (350.0 * eff_scale)
                    .min((cur_width as f32 - 40.0 * eff_scale).max(220.0 * eff_scale));
                RectF::new((cur_width as f32 - w) * 0.5, 0.0, w, 108.0 * eff_scale)
            });
            #[cfg(feature = "software-render")]
            stage.advance(
                &local_lines,
                active_idx,
                now_secs,
                cur_width as f32,
                cur_height as f32,
                eff_scale,
                main_lh,
                &cfg,
                card_rect_est,
                in_game,
                |line, maxw| renderer.measure_block(&cfg, eff_scale, line, maxw),
            );
            #[cfg(all(feature = "gpu-wgpu", not(feature = "software-render")))]
            stage.advance(
                &local_lines,
                active_idx,
                now_secs,
                cur_width as f32,
                cur_height as f32,
                eff_scale,
                main_lh,
                &cfg,
                card_rect_est,
                in_game,
                |line, _| (line.text.chars().count() as f32 * 22.0, main_lh),
            );
            needs_redraw = true;
        }

        stage.tick_particles(dt, pos_secs, now_secs);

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
        let stage_animating = if demo_storage.is_some() {
            now_secs < 1.5 || stage.toast_active(now_secs)
        } else {
            stage.is_animating(&local_lines, now_secs, pos_secs, &cfg)
        };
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
        let redraw_lyrics = needs_redraw || stage_animating || alpha_fading;
        let redraw_notch = needs_redraw || notch_state_changed || notch_due;

        if (redraw_lyrics || redraw_notch) && overlay_visible {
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
                if !screensaver.open
                    && cfg.screensaver.auto_idle_mins > 0
                    && playing
                    && platform.system_idle_secs() >= cfg.screensaver.auto_idle_mins as u64 * 60
                {
                    screensaver.open(platform.as_ref(), overlay.as_mut(), &cfg);
                    renderer.set_visible(false);
                }
                if screensaver.open {
                    let (ss_title, ss_artist) = track_opt
                        .as_ref()
                        .map_or(("", ""), |t| (t.title.as_str(), t.artist.as_str()));
                    screensaver.render_if_open(
                        platform.as_ref(),
                        &cfg,
                        &local_lines,
                        now_secs,
                        pos_secs,
                        ss_title,
                        ss_artist,
                        beat_pulse,
                    );
                } else {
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
        let wait_ms = if stage_animating || alpha_fading {
            Some(16)
        } else if notch_morphing {
            Some(33)
        } else if notch_visible && playing {
            Some(50)
        } else if playing && !local_lines.is_empty() {
            Some(120)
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
                    renderer.resize(cur_width, cur_height, cur_scale);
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
                        if zones_until > started.elapsed().as_secs_f64() {
                            renderer.show_zones(&active_zones, cfg.scale * cur_scale);
                        }
                    }
                }
                PlatformEvent::HotkeyPressed(id) => {
                    let eff_s = cfg.scale * cur_scale;
                    let now_h = started.elapsed().as_secs_f64();
                    if id == "screensaver" {
                        screensaver.toggle(platform.as_ref(), overlay.as_mut(), &cfg);
                        renderer.set_visible(overlay_visible && !screensaver.open);
                        needs_redraw = true;
                    } else if id == "capture" {
                        let fg_now = foreground.current();
                        let save_key = if !fg_now.exe_name.is_empty() && fg_now.fullscreen {
                            if !profiles.jeux.contains_key(&fg_now.exe_name) {
                                let display = fg_now
                                    .exe_name
                                    .strip_suffix(".exe")
                                    .or_else(|| fg_now.exe_name.strip_suffix(".EXE"))
                                    .unwrap_or(&fg_now.exe_name)
                                    .to_owned();
                                profiles.jeux.insert(
                                    fg_now.exe_name.clone(),
                                    GameProfile {
                                        name: display,
                                        zones_interdites: profiles
                                            .jeu_inconnu
                                            .zones_interdites
                                            .clone(),
                                        ..Default::default()
                                    },
                                );
                                let _ = profiles.save_atomic(&profiles_path);
                                last_profiles_mtime = file_mtime(&profiles_path);
                            }
                            fg_now.exe_name
                        } else {
                            active_profile_key.clone()
                        };
                        let rect = kr_platform::WindowRect {
                            x: cur_origin_x,
                            y: cur_origin_y,
                            width: cur_width,
                            height: cur_height,
                        };
                        match platform.capture_screen(rect).and_then(|(cw, ch, rgba)| {
                            let dest = capture_path(&dir, &save_key);
                            kr_render::cover::save_capture_jpeg(&dest, cw, ch, &rgba)
                        }) {
                            Ok(()) => stage.toast(format!("Captured: {save_key}"), now_h),
                            Err(err) => stage.toast(format!("Capture failed: {err}"), now_h),
                        }
                        needs_redraw = true;
                    } else {
                        handle_hotkey(
                            &id,
                            &mut cfg,
                            &mut stage,
                            now_h,
                            overlay.as_mut(),
                            &mut renderer,
                            &mut overlay_visible,
                            &mut needs_redraw,
                            &mut zones_until,
                            &active_profile_name,
                            &active_zones,
                            eff_s,
                        );
                    }
                }
                PlatformEvent::Tray(action) => match action {
                    TrayAction::ToggleOverlay => {
                        overlay_visible = !overlay_visible;
                        #[cfg(not(feature = "software-render"))]
                        overlay.set_visible(overlay_visible);
                        renderer.set_visible(overlay_visible && !screensaver.open);
                        overlay.set_tray_visible_label(overlay_visible);
                        let _ = send_overlay_enabled(&dir, overlay_visible);
                        last_overlay_ipc = Some(overlay_visible);
                        needs_redraw = overlay_visible;
                    }
                    TrayAction::ToggleSyncPause => {
                        sync_paused = !sync_paused;
                        overlay.set_tray_sync_paused(sync_paused);
                        stage.toast(
                            if sync_paused {
                                "Lyric sync paused"
                            } else {
                                "Lyric sync resumed"
                            },
                            started.elapsed().as_secs_f64(),
                        );
                        needs_redraw = true;
                    }
                    TrayAction::CopyLyricLine => {
                        if let Some(idx) = stage.line_to_show(&local_lines, pos_secs)
                            && let Some(line) = local_lines.get(idx)
                        {
                            let ok = overlay.copy_to_clipboard(&line.text);
                            stage.toast(
                                if ok {
                                    "Copied lyric line"
                                } else {
                                    "Clipboard unavailable"
                                },
                                started.elapsed().as_secs_f64(),
                            );
                            needs_redraw = true;
                        } else {
                            stage.toast("No active lyric line", started.elapsed().as_secs_f64());
                            needs_redraw = true;
                        }
                    }
                    TrayAction::OpenUpdate => spawn_settings_process(&mut settings_child),
                    TrayAction::ToggleScreensaver => {
                        screensaver.toggle(platform.as_ref(), overlay.as_mut(), &cfg);
                        renderer.set_visible(overlay_visible && !screensaver.open);
                        needs_redraw = true;
                    }
                    TrayAction::PreviewNotch => {
                        let now_p = started.elapsed().as_secs_f64();
                        if track_opt.is_none() {
                            preview_track_active = true;
                        }
                        card_since = Some(now_p);
                        needs_redraw = true;
                    }
                    TrayAction::ToggleAutoStart => {
                        #[cfg(windows)]
                        {
                            let next = !kr_platform::windows::overlay::is_auto_start_enabled();
                            match kr_platform::windows::overlay::set_auto_start_enabled(next) {
                                Ok(()) => {
                                    cfg.auto_start = next;
                                    let _ = cfg.save_atomic(&cfg_path);
                                    let msg = if next {
                                        "Run on startup enabled"
                                    } else {
                                        "Run on startup disabled"
                                    };
                                    stage.toast(msg, started.elapsed().as_secs_f64());
                                }
                                Err(err) => {
                                    stage.toast(err, started.elapsed().as_secs_f64());
                                }
                            }
                            needs_redraw = true;
                        }
                    }
                    TrayAction::OpenSettings => spawn_settings_process(&mut settings_child),
                    TrayAction::Quit => should_quit = true,
                },
                PlatformEvent::Screensaver(action) => {
                    let was_open = screensaver.open;
                    if screensaver.handle_action(action, overlay.as_mut(), &mut cfg, &cfg_path) {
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
            let eff_s = cfg.scale * cur_scale;
            let now_h = started.elapsed().as_secs_f64();
            if id == "capture" {
                let fg_now = foreground.current();
                let save_key = if !fg_now.exe_name.is_empty() && fg_now.fullscreen {
                    if !profiles.jeux.contains_key(&fg_now.exe_name) {
                        let display = fg_now
                            .exe_name
                            .strip_suffix(".exe")
                            .or_else(|| fg_now.exe_name.strip_suffix(".EXE"))
                            .unwrap_or(&fg_now.exe_name)
                            .to_owned();
                        profiles.jeux.insert(
                            fg_now.exe_name.clone(),
                            GameProfile {
                                name: display,
                                zones_interdites: profiles.jeu_inconnu.zones_interdites.clone(),
                                ..Default::default()
                            },
                        );
                        let _ = profiles.save_atomic(&profiles_path);
                        last_profiles_mtime = file_mtime(&profiles_path);
                    }
                    fg_now.exe_name
                } else {
                    active_profile_key.clone()
                };
                let rect = kr_platform::WindowRect {
                    x: cur_origin_x,
                    y: cur_origin_y,
                    width: cur_width,
                    height: cur_height,
                };
                match platform.capture_screen(rect).and_then(|(cw, ch, rgba)| {
                    let dest = capture_path(&dir, &save_key);
                    kr_render::cover::save_capture_jpeg(&dest, cw, ch, &rgba)
                }) {
                    Ok(()) => stage.toast(format!("Captured: {save_key}"), now_h),
                    Err(err) => stage.toast(format!("Capture failed: {err}"), now_h),
                }
                needs_redraw = true;
            } else {
                handle_hotkey(
                    &id,
                    &mut cfg,
                    &mut stage,
                    now_h,
                    overlay.as_mut(),
                    &mut renderer,
                    &mut overlay_visible,
                    &mut needs_redraw,
                    &mut zones_until,
                    &active_profile_name,
                    &active_zones,
                    eff_s,
                );
            }
        }

        let poll_ipc = last_ipc_poll_secs < 0.0 || now_secs - last_ipc_poll_secs >= 0.25;
        if poll_ipc {
            last_ipc_poll_secs = now_secs;
            if overlay_visible {
                #[cfg(not(feature = "software-render"))]
                overlay.raise_topmost();
                renderer.raise_topmost();
            }
            let fg_now = foreground.current();
            if fg_now.fullscreen != in_game {
                in_game = fg_now.fullscreen;
                let (pk, prof) =
                    profiles.current_profile(&fg_now.exe_name, &fg_now.title, fg_now.fullscreen);
                if pk != active_profile_key {
                    active_profile_key = pk.to_owned();
                    active_profile_name = prof.name.clone();
                    active_zones = prof.zone_rects(cur_width as f32, cur_height as f32);
                    stage.zones = active_zones.iter().map(|(_, r)| *r).collect();
                }
            }
            let cur_prof_mtime = file_mtime(&profiles_path);
            if cur_prof_mtime != last_profiles_mtime {
                last_profiles_mtime = cur_prof_mtime;
                profiles = ProfileStore::load_or_create(&profiles_path);
                let fg_now = foreground.current();
                let (pk, prof) =
                    profiles.current_profile(&fg_now.exe_name, &fg_now.title, fg_now.fullscreen);
                active_profile_key = pk.to_owned();
                active_profile_name = prof.name.clone();
                active_zones = prof.zone_rects(cur_width as f32, cur_height as f32);
                stage.zones = active_zones.iter().map(|(_, r)| *r).collect();
                if zones_until > started.elapsed().as_secs_f64() {
                    renderer.show_zones(&active_zones, cfg.scale * cur_scale);
                }
            }

            let cur_mtime = file_mtime(&cfg_path);
            if cur_mtime != last_cfg_mtime {
                last_cfg_mtime = cur_mtime;
                let reloaded = Config::load_from_path(&cfg_path);
                if reloaded != cfg {
                    let worker_changed = reloaded.romaji.enabled != cfg.romaji.enabled
                        || reloaded.romaji.japanese != cfg.romaji.japanese
                        || reloaded.romaji.korean != cfg.romaji.korean
                        || reloaded.lang != cfg.lang
                        || reloaded.translation.enabled != cfg.translation.enabled
                        || reloaded.translation.target != cfg.translation.target
                        || reloaded.lyrics_source != cfg.lyrics_source
                        || reloaded.liriqo != cfg.liriqo
                        || reloaded.sources_blocked != cfg.sources_blocked
                        || reloaded.sites_off != cfg.sites_off
                        || reloaded.sites_other != cfg.sites_other;
                    let screen_changed = reloaded.screen != cfg.screen;
                    let layout_changed = reloaded.mode != cfg.mode
                        || reloaded.position != cfg.position
                        || reloaded.column_custom != cfg.column_custom
                        || (reloaded.column_x - cfg.column_x).abs() > 0.0005
                        || (reloaded.column_y - cfg.column_y).abs() > 0.0005
                        || (reloaded.column_width - cfg.column_width).abs() > 0.0005
                        || reloaded.stack != cfg.stack
                        || screen_changed;
                    cfg = reloaded;
                    if screen_changed {
                        let (mx, my, mw, mh, ms) = select_monitor(
                            platform.as_ref(),
                            &cfg.screen,
                            cur_width,
                            cur_height,
                            cur_scale,
                        );
                        cur_origin_x = mx;
                        cur_origin_y = my;
                        cur_width = mw;
                        cur_height = mh;
                        cur_scale = ms;
                        renderer.set_origin(mx, my);
                        renderer.resize(mw, mh, ms);
                        let fg_now = foreground.current();
                        let (_, prof) = profiles.current_profile(
                            &fg_now.exe_name,
                            &fg_now.title,
                            fg_now.fullscreen,
                        );
                        active_zones = prof.zone_rects(cur_width as f32, cur_height as f32);
                        stage.zones = active_zones.iter().map(|(_, r)| *r).collect();
                    }
                    if layout_changed {
                        stage.reset_layout();
                        screensaver.stage.reset_layout();
                    }
                    screensaver.sync_config(&cfg);
                    overlay.set_tray_dark(cfg.settings_dark);
                    if worker_changed && let Ok(mut guard) = media_state.lock() {
                        guard.cfg = cfg.clone();
                        guard.cfg_revision += 1;
                    }
                    needs_redraw = true;
                }
            }
            let cur_preview_sig = read_preview_signal(&dir);
            if cur_preview_sig != last_preview_sig {
                last_preview_sig = cur_preview_sig;
                if last_preview_sig.is_some() {
                    if track_opt.is_none() {
                        preview_track_active = true;
                    }
                    card_since = Some(started.elapsed().as_secs_f64());
                    needs_redraw = true;
                }
            }
            let cur_reload_sig = read_reload_signal(&dir);
            if cur_reload_sig != last_reload_sig {
                last_reload_sig = cur_reload_sig;
                if last_reload_sig.is_some() {
                    active_track_offset = track_opt
                        .as_ref()
                        .map_or(0.0, |t| get_track_offset(&dir, &t.title, &t.artist));
                    if let Ok(mut guard) = media_state.lock() {
                        guard.cfg_revision += 1;
                    }
                    needs_redraw = true;
                }
            }
            let cur_overlay_ipc = read_overlay_enabled(&dir);
            if cur_overlay_ipc != last_overlay_ipc {
                last_overlay_ipc = cur_overlay_ipc;
                if let Some(enabled) = cur_overlay_ipc
                    && enabled != overlay_visible
                {
                    overlay_visible = enabled;
                    #[cfg(not(feature = "software-render"))]
                    overlay.set_visible(overlay_visible);
                    renderer.set_visible(overlay_visible && !screensaver.open);
                    overlay.set_tray_visible_label(overlay_visible);
                    needs_redraw = overlay_visible;
                }
            }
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
    media_running.store(false, Ordering::Relaxed);
    if let Some(handle) = smtc_thread {
        let _ = handle.join();
    }
}
