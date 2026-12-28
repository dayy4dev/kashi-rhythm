use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use kr_core::config::{Config, LLM_API_KEY_SECRET, TranslationProvider};
use kr_core::ipc::{TrackSyncInfo, write_track_sync};
use kr_core::logs::log_line;
use kr_core::lyrics::cache::{CacheLookup, cache_load, cache_save, cache_save_meta};
use kr_core::lyrics::local as local_lyrics;
use kr_core::lyrics::model::Line;
use kr_core::lyrics::providers::{
    LlmTranslateConfig, LyricsClient, has_word_timings, llm_cache_tag, llm_ready, tidy,
};
use kr_core::lyrics::romaji::{RomajiProvider, default_romaji_provider, fill_romaji_scripts};
use kr_core::playback::NowPlaying;

pub(crate) struct SharedMedia {
    pub(crate) track: Option<NowPlaying>,
    pub(crate) track_at: Instant,
    pub(crate) lines: Vec<Line>,
    pub(crate) cover_bytes: Option<Vec<u8>>,
    pub(crate) cover_revision: u64,
    pub(crate) track_revision: u64,
    pub(crate) cfg: Config,
    pub(crate) cfg_revision: u64,
    pub(crate) upgrading: bool,
    pub(crate) sources: Vec<String>,
    pub(crate) error: Option<String>,
}

fn publish_track_sync(
    cache_dir: &Path,
    track: &NowPlaying,
    source: &str,
    lyrics_duration_secs: f64,
    lines: &[Line],
) {
    let Some(data_dir) = cache_dir.parent() else {
        return;
    };
    let preview_lines: Vec<(f64, String)> = lines
        .iter()
        .filter(|l| !l.text.trim().is_empty())
        .take(200)
        .map(|l| (l.time_secs, l.text.clone()))
        .collect();
    let _ = write_track_sync(
        data_dir,
        &TrackSyncInfo {
            title: track.title.clone(),
            artist: track.artist.clone(),
            source: source.to_owned(),
            lyrics_duration_secs,
            lines: preview_lines,
        },
    );
}

fn translation_plan(cfg: &Config, target: &str) -> (String, Option<LlmTranslateConfig>) {
    if cfg.translation.provider == TranslationProvider::Llm {
        let api_key = kr_platform::current_platform()
            .get_secret(LLM_API_KEY_SECRET)
            .unwrap_or_default();
        let llm = LlmTranslateConfig::from_settings(&cfg.translation, api_key);
        if llm_ready(&llm).is_ok() {
            let tag = llm_cache_tag(target, &llm);
            return (tag, Some(llm));
        }
    }
    (target.to_owned(), None)
}

fn apply_translation(
    client: &LyricsClient,
    cache_dir: &Path,
    track: &NowPlaying,
    cfg: &Config,
    lines: &mut [Line],
) -> Option<String> {
    let target = cfg.translation.target.resolve(&cfg.lang);
    let (desired_tag, llm_cfg) = translation_plan(cfg, target);
    let res = client.translate_lines_with_options(
        lines,
        target,
        &track.title,
        &track.artist,
        llm_cfg.as_ref(),
    );
    if let Some(err) = res.llm_error
        && let Some(data_dir) = cache_dir.parent()
    {
        log_line(
            data_dir,
            "WARN",
            &format!("LLM translation fell back to Google Translate: {err}"),
        );
    }
    if res.used_llm {
        Some(desired_tag)
    } else if res.src_lang.is_some() {
        Some(target.to_owned())
    } else {
        None
    }
}

