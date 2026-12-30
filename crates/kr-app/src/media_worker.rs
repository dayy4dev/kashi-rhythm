use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use kr_core::lyrics::model::Line;
use kr_core::lyrics::providers::{LyricsClient, has_word_timings};
use kr_core::lyrics::romaji::default_romaji_provider;
use kr_core::sites::{SiteGuard, is_browser};
use kr_platform::current_platform;

use crate::media::{BgEnrichJob, SharedMedia, fetch_track_lyrics, spawn_background_enrich};

pub(crate) fn spawn_media_worker(
    media_state_bg: Arc<Mutex<SharedMedia>>,
    media_running_bg: Arc<AtomicBool>,
    cache_dir: PathBuf,
) -> Option<JoinHandle<()>> {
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
            let mut site_guard = SiteGuard::new(bg_cfg.sites_off.clone(), bg_cfg.sites_other);
            let mut cached_lines: Vec<Line> = Vec::new();
            let mut cached_cover: Option<Vec<u8>> = None;
            let mut cover_retries: u8 = 0;
            let mut last_cover_retry = Instant::now() - Duration::from_secs(10);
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
                let track = raw_track.and_then(|mut np| {
                    if !np.site.is_empty() {
                        site_guard.enabled(&np.site).then_some(np)
                    } else {
                        let tab_titles = if is_browser(&np.app_id) {
                            session.browser_titles()
                        } else {
                            Vec::new()
                        };
                        let (allowed, sid) =
                            site_guard.allows(&np.app_id, &np.title, &np.artist, &tab_titles);
                        if !sid.is_empty() {
                            np.site = sid;
                        }
                        allowed.then_some(np)
                    }
                });
                if last_sources_poll.elapsed() >= Duration::from_secs(5) {
                    cached_sources = session.sources();
                    last_sources_poll = Instant::now();
                }
                let sources = cached_sources.clone();
                let read_at = Instant::now();
                let mut rev_bump = false;
                let mut cover_rev_bump = false;
                let mut enrich_job: Option<BgEnrichJob> = None;

                if let Some(ref np) = track {
                    let key = np.cache_key();
                    if key != last_key || cfg_changed {
                        let new_track = key != last_key;
                        last_key = key.clone();
                        if new_track {
                            // Clear old lyrics immediately so the previous song never lingers during fetch.
                            cached_lines.clear();
                            cached_cover = session.cover_bytes(&bg_cfg.sources_blocked);
                            cover_retries = 0;
                            last_cover_retry = Instant::now();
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
                        let fetched =
                            fetch_track_lyrics(&client, romaji.as_ref(), &cache_dir, np, &bg_cfg);
                        cached_lines = fetched.lines;
                        let want_upgrade = bg_cfg.liriqo && !has_word_timings(&cached_lines);
                        if want_upgrade || fetched.needs_translation {
                            enrich_job = Some(BgEnrichJob {
                                track: np.clone(),
                                key,
                                cfg: bg_cfg.clone(),
                                lines: cached_lines.clone(),
                                source: fetched.source,
                                lyrics_duration: fetched.lyrics_duration,
                                want_upgrade,
                                want_translation: fetched.needs_translation,
                            });
                        }
                        rev_bump = true;
                    } else if cached_cover.is_none()
                        && cover_retries < 5
                        && last_cover_retry.elapsed() >= Duration::from_secs(2)
                    {
                        cover_retries += 1;
                        last_cover_retry = Instant::now();
                        if let Some(bytes) = session.cover_bytes(&bg_cfg.sources_blocked) {
                            cached_cover = Some(bytes);
                            cover_rev_bump = true;
                        }
                    }
                } else if !last_key.is_empty() {
                    last_key.clear();
                    cached_lines.clear();
                    cached_cover = None;
                    cover_retries = 0;
                    rev_bump = true;
                    cover_rev_bump = true;
                }

                if let Ok(mut guard) = media_state_bg.lock() {
                    guard.track = track;
                    guard.track_at = read_at;
                    guard.sources = sources;
                    if rev_bump {
                        guard.lines = cached_lines.clone();
                        guard.track_revision += 1;
                    }
                    if cover_rev_bump {
                        guard.cover_bytes = cached_cover.clone();
                        guard.cover_revision += 1;
                    }
                }
                if let Some(job) = enrich_job {
                    spawn_background_enrich(
                        Arc::clone(&media_state_bg),
                        Arc::clone(&media_running_bg),
                        cache_dir.clone(),
                        job,
                    );
                }
                for _ in 0..10 {
                    if !media_running_bg.load(Ordering::Relaxed) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
        })
        .ok()
}
