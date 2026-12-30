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
    pub(crate) enrich_gen: u64,
    pub(crate) upgrading: bool,
    pub(crate) sources: Vec<String>,
    pub(crate) error: Option<String>,
}

pub(crate) struct FetchedLyrics {
    pub(crate) lines: Vec<Line>,
    pub(crate) needs_translation: bool,
    pub(crate) source: String,
    pub(crate) lyrics_duration: f64,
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

fn tr_cfg_matches(media_state: &Arc<Mutex<SharedMedia>>, cfg: &Config) -> bool {
    media_state
        .lock()
        .ok()
        .is_some_and(|g| g.cfg.translation == cfg.translation)
}

fn log_llm_warning(cache_dir: &Path, err: &str) {
    if let Some(data_dir) = cache_dir.parent() {
        log_line(
            data_dir,
            "WARN",
            &format!("LLM translation fell back to Google Translate: {err}"),
        );
    }
}

fn log_tr_info(cache_dir: &Path, msg: String) {
    if let Some(data_dir) = cache_dir.parent() {
        log_line(data_dir, "INFO", &msg);
    }
}

fn run_bg_translation(
    media_state: &Arc<Mutex<SharedMedia>>,
    running: &Arc<AtomicBool>,
    client: &LyricsClient,
    cache_dir: &Path,
    job: &BgEnrichJob,
    mut active_lines: Vec<Line>,
    meta: (&str, f64, u64),
) {
    let (active_source, active_dur, gen_id) = meta;
    let target = job.cfg.translation.target.resolve(&job.cfg.lang);
    let (desired_tag, llm_cfg) = translation_plan(&job.cfg, target);

    if let Some(ref llm) = llm_cfg {
        let has_any_tr = active_lines
            .iter()
            .any(|l| !l.translation.trim().is_empty());
        let mut quick_google_ok = has_any_tr;

        // Show Google Translate immediately for uncached tracks while LLM finishes.
        if !has_any_tr {
            let mut quick_lines = active_lines.clone();
            if client.translate_lines(&mut quick_lines, target).is_some()
                && is_still_active(media_state, running, &job.key, gen_id)
                && tr_cfg_matches(media_state, &job.cfg)
            {
                quick_google_ok = true;
                log_tr_info(
                    cache_dir,
                    format!("Translation preview (Google): {}", job.track.title),
                );
                finish_and_publish(
                    media_state,
                    cache_dir,
                    PublishPayload {
                        track: &job.track,
                        key: &job.key,
                        cfg: &job.cfg,
                        lines: quick_lines,
                        tr_lang: target,
                        source: active_source,
                        lyrics_dur: active_dur,
                        save_cache: true,
                        gen_id,
                        clear_upgrading: false,
                    },
                );
            }
        }

        if !is_still_active(media_state, running, &job.key, gen_id)
            || !tr_cfg_matches(media_state, &job.cfg)
        {
            return;
        }

        match client.translate_lines_llm_only(
            &mut active_lines,
            target,
            &job.track.title,
            &job.track.artist,
            llm,
        ) {
            Ok(()) => {
                if is_still_active(media_state, running, &job.key, gen_id)
                    && tr_cfg_matches(media_state, &job.cfg)
                {
                    log_tr_info(
                        cache_dir,
                        format!("Translation upgraded (LLM): {}", job.track.title),
                    );
                    finish_and_publish(
                        media_state,
                        cache_dir,
                        PublishPayload {
                            track: &job.track,
                            key: &job.key,
                            cfg: &job.cfg,
                            lines: active_lines,
                            tr_lang: &desired_tag,
                            source: active_source,
                            lyrics_dur: active_dur,
                            save_cache: true,
                            gen_id,
                            clear_upgrading: false,
                        },
                    );
                }
            }
            Err(err) => {
                log_llm_warning(cache_dir, &err);
                if !quick_google_ok
                    && client.translate_lines(&mut active_lines, target).is_some()
                    && is_still_active(media_state, running, &job.key, gen_id)
                    && tr_cfg_matches(media_state, &job.cfg)
                {
                    finish_and_publish(
                        media_state,
                        cache_dir,
                        PublishPayload {
                            track: &job.track,
                            key: &job.key,
                            cfg: &job.cfg,
                            lines: active_lines,
                            tr_lang: target,
                            source: active_source,
                            lyrics_dur: active_dur,
                            save_cache: true,
                            gen_id,
                            clear_upgrading: false,
                        },
                    );
                }
            }
        }
        return;
    }

    if client.translate_lines(&mut active_lines, target).is_some()
        && is_still_active(media_state, running, &job.key, gen_id)
        && tr_cfg_matches(media_state, &job.cfg)
    {
        finish_and_publish(
            media_state,
            cache_dir,
            PublishPayload {
                track: &job.track,
                key: &job.key,
                cfg: &job.cfg,
                lines: active_lines,
                tr_lang: target,
                source: active_source,
                lyrics_dur: active_dur,
                save_cache: true,
                gen_id,
                clear_upgrading: false,
            },
        );
    }
}

fn is_still_active(
    media_state: &Arc<Mutex<SharedMedia>>,
    running: &Arc<AtomicBool>,
    key: &str,
    gen_id: u64,
) -> bool {
    running.load(Ordering::Relaxed)
        && media_state.lock().ok().is_some_and(|g| {
            g.enrich_gen == gen_id
                && g.track.as_ref().map(|t| t.cache_key()).as_deref() == Some(key)
        })
}

struct PublishPayload<'a> {
    track: &'a NowPlaying,
    key: &'a str,
    cfg: &'a Config,
    lines: Vec<Line>,
    tr_lang: &'a str,
    source: &'a str,
    lyrics_dur: f64,
    save_cache: bool,
    gen_id: u64,
    clear_upgrading: bool,
}

