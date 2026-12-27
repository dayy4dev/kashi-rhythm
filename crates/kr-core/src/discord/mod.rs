mod lookup;
#[cfg(test)]
mod tests;

pub use lookup::CoverLookup;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::config::{DEFAULT_DISCORD_SMALL_ICON_URL, DiscordSettings, KASHI_RHYTHM_REPO_URL};
use crate::sites::{site_of_host, site_of_text};

pub type ActivityValue = Value;

pub const OP_HANDSHAKE: u32 = 0;
pub const OP_FRAME: u32 = 1;
pub const OP_CLOSE: u32 = 2;

pub const ACTIVITY_TYPE_LISTENING: u8 = 2;
pub const MIN_UPDATE_GAP_SECS: f64 = 4.0;
pub const RETRY_INTERVAL_SECS: f64 = 15.0;
pub const DRIFT_TOLERANCE_MS: i64 = 2_500;
pub const TEXT_MAX_CHARS: usize = 128;
pub const MAX_FRAME_BYTES: usize = 1_048_576;
pub const COVER_CACHE_MAX: usize = 128;

const DEEZER_SEARCH_URL: &str = "https://api.deezer.com/search";
const ITUNES_SEARCH_URL: &str = "https://itunes.apple.com/search";
const ODESLI_LINKS_URL: &str = "https://api.song.link/v1-alpha.1/links";
const COVER_USER_AGENT: &str = "KashiRhythm/0.6.7 (https://github.com/dayy4dev/kashi-rhythm)";
const COVER_TIMEOUT_SECS: u64 = 5;

static NONCE_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq)]
pub struct PresenceTrack {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: f64,
    pub position_secs: f64,
    pub playing: bool,
    pub observed_at_ms: i64,
    pub app_id: String,
    pub site: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackMeta {
    pub cover_url: Option<String>,
    pub track_url: Option<String>,
    pub track_source: Option<&'static str>,
    pub duration_secs: Option<f64>,
    pub spotify_url: Option<String>,
    pub ytmusic_url: Option<String>,
    pub youtube_url: Option<String>,
}

impl PresenceTrack {
    pub fn cache_key(&self) -> String {
        format!(
            "{}|{}",
            self.title.trim().to_lowercase(),
            self.artist.trim().to_lowercase()
        )
    }
}

pub fn is_valid_image_url(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.starts_with("https://")
        && trimmed.len() > 10
        && trimmed.len() <= 512
        && !trimmed.chars().any(char::is_whitespace)
}

pub fn is_valid_client_id(value: &str) -> bool {
    let len = value.len();
    (16..=22).contains(&len) && value.bytes().all(|b| b.is_ascii_digit())
}

pub fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn next_nonce() -> String {
    let seq = NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    format!("kr-{nanos:x}-{seq:x}")
}

pub fn encode_frame(op: u32, payload: &Value) -> Result<Vec<u8>, String> {
    let body = serde_json::to_vec(payload).map_err(|e| format!("Failed to encode frame: {e}"))?;
    if body.len() > MAX_FRAME_BYTES {
        return Err("Discord IPC payload exceeds size limit".to_owned());
    }
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn decode_header(header: [u8; 8]) -> Result<(u32, usize), String> {
    let op = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > MAX_FRAME_BYTES {
        return Err("Discord IPC response frame exceeds size limit".to_owned());
    }
    Ok((op, len))
}

pub fn clip_text(raw: &str) -> Option<String> {
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let char_count = collapsed.chars().count();
    if char_count < 2 {
        return None;
    }
    if char_count <= TEXT_MAX_CHARS {
        return Some(collapsed);
    }
    let mut clipped: String = collapsed.chars().take(TEXT_MAX_CHARS - 3).collect();
    clipped.push_str("...");
    Some(clipped)
}

pub(crate) fn normalize_name(raw: &str) -> String {
    raw.nfkd()
        .flat_map(char::to_lowercase)
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}

pub(crate) fn has_cjk(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(
            ch as u32,
            0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF
        )
    })
}

pub(crate) fn names_match(wanted: &str, candidate: &str) -> bool {
    let a = normalize_name(wanted);
    let b = normalize_name(candidate);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a.contains(&b) || b.contains(&a)
}

