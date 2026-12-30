//! Event-driven background worker for Discord Rich Presence.
//!
//! When disabled, no thread is spawned and `update_track` returns immediately.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use kr_core::config::DiscordSettings;
use kr_core::discord::{
    CoverLookup, DRIFT_TOLERANCE_MS, MIN_UPDATE_GAP_SECS, PresenceTrack, RETRY_INTERVAL_SECS,
    activity_frame, build_activity, decode_header, handshake_frame, is_track_hidden, next_nonce,
    now_unix_ms, same_activity, validate_ready_frame, validate_reply_frame,
};
use kr_core::ipc::write_discord_state;
use kr_core::logs::log_line;
use kr_core::playback::NowPlaying;
use kr_platform::{DiscordIpcTransport, current_platform};

const IDLE_WAIT_SECS: u64 = 30;

struct DiscordShared {
    cfg: DiscordSettings,
    track: Option<PresenceTrack>,
    stop: bool,
    finished: bool,
    dirty: bool,
}

pub(crate) struct DiscordHandle {
    data_dir: PathBuf,
    shared: Arc<(Mutex<DiscordShared>, Condvar)>,
    thread: Option<JoinHandle<()>>,
    last_track_key: Option<String>,
    last_playing: bool,
    last_start_ms: i64,
    last_cfg: DiscordSettings,
}

impl DiscordHandle {
    pub(crate) fn new(data_dir: PathBuf) -> Self {
        let _ = write_discord_state(&data_dir, "off");
        Self {
            data_dir,
            shared: Arc::new((
                Mutex::new(DiscordShared {
                    cfg: DiscordSettings::default(),
                    track: None,
                    stop: false,
                    finished: false,
                    dirty: false,
                }),
                Condvar::new(),
            )),
            thread: None,
            last_track_key: None,
            last_playing: false,
            last_start_ms: 0,
            last_cfg: DiscordSettings::default(),
        }
    }

    pub(crate) fn sync_config(&mut self, cfg: &DiscordSettings) {
        if !cfg.enabled {
            self.stop_worker(false);
            self.last_cfg = cfg.clone();
            let _ = write_discord_state(&self.data_dir, "off");
            return;
        }
        let changed = *cfg != self.last_cfg;
        self.last_cfg = cfg.clone();
        if self.thread.is_none() {
            let prev_track = self.shared.0.lock().ok().and_then(|g| g.track.clone());
            // Use a fresh shared state so a slow stopping worker cannot collide with a new one.
            self.shared = Arc::new((
                Mutex::new(DiscordShared {
                    cfg: cfg.clone(),
                    track: prev_track,
                    stop: false,
                    finished: false,
                    dirty: true,
                }),
                Condvar::new(),
            ));
            let shared = Arc::clone(&self.shared);
            let dir = self.data_dir.clone();
            self.thread = thread::Builder::new()
                .name("kr-discord-rpc".to_owned())
                .spawn(move || run_worker(shared, dir))
                .ok();
            return;
        }
        if changed {
            let (lock, cvar) = &*self.shared;
            if let Ok(mut guard) = lock.lock() {
                guard.cfg = cfg.clone();
                guard.dirty = true;
                cvar.notify_one();
            }
        }
    }