pub(crate) fn fetch_track_lyrics(
    client: &LyricsClient,
    romaji: &dyn RomajiProvider,
    cache_dir: &Path,
    track: &NowPlaying,
    cfg: &Config,
) -> Vec<Line> {
    let want_tr = cfg.translation.enabled;
    let tr_target = cfg.translation.target.resolve(&cfg.lang);
    let (desired_tr_tag, _) = translation_plan(cfg, tr_target);

    let (mut lines, mut cacheable, mut cached_tr_lang, source, lyrics_dur) =
        match cache_load(cache_dir, &track.title, &track.artist, track.duration_secs) {
            CacheLookup::MissingCached => {
                publish_track_sync(cache_dir, track, "", 0.0, &[]);
                return Vec::new();
            }
            CacheLookup::Hit {
                lines,
                is_final: _,
                tr_lang,
                source,
                lyrics_duration,
            } => (Some(lines), true, tr_lang, source, lyrics_duration),
            CacheLookup::Miss => {
                if let Some(local) = local_lyrics::find(&track.title, &track.artist, &[], &[]) {
                    let tidied = tidy(local, &track.title, &track.artist);
                    (Some(tidied), true, String::new(), "Local".to_owned(), 0.0)
                } else {
                    let mut outcome = client.fetch_lyrics_ex(
                        &track.title,
                        &track.artist,
                        &track.album,
                        track.duration_secs,
                        cfg.lyrics_source,
                    );
                    if outcome.lines.is_none() && cfg.liriqo {
                        let liriqo = client.fetch_liriqo(
                            &track.title,
                            &track.artist,
                            track.duration_secs,
                            false,
                        );
                        if liriqo.lines.is_some() {
                            outcome = liriqo;
                        }
                    }
                    (
                        outcome.lines,
                        outcome.cacheable,
                        String::new(),
                        outcome.source.unwrap_or_default(),
                        outcome.duration_secs.unwrap_or(0.0),
                    )
                }
            }
        };

    let Some(ref mut found) = lines else {
        if cacheable {
            let _ = cache_save(
                cache_dir,
                &track.title,
                &track.artist,
                track.duration_secs,
                None,
                true,
                "",
            );
        }
        publish_track_sync(cache_dir, track, "", 0.0, &[]);
        return Vec::new();
    };

    let mut dirty = false;
    if want_tr && cached_tr_lang != desired_tr_tag {
        if let Some(applied_tag) = apply_translation(client, cache_dir, track, cfg, found) {
            cached_tr_lang = applied_tag;
            dirty = true;
        } else {
            cacheable = false;
        }
    }

    if cacheable && (dirty || !found.is_empty()) {
        let is_final = has_word_timings(found);
        let _ = cache_save_meta(
            cache_dir,
            &track.title,
            &track.artist,
            track.duration_secs,
            Some(found),
            is_final,
            &cached_tr_lang,
            &source,
            lyrics_dur,
        );
    }

    publish_track_sync(cache_dir, track, &source, lyrics_dur, found);

    if cfg.romaji.enabled {
        fill_romaji_scripts(found, romaji, cfg.romaji.japanese, cfg.romaji.korean);
    }

    lines.unwrap_or_default()
}

pub(crate) fn spawn_word_sync_upgrade(
    media_state: Arc<Mutex<SharedMedia>>,
    running: Arc<AtomicBool>,
    cache_dir: PathBuf,
    track: NowPlaying,
    key: String,
    cfg: Config,
    had_lines: bool,
) {
    if !cfg.liriqo {
        return;
    }
    if let Ok(mut guard) = media_state.lock() {
        guard.upgrading = true;
    }
    let _ = thread::Builder::new()
        .name("kr-upgrade".to_owned())
        .spawn(move || {
            let client = LyricsClient::new();
            let outcome =
                client.fetch_liriqo(&track.title, &track.artist, track.duration_secs, had_lines);
            let still_active = running.load(Ordering::Relaxed)
                && media_state
                    .lock()
                    .ok()
                    .and_then(|g| g.track.as_ref().map(|t| t.cache_key()))
                    .as_deref()
                    == Some(key.as_str());
            if still_active
                && let Some(mut better) = outcome.lines
                && has_word_timings(&better)
            {
                let mut tr_lang = String::new();
                if cfg.translation.enabled
                    && let Some(applied_tag) =
                        apply_translation(&client, &cache_dir, &track, &cfg, &mut better)
                {
                    tr_lang = applied_tag;
                }
                let up_source = outcome.source.as_deref().unwrap_or("LiriQo");
                let up_dur = outcome.duration_secs.unwrap_or(0.0);
                let _ = cache_save_meta(
                    &cache_dir,
                    &track.title,
                    &track.artist,
                    track.duration_secs,
                    Some(&better),
                    true,
                    &tr_lang,
                    up_source,
                    up_dur,
                );
                publish_track_sync(&cache_dir, &track, up_source, up_dur, &better);
                if cfg.romaji.enabled {
                    let romaji = default_romaji_provider();
                    fill_romaji_scripts(
                        &mut better,
                        romaji.as_ref(),
                        cfg.romaji.japanese,
                        cfg.romaji.korean,
                    );
                }
                if let Ok(mut guard) = media_state.lock()
                    && guard.track.as_ref().map(|t| t.cache_key()).as_deref() == Some(key.as_str())
                {
                    guard.lines = better;
                    guard.track_revision += 1;
                    guard.upgrading = false;
                }
                return;
            }
            if let Ok(mut guard) = media_state.lock() {
                guard.upgrading = false;
            }
        });
}