pub(crate) struct TrackQuery<'a> {
    song: &'a str,
    singer: &'a str,
    album: &'a str,
    duration_secs: f64,
}

pub(crate) fn score_candidate(
    query: &TrackQuery<'_>,
    cand_title: &str,
    cand_artist: &str,
    cand_album: &str,
    cand_dur: Option<f64>,
) -> i32 {
    let title_ok = names_match(query.song, &strip_title_annotations(cand_title));
    let artist_ok = query.singer.is_empty() || names_match(query.singer, cand_artist);
    let album_ok = !query.album.is_empty() && names_match(query.album, cand_album);
    let dur_diff = cand_dur
        .filter(|d| *d > 0.0 && query.duration_secs > 0.0)
        .map(|d| (d - query.duration_secs).abs());
    let dur_exact = dur_diff.is_some_and(|d| d <= 3.0);
    let dur_close = dur_diff.is_some_and(|d| d <= 6.0);
    let script_mismatch = has_cjk(query.song) != has_cjk(cand_title)
        || (!query.singer.is_empty() && has_cjk(query.singer) != has_cjk(cand_artist));

    let mut score = 0;
    if title_ok && artist_ok {
        score += 100;
    } else if title_ok && album_ok {
        score += 90;
    } else if title_ok && dur_exact {
        score += 80;
    } else if album_ok && (dur_close || script_mismatch) {
        score += 75;
    } else if script_mismatch && dur_exact && !cand_title.is_empty() {
        // Mixed romaji/CJK metadata (e.g. Spotify vs iTunes JP) rarely matches substrings.
        score += 60;
    } else {
        return 0;
    }

    if album_ok {
        score += 25;
    }
    if dur_exact {
        score += 15;
    } else if dur_close {
        score += 8;
    }
    score
}

pub(crate) fn strip_title_annotations(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut depth_paren = 0u32;
    let mut depth_bracket = 0u32;
    for ch in raw.chars() {
        match ch {
            '(' => depth_paren += 1,
            ')' if depth_paren > 0 => depth_paren -= 1,
            '[' => depth_bracket += 1,
            ']' if depth_bracket > 0 => depth_bracket -= 1,
            _ if depth_paren == 0 && depth_bracket == 0 => out.push(ch),
            _ => {}
        }
    }
    let lower = out.to_ascii_lowercase();
    for marker in [" feat.", " feat ", " ft.", " ft ", " featuring "] {
        if let Some(pos) = lower.find(marker) {
            out.truncate(pos);
            break;
        }
    }
    out.split(" - ").next().unwrap_or(&out).trim().to_owned()
}

pub(crate) fn primary_artist(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .strip_suffix(" - Topic")
        .unwrap_or(raw.trim())
        .trim();
    let mut end = trimmed.len();
    for sep in [",", "&", "/", ";", "、", " feat.", " ft.", " with ", " x "] {
        if let Some(idx) = trimmed.to_ascii_lowercase().find(sep) {
            end = end.min(idx);
        }
    }
    trimmed[..end].trim().to_owned()
}