    pub(crate) fn update_track(&mut self, track: Option<&NowPlaying>, position_secs: f64) {
        if self.thread.is_none() {
            return;
        }
        let now_ms = now_unix_ms();
        let next_key = track.map(NowPlaying::cache_key);
        let next_playing = track.is_some_and(|t| t.playing);
        let pos_ms = (position_secs.max(0.0) * 1000.0).round() as i64;
        let next_start_ms = now_ms.saturating_sub(pos_ms);

        let key_changed = next_key != self.last_track_key;
        let play_changed = next_playing != self.last_playing;
        let seek_changed = next_playing
            && self.last_playing
            && (next_start_ms - self.last_start_ms).abs() > DRIFT_TOLERANCE_MS;

        if !key_changed && !play_changed && !seek_changed {
            return;
        }

        self.last_track_key = next_key;
        self.last_playing = next_playing;
        self.last_start_ms = next_start_ms;

        let snapshot = track.map(|t| PresenceTrack {
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            duration_secs: t.duration_secs,
            position_secs: position_secs.max(0.0),
            playing: t.playing,
            observed_at_ms: now_ms,
            app_id: t.app_id.clone(),
            site: t.site.clone(),
        });
        let (lock, cvar) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            guard.track = snapshot;
            guard.dirty = true;
            cvar.notify_one();
        }
    }

    fn stop_worker(&mut self, wait_briefly: bool) {
        if self.thread.take().is_some() {
            let (lock, cvar) = &*self.shared;
            if let Ok(mut guard) = lock.lock() {
                guard.stop = true;
                cvar.notify_all();
                if wait_briefly && !guard.finished {
                    let deadline = Instant::now() + Duration::from_millis(250);
                    let mut g = guard;
                    while !g.finished {
                        let rem = deadline.saturating_duration_since(Instant::now());
                        if rem.is_zero() {
                            break;
                        }
                        match cvar.wait_timeout(g, rem) {
                            Ok((next, _)) => g = next,
                            Err(_) => break,
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn shutdown(&mut self) {
        self.stop_worker(true);
        let _ = write_discord_state(&self.data_dir, "off");
    }
}

impl Drop for DiscordHandle {
    fn drop(&mut self) {
        self.stop_worker(false);
    }
}

fn read_frame(pipe: &mut dyn DiscordIpcTransport) -> Result<(u32, Vec<u8>), String> {
    let mut header = [0u8; 8];
    pipe.read_exact(&mut header)?;
    let (op, len) = decode_header(header)?;
    let mut body = vec![0u8; len];
    if len > 0 {
        pipe.read_exact(&mut body)?;
    }
    Ok((op, body))
}

fn connect_pipe(client_id: &str) -> Result<Box<dyn DiscordIpcTransport>, String> {
    let mut pipe = current_platform().open_discord_ipc()?;
    let hello = handshake_frame(client_id)?;
    pipe.write_all(&hello)?;
    let (op, body) = read_frame(pipe.as_mut())?;
    validate_ready_frame(op, &body)?;
    Ok(pipe)
}

fn send_activity(
    pipe: &mut dyn DiscordIpcTransport,
    activity: Option<&kr_core::discord::ActivityValue>,
) -> Result<(), String> {
    let frame = activity_frame(std::process::id(), activity, &next_nonce())?;
    pipe.write_all(&frame)?;
    let (op, body) = read_frame(pipe)?;
    validate_reply_frame(op, &body)
}

fn lookup_meta(
    lookup: &mut CoverLookup,
    track: Option<&PresenceTrack>,
    cfg: &DiscordSettings,
) -> Option<kr_core::discord::TrackMeta> {
    let t = track?;
    if !t.playing && cfg.clear_on_pause {
        return None;
    }
    if is_track_hidden(t, &cfg.hidden_sites) {
        return None;
    }
    let need_duration = t.duration_secs <= 0.0;
    if cfg.show_cover || cfg.show_song_button || need_duration {
        let mut meta = lookup.lookup(&t.title, &t.artist, &t.album, t.duration_secs);
        if cfg.show_song_button
            && let Some(ref mut m) = meta
        {
            let site = t.site.to_ascii_lowercase();
            let app = t.app_id.to_ascii_lowercase();
            let needs_odesli = site == "spotify"
                || app.contains("spotify")
                || site == "ytmusic"
                || app.contains("ytm")
                || app.contains("youtube music")
                || site == "youtube";
            if needs_odesli {
                lookup.resolve_platform_links(m);
            }
        }
        meta
    } else {
        None
    }
}

fn set_status(dir: &Path, prev: &mut String, next: &str) {
    if prev != next {
        prev.clear();
        prev.push_str(next);
        let _ = write_discord_state(dir, next);
    }
}

fn run_worker(shared: Arc<(Mutex<DiscordShared>, Condvar)>, data_dir: PathBuf) {
    let (lock, cvar) = &*shared;
    let mut pipe: Option<Box<dyn DiscordIpcTransport>> = None;
    let mut connected_id = String::new();
    let mut last_sent: Option<kr_core::discord::ActivityValue> = None;
    let mut has_sent = false;
    let mut last_send_at = Instant::now() - Duration::from_secs(10);
    let mut next_retry_at = Instant::now();
    let mut cover_lookup = CoverLookup::new();
    let mut last_status = String::new();

    loop {
        let (cfg, track, stop) = {
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            if !guard.dirty && !guard.stop {
                let wait_dur = if pipe.is_none() {
                    next_retry_at
                        .saturating_duration_since(Instant::now())
                        .max(Duration::from_millis(200))
                } else {
                    Duration::from_secs(IDLE_WAIT_SECS)
                };
                if let Ok((g, _)) = cvar.wait_timeout(guard, wait_dur) {
                    guard = g;
                } else {
                    break;
                }
            }
            guard.dirty = false;
            (guard.cfg.clone(), guard.track.clone(), guard.stop)
        };

        if stop {
            break;
        }

        let desired_id = cfg.effective_client_id().to_owned();
        if pipe.is_some() && connected_id != desired_id {
            if let Some(mut old) = pipe.take() {
                let _ = send_activity(old.as_mut(), None);
            }
            has_sent = false;
            last_sent = None;
            next_retry_at = Instant::now();
        }

        if pipe.is_none() {
            if Instant::now() < next_retry_at {
                continue;
            }
            match connect_pipe(&desired_id) {
                Ok(new_pipe) => {
                    pipe = Some(new_pipe);
                    connected_id = desired_id;
                    has_sent = false;
                    last_sent = None;
                    set_status(&data_dir, &mut last_status, "connected");
                    log_line(&data_dir, "INFO", "Discord Rich Presence connected");
                }
                Err(_) => {
                    next_retry_at = Instant::now() + Duration::from_secs_f64(RETRY_INTERVAL_SECS);
                    set_status(&data_dir, &mut last_status, "waiting");
                    continue;
                }
            }
        }

        let meta = lookup_meta(&mut cover_lookup, track.as_ref(), &cfg);
        if lock.lock().ok().is_some_and(|g| g.stop) {
            break;
        }
        let activity = build_activity(track.as_ref(), meta.as_ref(), &cfg);

        if has_sent && same_activity(last_sent.as_ref(), activity.as_ref()) {
            continue;
        }

        let elapsed = last_send_at.elapsed().as_secs_f64();
        if elapsed < MIN_UPDATE_GAP_SECS {
            let wait = Duration::from_secs_f64(MIN_UPDATE_GAP_SECS - elapsed);
            let interrupted = match lock.lock() {
                Ok(guard) => match cvar.wait_timeout(guard, wait) {
                    Ok((g, _)) => g.stop,
                    Err(_) => true,
                },
                Err(_) => true,
            };
            if interrupted {
                break;
            }
        }

        let (cfg_now, track_now, stop_now) = match lock.lock() {
            Ok(guard) => (guard.cfg.clone(), guard.track.clone(), guard.stop),
            Err(_) => break,
        };
        if stop_now {
            break;
        }
        let meta_now = lookup_meta(&mut cover_lookup, track_now.as_ref(), &cfg_now);
        if lock.lock().ok().is_some_and(|g| g.stop) {
            break;
        }
        let activity_now = build_activity(track_now.as_ref(), meta_now.as_ref(), &cfg_now);

        if let Some(ref mut active_pipe) = pipe {
            match send_activity(active_pipe.as_mut(), activity_now.as_ref()) {
                Ok(()) => {
                    last_sent = activity_now;
                    has_sent = true;
                    last_send_at = Instant::now();
                    set_status(&data_dir, &mut last_status, "connected");
                }
                Err(err) => {
                    log_line(&data_dir, "WARN", &format!("Discord RPC reset: {err}"));
                    pipe = None;
                    has_sent = false;
                    last_sent = None;
                    next_retry_at = Instant::now() + Duration::from_secs_f64(RETRY_INTERVAL_SECS);
                    set_status(&data_dir, &mut last_status, "waiting");
                }
            }
        }
    }

    if let Some(mut active_pipe) = pipe {
        let _ = send_activity(active_pipe.as_mut(), None);
    }
    set_status(&data_dir, &mut last_status, "off");
    if let Ok(mut guard) = lock.lock() {
        guard.finished = true;
        cvar.notify_all();
    }
}