fn finish_and_publish(
    media_state: &Arc<Mutex<SharedMedia>>,
    cache_dir: &Path,
    mut p: PublishPayload<'_>,
) {
    let is_final = has_word_timings(&p.lines);
    if p.save_cache {
        let _ = cache_save_meta(
            cache_dir,
            &p.track.title,
            &p.track.artist,
            p.track.duration_secs,
            Some(&p.lines),
            is_final,
            p.tr_lang,
            p.source,
            p.lyrics_dur,
        );
    }
    publish_track_sync(cache_dir, p.track, p.source, p.lyrics_dur, &p.lines);
    if p.cfg.romaji.enabled {
        let romaji = default_romaji_provider();
        fill_romaji_scripts(
            &mut p.lines,
            romaji.as_ref(),
            p.cfg.romaji.japanese,
            p.cfg.romaji.korean,
        );
    }
    if let Ok(mut guard) = media_state.lock() {
        if guard.enrich_gen == p.gen_id
            && guard.track.as_ref().map(|t| t.cache_key()).as_deref() == Some(p.key)
        {
            guard.lines = p.lines;
            guard.track_revision += 1;
        }
        if p.clear_upgrading && guard.enrich_gen == p.gen_id {
            guard.upgrading = false;
        }
    }
}

pub(crate) fn fetch_track_lyrics(
    client: &LyricsClient,
    romaji: &dyn RomajiProvider,
    cache_dir: &Path,
    track: &NowPlaying,
    cfg: &Config,
) -> FetchedLyrics {
    let want_tr = cfg.translation.enabled;
    let tr_target = cfg.translation.target.resolve(&cfg.lang);
    let (desired_tr_tag, _) = translation_plan(cfg, tr_target);

    let (mut lines, cacheable, cached_tr_lang, source, lyrics_dur) =
        match cache_load(cache_dir, &track.title, &track.artist, track.duration_secs) {
            CacheLookup::MissingCached => {
                publish_track_sync(cache_dir, track, "", 0.0, &[]);
                return FetchedLyrics {
                    lines: Vec::new(),
                    needs_translation: false,
                    source: String::new(),
                    lyrics_duration: 0.0,
                };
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
        return FetchedLyrics {
            lines: Vec::new(),
            needs_translation: false,
            source: String::new(),
            lyrics_duration: 0.0,
        };
    };

    if cacheable && !found.is_empty() {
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

    let cached_tr_base = cached_tr_lang.split('|').next().unwrap_or("");
    let needs_translation = want_tr && !found.is_empty() && cached_tr_lang != desired_tr_tag;
    if needs_translation && cached_tr_base != tr_target {
        // Clear wrong-language cached lines in memory so the background fallback fetches the new target.
        for line in found.iter_mut() {
            line.translation.clear();
        }
    }
    FetchedLyrics {
        lines: lines.unwrap_or_default(),
        needs_translation,
        source,
        lyrics_duration: lyrics_dur,
    }
}

pub(crate) struct BgEnrichJob {
    pub(crate) track: NowPlaying,
    pub(crate) key: String,
    pub(crate) cfg: Config,
    pub(crate) lines: Vec<Line>,
    pub(crate) source: String,
    pub(crate) lyrics_duration: f64,
    pub(crate) want_upgrade: bool,
    pub(crate) want_translation: bool,
}

struct EnrichTask {
    media_state: Arc<Mutex<SharedMedia>>,
    running: Arc<AtomicBool>,
    cache_dir: PathBuf,
    job: BgEnrichJob,
    my_gen: u64,
}

static ENRICH_PENDING: Mutex<Option<EnrichTask>> = Mutex::new(None);
static ENRICH_ACTIVE: AtomicBool = AtomicBool::new(false);

fn run_single_enrich_task(client: &LyricsClient, task: EnrichTask) {
    let EnrichTask {
        media_state,
        running,
        cache_dir,
        job,
        my_gen,
    } = task;
    let mut active_lines = job.lines.clone();
    let mut active_source = job.source.clone();
    let mut active_dur = job.lyrics_duration;
    let had_lines = !active_lines.is_empty();
    let had_cached_tr = active_lines
        .iter()
        .any(|l| !l.translation.trim().is_empty());
    let mut need_translation = job.want_translation;

    if !is_still_active(&media_state, &running, &job.key, my_gen) {
        if let Ok(mut guard) = media_state.lock()
            && guard.enrich_gen == my_gen
        {
            guard.upgrading = false;
        }
        return;
    }

    if job.want_upgrade {
        let outcome = client.fetch_liriqo(
            &job.track.title,
            &job.track.artist,
            job.track.duration_secs,
            had_lines,
        );
        if !is_still_active(&media_state, &running, &job.key, my_gen) {
            if let Ok(mut guard) = media_state.lock()
                && guard.enrich_gen == my_gen
            {
                guard.upgrading = false;
            }
            return;
        }
        if let Some(better) = outcome.lines
            && has_word_timings(&better)
        {
            active_lines = better;
            active_source = outcome.source.unwrap_or_else(|| "LiriQo".to_owned());
            active_dur = outcome.duration_secs.unwrap_or(0.0);
            if job.cfg.translation.enabled && had_cached_tr {
                need_translation = true;
            }
            // Publish word-synced lines immediately without wiping translated disk cache.
            finish_and_publish(
                &media_state,
                &cache_dir,
                PublishPayload {
                    track: &job.track,
                    key: &job.key,
                    cfg: &job.cfg,
                    lines: active_lines.clone(),
                    tr_lang: "",
                    source: &active_source,
                    lyrics_dur: active_dur,
                    save_cache: !need_translation,
                    gen_id: my_gen,
                    clear_upgrading: false,
                },
            );
        }
    }

    if need_translation && is_still_active(&media_state, &running, &job.key, my_gen) {
        run_bg_translation(
            &media_state,
            &running,
            client,
            &cache_dir,
            &job,
            active_lines,
            (&active_source, active_dur, my_gen),
        );
    }

    if job.want_upgrade
        && let Ok(mut guard) = media_state.lock()
        && guard.enrich_gen == my_gen
    {
        guard.upgrading = false;
    }
}

pub(crate) fn spawn_background_enrich(
    media_state: Arc<Mutex<SharedMedia>>,
    running: Arc<AtomicBool>,
    cache_dir: PathBuf,
    job: BgEnrichJob,
) {
    if !job.want_upgrade && !job.want_translation {
        return;
    }
    let my_gen = {
        let Ok(mut guard) = media_state.lock() else {
            return;
        };
        guard.enrich_gen = guard.enrich_gen.wrapping_add(1);
        guard.upgrading = job.want_upgrade;
        guard.enrich_gen
    };
    let media_state_err = Arc::clone(&media_state);
    if let Ok(mut slot) = ENRICH_PENDING.lock() {
        *slot = Some(EnrichTask {
            media_state,
            running,
            cache_dir,
            job,
            my_gen,
        });
    }
    // Keep at most one background enrich thread alive so rapid skips never stack TLS workers.
    if ENRICH_ACTIVE
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let spawn_res = thread::Builder::new()
        .name("kr-enrich".to_owned())
        .spawn(move || {
            let client = LyricsClient::new();
            loop {
                let next = ENRICH_PENDING.lock().ok().and_then(|mut s| s.take());
                let Some(task) = next else {
                    ENRICH_ACTIVE.store(false, Ordering::Release);
                    let recheck = ENRICH_PENDING
                        .lock()
                        .ok()
                        .and_then(|s| s.is_some().then_some(()));
                    if recheck.is_some()
                        && ENRICH_ACTIVE
                            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                            .is_ok()
                    {
                        continue;
                    }
                    break;
                };
                run_single_enrich_task(&client, task);
            }
        });
    if spawn_res.is_err() {
        ENRICH_ACTIVE.store(false, Ordering::Release);
        if let Ok(mut guard) = media_state_err.lock()
            && guard.enrich_gen == my_gen
        {
            guard.upgrading = false;
        }
    }
}