pub(crate) fn resolve_song_button(
    track: &PresenceTrack,
    meta: Option<&TrackMeta>,
) -> Option<(&'static str, String)> {
    let query_raw = format!("{} {}", track.artist.trim(), track.title.trim())
        .trim()
        .to_owned();
    if query_raw.is_empty() {
        return None;
    }
    let encoded = urlencoding::encode(&query_raw);
    let site = track.site.to_ascii_lowercase();
    let app = track.app_id.to_ascii_lowercase();

    let (label, url) = if (site == "deezer" || app.contains("deezer"))
        && let Some(link) = meta
            .and_then(|m| m.track_url.as_deref())
            .filter(|u| u.starts_with("https://www.deezer.com/"))
    {
        ("Listen on Deezer", link.to_owned())
    } else if (site == "applemusic" || app.contains("apple"))
        && let Some(link) = meta
            .and_then(|m| m.track_url.as_deref())
            .filter(|u| u.starts_with("https://music.apple.com/"))
    {
        ("Listen on Apple Music", link.to_owned())
    } else if site == "spotify" || app.contains("spotify") {
        let direct = meta
            .and_then(|m| m.spotify_url.as_deref())
            .filter(|u| u.starts_with("https://open.spotify.com/"));
        (
            "Listen on Spotify",
            direct.map_or_else(
                || format!("https://open.spotify.com/search/{encoded}"),
                str::to_owned,
            ),
        )
    } else if site == "ytmusic" || app.contains("ytm") || app.contains("youtube music") {
        let direct = meta
            .and_then(|m| m.ytmusic_url.as_deref())
            .filter(|u| u.starts_with("https://music.youtube.com/"));
        (
            "Listen on YT Music",
            direct.map_or_else(
                || format!("https://music.youtube.com/search?q={encoded}"),
                str::to_owned,
            ),
        )
    } else if site == "youtube" {
        let direct = meta.and_then(|m| m.youtube_url.as_deref()).filter(|u| {
            u.starts_with("https://www.youtube.com/") || u.starts_with("https://youtu.be/")
        });
        (
            "Listen on YouTube",
            direct.map_or_else(
                || format!("https://www.youtube.com/results?search_query={encoded}"),
                str::to_owned,
            ),
        )
    } else if let Some(m) = meta
        && let Some(link) = m.track_url.as_deref().filter(|u| u.starts_with("https://"))
    {
        let lbl = match m.track_source {
            Some("Apple Music") => "Listen on Apple Music",
            _ => "Listen on Deezer",
        };
        (lbl, link.to_owned())
    } else {
        (
            "Find Song",
            format!("https://music.youtube.com/search?q={encoded}"),
        )
    };

    if url.len() <= 512 && label.len() <= 32 {
        Some((label, url))
    } else {
        None
    }
}

pub fn is_track_hidden(track: &PresenceTrack, hidden_sites: &[String]) -> bool {
    if hidden_sites.is_empty() {
        return false;
    }
    let matches_hidden = |sid: &str| {
        hidden_sites
            .iter()
            .any(|hidden| hidden.eq_ignore_ascii_case(sid))
    };
    if !track.site.is_empty() && matches_hidden(&track.site) {
        return true;
    }
    if let Some(sid) = site_of_host(&track.artist)
        && matches_hidden(sid)
    {
        return true;
    }
    if let Some(sid) = site_of_text(&track.app_id)
        && matches_hidden(sid)
    {
        return true;
    }
    let app_low = track.app_id.to_ascii_lowercase();
    (app_low.contains("ytm") || app_low.contains("music.youtube")) && matches_hidden("ytmusic")
}

pub fn build_activity(
    track: Option<&PresenceTrack>,
    meta: Option<&TrackMeta>,
    cfg: &DiscordSettings,
) -> Option<Value> {
    let track = track?;
    if !track.playing && cfg.clear_on_pause {
        return None;
    }
    if is_track_hidden(track, &cfg.hidden_sites) {
        return None;
    }
    let title = clip_text(&track.title)?;
    let mut activity = json!({
        "type": ACTIVITY_TYPE_LISTENING,
        "details": title,
    });

    let obj = activity.as_object_mut()?;
    if let Some(artist) = clip_text(&track.artist) {
        obj.insert("state".to_owned(), Value::String(artist));
    }

    if track.playing {
        let pos_ms = (track.position_secs.max(0.0) * 1000.0).round() as i64;
        let start_ms = track.observed_at_ms.saturating_sub(pos_ms);
        let mut stamps = json!({ "start": start_ms });
        let duration_secs = if track.duration_secs.is_finite() && track.duration_secs > 0.0 {
            track.duration_secs
        } else {
            meta.and_then(|m| m.duration_secs)
                .filter(|d| d.is_finite() && *d > 0.0)
                .unwrap_or(0.0)
        };
        if duration_secs > 0.0 {
            let end_ms = start_ms.saturating_add((duration_secs * 1000.0).round() as i64);
            stamps
                .as_object_mut()
                .expect("object")
                .insert("end".to_owned(), json!(end_ms));
        }
        obj.insert("timestamps".to_owned(), stamps);
    }

    let large_text = if let Some(artist) = clip_text(&track.artist) {
        clip_text(&format!("{title} - {artist}")).unwrap_or_else(|| title.clone())
    } else {
        title.clone()
    };

    let mut assets = json!({ "large_text": large_text });
    if cfg.show_cover
        && let Some(url) = meta
            .and_then(|m| m.cover_url.as_deref())
            .filter(|u| u.starts_with("https://"))
    {
        assets
            .as_object_mut()
            .expect("object")
            .insert("large_image".to_owned(), Value::String(url.to_owned()));
    }
    if cfg.show_small_image {
        let custom = cfg.small_image_url.trim();
        let small_url = if is_valid_image_url(custom) {
            custom
        } else {
            DEFAULT_DISCORD_SMALL_ICON_URL
        };
        let aobj = assets.as_object_mut().expect("object");
        aobj.insert(
            "small_image".to_owned(),
            Value::String(small_url.to_owned()),
        );
        aobj.insert(
            "small_text".to_owned(),
            Value::String("Kashi Rhythm".to_owned()),
        );
    }
    obj.insert("assets".to_owned(), assets);

    let mut buttons = Vec::with_capacity(2);
    if cfg.show_song_button
        && let Some((label, url)) = resolve_song_button(track, meta)
    {
        buttons.push(json!({ "label": label, "url": url }));
    }
    if cfg.show_button && buttons.len() < 2 {
        buttons.push(json!({ "label": "Kashi Rhythm", "url": KASHI_RHYTHM_REPO_URL }));
    }
    if !buttons.is_empty() {
        obj.insert("buttons".to_owned(), Value::Array(buttons));
    }

    Some(activity)
}

