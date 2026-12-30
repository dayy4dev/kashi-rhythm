//! Disk cache for fetched lyrics.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::config::write_atomic;
use crate::lyrics::model::{CharTiming, Line};

pub const CACHE_VERSION: u32 = 3;
pub const MISSING_TTL_SECS: f64 = 7.0 * 86_400.0;
const DURATION_TOLERANCE_SECS: f64 = 6.0;
const MAX_CACHE_FILES: usize = 500;
const MAX_CACHE_BYTES: u64 = 32 * 1024 * 1024;
const STALE_TMP_SECS: u64 = 3600;

#[derive(Debug, Serialize, Deserialize)]
struct CachedLine {
    t: f64,
    x: String,
    #[serde(default)]
    s: String,
    #[serde(default)]
    c: Option<Vec<[f64; 2]>>,
    #[serde(default)]
    e: Option<f64>,
    #[serde(default)]
    a: String,
    #[serde(default)]
    at: Option<f64>,
    #[serde(default)]
    tr: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct CacheEntry {
    v: u32,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    duration: f64,
    #[serde(default)]
    saved: f64,
    #[serde(default, rename = "final")]
    is_final: bool,
    #[serde(default)]
    tr_lang: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    lyrics_duration: f64,
    lines: Option<Vec<CachedLine>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CacheLookup {
    Miss,
    MissingCached,
    Hit {
        lines: Vec<Line>,
        is_final: bool,
        tr_lang: String,
        source: String,
        lyrics_duration: f64,
    },
}

fn unix_now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Computes the 24-hex-char SHA-1 cache filename stem.
pub fn cache_hash(title: &str, artist: &str) -> String {
    let key = format!("{}|{}", title.to_lowercase(), artist.to_lowercase());
    let digest = Sha1::digest(key.as_bytes());
    let mut out = String::with_capacity(24);
    for byte in &digest[..12] {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub fn cache_path(cache_dir: &Path, title: &str, artist: &str) -> PathBuf {
    cache_dir.join(format!("{}.json", cache_hash(title, artist)))
}

fn line_from_cached(x: CachedLine) -> Line {
    let mut line = Line::new(x.t, x.x);
    line.singer = x.s;
    line.chars = x.c.map(|items| {
        items
            .into_iter()
            .map(|[start, end]| CharTiming { start, end })
            .collect()
    });
    line.end_secs = x.e;
    line.adlib = x.a;
    line.adlib_time_secs = x.at;
    line.translation = x.tr;
    line.sanitize_tail();
    line
}

pub fn cache_load(cache_dir: &Path, title: &str, artist: &str, duration_secs: f64) -> CacheLookup {
    let path = cache_path(cache_dir, title, artist);
    let Ok(text) = fs::read_to_string(&path) else {
        return CacheLookup::Miss;
    };
    let Ok(entry) = serde_json::from_str::<CacheEntry>(&text) else {
        return CacheLookup::Miss;
    };
    if entry.v != CACHE_VERSION {
        let _ = fs::remove_file(&path);
        return CacheLookup::Miss;
    }
    if duration_secs > 0.0
        && entry.duration > 0.0
        && (entry.duration - duration_secs).abs() > DURATION_TOLERANCE_SECS
    {
        return CacheLookup::Miss;
    }
    match entry.lines {
        None => {
            if unix_now_secs() - entry.saved < MISSING_TTL_SECS {
                CacheLookup::MissingCached
            } else {
                CacheLookup::Miss
            }
        }
        Some(items) => CacheLookup::Hit {
            lines: crate::lyrics::parsing::add_pauses(
                crate::lyrics::parsing::strip_inline_cjk_translations(
                    items.into_iter().map(line_from_cached).collect(),
                ),
                4.0,
            ),
            is_final: entry.is_final,
            tr_lang: entry.tr_lang,
            source: entry.source,
            lyrics_duration: entry.lyrics_duration,
        },
    }
}

#[allow(clippy::too_many_arguments)]
pub fn cache_save(
    cache_dir: &Path,
    title: &str,
    artist: &str,
    duration_secs: f64,
    lines: Option<&[Line]>,
    is_final: bool,
    tr_lang: &str,
) -> io::Result<()> {
    cache_save_meta(
        cache_dir,
        title,
        artist,
        duration_secs,
        lines,
        is_final,
        tr_lang,
        "",
        0.0,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn cache_save_meta(
    cache_dir: &Path,
    title: &str,
    artist: &str,
    duration_secs: f64,
    lines: Option<&[Line]>,
    is_final: bool,
    tr_lang: &str,
    source: &str,
    lyrics_duration: f64,
) -> io::Result<()> {
    #[derive(Serialize)]
    struct WriteLine<'a> {
        t: f64,
        x: &'a str,
        s: &'a str,
        c: Option<Vec<[f64; 2]>>,
        e: Option<f64>,
        a: &'a str,
        at: Option<f64>,
        tr: &'a str,
    }

    #[derive(Serialize)]
    struct WriteEntry<'a> {
        v: u32,
        title: &'a str,
        artist: &'a str,
        duration: f64,
        saved: f64,
        #[serde(rename = "final")]
        is_final: bool,
        tr_lang: &'a str,
        #[serde(skip_serializing_if = "str::is_empty")]
        source: &'a str,
        #[serde(skip_serializing_if = "is_zero_f64")]
        lyrics_duration: f64,
        lines: Option<Vec<WriteLine<'a>>>,
    }

    fn is_zero_f64(v: &f64) -> bool {
        *v <= 0.0
    }

    let payload = WriteEntry {
        v: CACHE_VERSION,
        title,
        artist,
        duration: duration_secs,
        saved: unix_now_secs(),
        is_final,
        tr_lang,
        source,
        lyrics_duration,
        lines: lines.map(|list| {
            list.iter()
                .map(|line| WriteLine {
                    t: line.time_secs,
                    x: &line.text,
                    s: &line.singer,
                    c: line
                        .chars
                        .as_ref()
                        .map(|items| items.iter().map(|ct| [ct.start, ct.end]).collect()),
                    e: line.end_secs,
                    a: &line.adlib,
                    at: line.adlib_time_secs,
                    tr: &line.translation,
                })
                .collect()
        }),
    };
    let json = serde_json::to_vec(&payload)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let path = cache_path(cache_dir, title, artist);
    let prev_len = fs::metadata(&path).map(|m| m.len()).ok();
    write_atomic(&path, &json)?;
    if prev_len.is_none_or(|n| json.len() as u64 > n) {
        cache_prune(cache_dir);
    }
    Ok(())
}

fn is_tmp_cache_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    name.starts_with(".tmp-") && name.ends_with(".tmp")
}

fn cache_prune(cache_dir: &Path) {
    let Ok(entries) = fs::read_dir(cache_dir) else {
        return;
    };
    let now = SystemTime::now();
    let mut files: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    let mut total_bytes = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let mtime = meta.modified().unwrap_or(UNIX_EPOCH);
        if is_tmp_cache_file(&path) {
            if now
                .duration_since(mtime)
                .is_ok_and(|d| d.as_secs() >= STALE_TMP_SECS)
            {
                let _ = fs::remove_file(&path);
            }
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            let len = meta.len();
            total_bytes = total_bytes.saturating_add(len);
            files.push((mtime, len, path));
        }
    }
    if files.len() <= MAX_CACHE_FILES && total_bytes <= MAX_CACHE_BYTES {
        return;
    }
    files.sort_by_key(|(mtime, _, _)| *mtime);
    let mut count = files.len();
    for (_, len, path) in files {
        if count <= MAX_CACHE_FILES && total_bytes <= MAX_CACHE_BYTES {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            count = count.saturating_sub(1);
            total_bytes = total_bytes.saturating_sub(len);
        }
    }
}

pub fn cache_stats(cache_dir: &Path) -> (usize, u64) {
    let Ok(entries) = fs::read_dir(cache_dir) else {
        return (0, 0);
    };
    let mut count = 0usize;
    let mut bytes = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("json")
            && let Ok(meta) = entry.metadata()
            && meta.is_file()
        {
            count += 1;
            bytes = bytes.saturating_add(meta.len());
        }
    }
    (count, bytes)
}

pub fn cache_clear(cache_dir: &Path) -> io::Result<usize> {
    let entries = match fs::read_dir(cache_dir) {
        Ok(e) => e,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(err) => return Err(err),
    };
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("json")
            && fs::remove_file(&path).is_ok()
        {
            removed += 1;
        } else if is_tmp_cache_file(&path) {
            let _ = fs::remove_file(&path);
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_24_lowercase_hex_chars_case_insensitive() {
        let a = cache_hash("Kawaikutegomen", "HoneyWorks");
        let b = cache_hash("kawaikutegomen", "honeyworks");
        assert_eq!(a, b);
        assert_eq!(a.len(), 24);
        assert!(
            a.bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
    }

    #[test]
    fn cache_round_trips_lines_and_translation_lang() {
        let dir = std::env::temp_dir().join(format!("kr-cache-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let mut line = Line::new(12.5, "Hello world");
        line.translation = "Halo dunia".to_owned();
        cache_save(&dir, "Song", "Artist", 200.0, Some(&[line]), true, "id").expect("save");

        match cache_load(&dir, "Song", "Artist", 202.0) {
            CacheLookup::Hit {
                lines,
                is_final,
                tr_lang,
                ..
            } => {
                assert!(is_final);
                assert_eq!(tr_lang, "id");
                assert_eq!(lines.len(), 1);
                assert_eq!(lines[0].translation, "Halo dunia");
            }
            other => panic!("expected Hit, got {other:?}"),
        }

        assert_eq!(cache_load(&dir, "Song", "Artist", 240.0), CacheLookup::Miss);

        cache_save(&dir, "Unknown", "Artist", 180.0, None, true, "").expect("save missing");
        assert_eq!(
            cache_load(&dir, "Unknown", "Artist", 180.0),
            CacheLookup::MissingCached
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stats_and_clear_only_touch_json_cache_files() {
        let dir = std::env::temp_dir().join(format!("kr-cache-clear-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join("aaa.json"), b"{}").expect("write json");
        fs::write(dir.join(".tmp-123-456.tmp"), b"stale").expect("write tmp");
        fs::write(dir.join("keep.txt"), b"ok").expect("write txt");

        let (count, bytes) = cache_stats(&dir);
        assert_eq!(count, 1);
        assert_eq!(bytes, 2);

        let removed = cache_clear(&dir).expect("clear");
        assert_eq!(removed, 1);
        assert_eq!(cache_stats(&dir), (0, 0));
        assert!(!dir.join(".tmp-123-456.tmp").exists());
        assert!(dir.join("keep.txt").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