pub fn same_activity(a: Option<&Value>, b: Option<&Value>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return a.is_none() && b.is_none();
    };
    let (Some(ao), Some(bo)) = (a.as_object(), b.as_object()) else {
        return a == b;
    };
    if ao.len() != bo.len() {
        return false;
    }
    for (key, av) in ao {
        let Some(bv) = bo.get(key) else {
            return false;
        };
        if key == "timestamps" {
            if !timestamps_close(av, bv) {
                return false;
            }
        } else if av != bv {
            return false;
        }
    }
    true
}

fn timestamps_close(a: &Value, b: &Value) -> bool {
    let (Some(ao), Some(bo)) = (a.as_object(), b.as_object()) else {
        return a == b;
    };
    if ao.len() != bo.len() {
        return false;
    }
    for (k, av) in ao {
        let Some(bv) = bo.get(k) else {
            return false;
        };
        match (av.as_i64(), bv.as_i64()) {
            (Some(x), Some(y)) if (x - y).abs() <= DRIFT_TOLERANCE_MS => {}
            _ => return false,
        }
    }
    true
}

pub fn set_activity_payload(pid: u32, activity: Option<&Value>, nonce: &str) -> Value {
    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": activity,
        },
        "nonce": nonce,
    })
}

pub fn handshake_frame(client_id: &str) -> Result<Vec<u8>, String> {
    encode_frame(OP_HANDSHAKE, &json!({ "v": 1, "client_id": client_id }))
}

pub fn activity_frame(pid: u32, activity: Option<&Value>, nonce: &str) -> Result<Vec<u8>, String> {
    encode_frame(OP_FRAME, &set_activity_payload(pid, activity, nonce))
}

pub fn validate_ready_frame(op: u32, body: &[u8]) -> Result<(), String> {
    let reply: Value = serde_json::from_slice(body)
        .map_err(|e| format!("Invalid Discord handshake reply: {e}"))?;
    if op != OP_FRAME || reply.get("evt").and_then(Value::as_str) != Some("READY") {
        return Err("Discord rejected handshake".to_owned());
    }
    Ok(())
}

pub fn validate_reply_frame(op: u32, body: &[u8]) -> Result<(), String> {
    if op == OP_CLOSE {
        return Err("Discord closed the connection".to_owned());
    }
    if body.is_empty() {
        return Ok(());
    }
    let reply: Value =
        serde_json::from_slice(body).map_err(|e| format!("Invalid Discord reply: {e}"))?;
    if reply.get("evt").and_then(Value::as_str) == Some("ERROR") {
        let msg = reply
            .pointer("/data/message")
            .and_then(Value::as_str)
            .unwrap_or("Discord IPC error");
        return Err(msg.to_owned());
    }
    Ok(())
}
