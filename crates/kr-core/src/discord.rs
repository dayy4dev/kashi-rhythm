//! Clean-room Discord Rich Presence domain logic and IPC framing.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
const COVER_USER_AGENT: &str = "KashiRhythm/0.4.0 (https://github.com/dayy4dev/kashi-rhythm)";
const COVER_TIMEOUT_SECS: u64 = 5;

static NONCE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Snapshot of playback metadata pushed to the Discord worker.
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

/// Optional track metadata fetched from public Deezer / iTunes APIs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackMeta {
    pub cover_url: Option<String>,
    pub track_url: Option<String>,
    pub track_source: Option<&'static str>,
    pub duration_secs: Option<f64>,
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

/// Validates an optional Discord external image URL (`https://...` up to 512 chars).
pub fn is_valid_image_url(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.starts_with("https://")
        && trimmed.len() > 10
        && trimmed.len() <= 512
        && !trimmed.chars().any(char::is_whitespace)
}

/// Validates a Discord Application ID snowflake (16 to 22 ASCII digits).
pub fn is_valid_client_id(value: &str) -> bool {
    let len = value.len();
    (16..=22).contains(&len) && value.bytes().all(|b| b.is_ascii_digit())
}

/// Returns current Unix wall time in milliseconds.
pub fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Generates a lightweight unique nonce without pulling in a UUID crate.
pub fn next_nonce() -> String {
    let seq = NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    format!("kr-{nanos:x}-{seq:x}")
}

/// Encodes a Discord Local IPC frame header and JSON payload.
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

/// Decodes an 8-byte little-endian Discord Local IPC header.
pub fn decode_header(header: [u8; 8]) -> Result<(u32, usize), String> {
    let op = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > MAX_FRAME_BYTES {
        return Err("Discord IPC response frame exceeds size limit".to_owned());
    }
    Ok((op, len))
}

/// Collapses whitespace and clips text safely on Unicode character boundaries.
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

fn normalize_name(raw: &str) -> String {
    raw.nfkd()
        .flat_map(char::to_lowercase)
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(
            ch as u32,
            0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF
        )
    })
}

fn names_match(wanted: &str, candidate: &str) -> bool {
    let a = normalize_name(wanted);
    let b = normalize_name(candidate);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a.contains(&b) || b.contains(&a)
}

struct TrackQuery<'a> {
    song: &'a str,
    singer: &'a str,
    album: &'a str,
    duration_secs: f64,
}

fn score_candidate(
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

fn strip_title_annotations(raw: &str) -> String {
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

fn primary_artist(raw: &str) -> String {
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

fn resolve_song_button(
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
        (
            "Listen on Spotify",
            format!("https://open.spotify.com/search/{encoded}"),
        )
    } else if site == "ytmusic" || app.contains("ytm") || app.contains("youtube music") {
        (
            "Listen on YT Music",
            format!("https://music.youtube.com/search?q={encoded}"),
        )
    } else if site == "youtube" {
        (
            "Listen on YouTube",
            format!("https://www.youtube.com/results?search_query={encoded}"),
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

/// Returns `true` when the track originates from a site hidden in Discord settings.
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
    if (app_low.contains("ytm") || app_low.contains("music.youtube")) && matches_hidden("ytmusic") {
        return true;
    }
    false
}

/// Builds a `SET_ACTIVITY` activity payload, or `None` when presence should be cleared.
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

/// Compares two activities while ignoring minor clock drift on timestamps.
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

/// Builds the JSON payload for Discord's `SET_ACTIVITY` command.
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

/// Encodes a Discord IPC handshake frame (`op = 0`).
pub fn handshake_frame(client_id: &str) -> Result<Vec<u8>, String> {
    encode_frame(OP_HANDSHAKE, &json!({ "v": 1, "client_id": client_id }))
}

/// Encodes a Discord IPC `SET_ACTIVITY` frame (`op = 1`).
pub fn activity_frame(pid: u32, activity: Option<&Value>, nonce: &str) -> Result<Vec<u8>, String> {
    encode_frame(OP_FRAME, &set_activity_payload(pid, activity, nonce))
}

/// Validates a handshake reply frame from Discord.
pub fn validate_ready_frame(op: u32, body: &[u8]) -> Result<(), String> {
    let reply: Value = serde_json::from_slice(body)
        .map_err(|e| format!("Invalid Discord handshake reply: {e}"))?;
    if op != OP_FRAME || reply.get("evt").and_then(Value::as_str) != Some("READY") {
        return Err("Discord rejected handshake".to_owned());
    }
    Ok(())
}

/// Validates a command reply frame from Discord.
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

/// Bounded in-memory cover, link, and duration resolver backed by Deezer and iTunes.
pub struct CoverLookup {
    agent: ureq::Agent,
    cache: HashMap<String, Option<TrackMeta>>,
    order: VecDeque<String>,
}

impl Default for CoverLookup {
    fn default() -> Self {
        Self::new()
    }
}

impl CoverLookup {
    pub fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(COVER_TIMEOUT_SECS)))
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            agent,
            cache: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn lookup(
        &mut self,
        title: &str,
        artist: &str,
        album: &str,
        duration_secs: f64,
    ) -> Option<TrackMeta> {
        let song = strip_title_annotations(title);
        if song.is_empty() {
            return None;
        }
        let singer = primary_artist(artist);
        let key = format!(
            "{}|{}|{}",
            normalize_name(&song),
            normalize_name(&singer),
            normalize_name(album)
        );
        if let Some(cached) = self.cache.get(&key) {
            return cached.clone();
        }
        let use_jp = has_cjk(title) || has_cjk(artist) || has_cjk(album);
        let mut best = self
            .query_deezer(&song, &singer, album, duration_secs)
            .into_iter()
            .chain(self.query_itunes(&song, &singer, album, duration_secs, None))
            .max_by_key(|(score, _)| *score);

        if use_jp && best.as_ref().is_none_or(|(s, _)| *s < 110) {
            let jp = self.query_itunes(&song, &singer, album, duration_secs, Some("JP"));
            if let Some((jp_score, jp_meta)) = jp
                && best.as_ref().is_none_or(|(s, _)| jp_score >= *s)
            {
                best = Some((jp_score, jp_meta));
            }
        }
        let found = best.map(|(_, m)| m);
        if self.order.len() >= COVER_CACHE_MAX
            && let Some(oldest) = self.order.pop_front()
        {
            self.cache.remove(&oldest);
        }
        self.order.push_back(key.clone());
        self.cache.insert(key, found.clone());
        found
    }

    fn get_json(&self, url: &str) -> Option<Value> {
        let mut resp = self
            .agent
            .get(url)
            .header("User-Agent", COVER_USER_AGENT)
            .call()
            .ok()?;
        if !(200..300).contains(&resp.status().as_u16()) {
            return None;
        }
        resp.body_mut().read_json::<Value>().ok()
    }

    fn query_deezer(
        &self,
        song: &str,
        singer: &str,
        album: &str,
        duration_secs: f64,
    ) -> Option<(i32, TrackMeta)> {
        let q = format!("{singer} {song}").trim().to_owned();
        let url = format!("{DEEZER_SEARCH_URL}?q={}&limit=8", urlencoding::encode(&q));
        let data = self.get_json(&url)?;
        let mut best: Option<(i32, TrackMeta)> = None;
        for item in data.get("data")?.as_array()? {
            let item_title = item.get("title").and_then(Value::as_str).unwrap_or("");
            let item_artist = item
                .pointer("/artist/name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let item_album = item
                .pointer("/album/title")
                .and_then(Value::as_str)
                .unwrap_or("");
            let cand_dur = item
                .get("duration")
                .and_then(Value::as_f64)
                .filter(|d| *d > 0.0);
            let score = score_candidate(
                &TrackQuery {
                    song,
                    singer,
                    album,
                    duration_secs,
                },
                item_title,
                item_artist,
                item_album,
                cand_dur,
            );
            if score == 0 {
                continue;
            }
            let cover_url = item
                .pointer("/album/cover_big")
                .or_else(|| item.pointer("/album/cover_xl"))
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("https://"))
                .map(str::to_owned);
            let track_url = item
                .get("link")
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("https://"))
                .map(str::to_owned);
            if (cover_url.is_some() || track_url.is_some() || cand_dur.is_some())
                && best.as_ref().is_none_or(|(s, _)| score > *s)
            {
                best = Some((
                    score,
                    TrackMeta {
                        cover_url,
                        track_url,
                        track_source: Some("Deezer"),
                        duration_secs: cand_dur,
                    },
                ));
            }
        }
        best
    }

    fn query_itunes(
        &self,
        song: &str,
        singer: &str,
        album: &str,
        duration_secs: f64,
        country: Option<&str>,
    ) -> Option<(i32, TrackMeta)> {
        let term = format!("{singer} {song}").trim().to_owned();
        let country_param = country.map(|c| format!("&country={c}")).unwrap_or_default();
        let url = format!(
            "{ITUNES_SEARCH_URL}?term={}&media=music&entity=song&limit=8{country_param}",
            urlencoding::encode(&term)
        );
        let data = self.get_json(&url)?;
        let mut best: Option<(i32, TrackMeta)> = None;
        for item in data.get("results")?.as_array()? {
            let item_title = item.get("trackName").and_then(Value::as_str).unwrap_or("");
            let item_artist = item.get("artistName").and_then(Value::as_str).unwrap_or("");
            let item_album = item
                .get("collectionName")
                .and_then(Value::as_str)
                .unwrap_or("");
            let cand_dur = item
                .get("trackTimeMillis")
                .and_then(Value::as_f64)
                .map(|ms| ms / 1000.0)
                .filter(|d| *d > 0.0);
            let score = score_candidate(
                &TrackQuery {
                    song,
                    singer,
                    album,
                    duration_secs,
                },
                item_title,
                item_artist,
                item_album,
                cand_dur,
            );
            if score == 0 {
                continue;
            }
            let cover_url = item
                .get("artworkUrl100")
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("https://"))
                .map(|u| u.replace("100x100bb", "512x512bb"));
            let track_url = item
                .get("trackViewUrl")
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("https://"))
                .map(str::to_owned);
            if (cover_url.is_some() || track_url.is_some() || cand_dur.is_some())
                && best.as_ref().is_none_or(|(s, _)| score > *s)
            {
                best = Some((
                    score,
                    TrackMeta {
                        cover_url,
                        track_url,
                        track_source: Some("Apple Music"),
                        duration_secs: cand_dur,
                    },
                ));
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_client_ids() {
        assert!(is_valid_client_id("1585628312523243614"));
        assert!(is_valid_client_id("1234567890123456"));
        assert!(!is_valid_client_id(""));
        assert!(!is_valid_client_id("12345"));
        assert!(!is_valid_client_id("158562831252324361a"));
    }

    #[test]
    fn encodes_and_decodes_ipc_frames() {
        let payload = json!({ "v": 1, "client_id": "1585628312523243614" });
        let frame = encode_frame(OP_HANDSHAKE, &payload).expect("encode");
        let header: [u8; 8] = frame[..8].try_into().expect("header");
        let (op, len) = decode_header(header).expect("decode");
        assert_eq!(op, OP_HANDSHAKE);
        assert_eq!(len, frame.len() - 8);
        let parsed: Value = serde_json::from_slice(&frame[8..]).expect("json");
        assert_eq!(parsed, payload);
    }

    #[test]
    fn rejects_oversized_ipc_frame_headers() {
        let mut header = [0u8; 8];
        header[..4].copy_from_slice(&OP_FRAME.to_le_bytes());
        header[4..8].copy_from_slice(&((MAX_FRAME_BYTES + 1) as u32).to_le_bytes());
        assert!(decode_header(header).is_err());
    }

    #[test]
    fn clips_multibyte_unicode_safely() {
        assert_eq!(clip_text("a"), None);
        assert_eq!(
            clip_text("  Hello   World  ").as_deref(),
            Some("Hello World")
        );
        let long_jp = "夜".repeat(200);
        let clipped = clip_text(&long_jp).expect("clipped");
        assert_eq!(clipped.chars().count(), TEXT_MAX_CHARS);
        assert!(clipped.ends_with("..."));
    }

    #[test]
    fn builds_and_deduplicates_activity_with_drift_tolerance() {
        let cfg = DiscordSettings {
            enabled: true,
            ..Default::default()
        };
        let t1 = PresenceTrack {
            title: "Blue Bird".to_owned(),
            artist: "Ikimonogakari".to_owned(),
            album: "My Song Your Song".to_owned(),
            duration_secs: 215.0,
            position_secs: 30.0,
            playing: true,
            observed_at_ms: 1_700_000_030_000,
            app_id: "Spotify.exe".to_owned(),
            site: String::new(),
        };
        let meta = TrackMeta {
            cover_url: Some("https://cdn.example.com/a.jpg".to_owned()),
            track_url: Some("https://www.deezer.com/track/42".to_owned()),
            track_source: Some("Deezer"),
            duration_secs: Some(215.0),
        };
        let mut t2 = t1.clone();
        t2.observed_at_ms += 1_500;

        let a1 = build_activity(Some(&t1), Some(&meta), &cfg);
        let a2 = build_activity(Some(&t2), Some(&meta), &cfg);
        assert!(same_activity(a1.as_ref(), a2.as_ref()));

        let buttons = a1
            .as_ref()
            .and_then(|v| v.get("buttons"))
            .and_then(Value::as_array)
            .expect("buttons");
        assert_eq!(buttons.len(), 2);
        assert_eq!(buttons[0]["label"], "Listen on Spotify");
        assert_eq!(buttons[1]["label"], "Kashi Rhythm");

        let mut t3 = t1.clone();
        t3.observed_at_ms += 5_000;
        let a3 = build_activity(Some(&t3), Some(&meta), &cfg);
        assert!(!same_activity(a1.as_ref(), a3.as_ref()));

        let mut no_dur = t1.clone();
        no_dur.duration_secs = 0.0;
        no_dur.app_id = "chrome.exe".to_owned();
        let fallback_act = build_activity(Some(&no_dur), Some(&meta), &cfg).expect("fallback");
        assert!(fallback_act.pointer("/timestamps/end").is_some());
        assert_eq!(fallback_act["buttons"][0]["label"], "Listen on Deezer");
        assert_eq!(
            fallback_act["buttons"][0]["url"],
            "https://www.deezer.com/track/42"
        );

        let mut paused = t1;
        paused.playing = false;
        assert!(build_activity(Some(&paused), None, &cfg).is_none());

        let mut keep_paused = cfg;
        keep_paused.clear_on_pause = false;
        let paused_act = build_activity(Some(&paused), None, &keep_paused).expect("kept");
        assert!(paused_act.get("timestamps").is_none());
        assert_eq!(
            paused_act["assets"]["small_image"],
            DEFAULT_DISCORD_SMALL_ICON_URL
        );

        let mut yt = paused.clone();
        yt.playing = true;
        yt.site = "youtube".to_owned();
        let mut hidden_cfg = keep_paused;
        hidden_cfg.hidden_sites = vec!["youtube".to_owned()];
        assert!(build_activity(Some(&yt), None, &hidden_cfg).is_none());
    }

    #[test]
    fn scores_mixed_cjk_and_romaji_candidates() {
        let query = TrackQuery {
            song: "はつこい",
            singer: "Nakanoke no Itsutsugo",
            album: "TVアニメ「五等分の花嫁」5th Anniversary Best Album",
            duration_secs: 314.5,
        };
        let exact_album = score_candidate(
            &query,
            "はつこい",
            "中野家の五つ子",
            "TVアニメ「五等分の花嫁」5th Anniversary Best Album",
            Some(314.45),
        );
        let ep_match = score_candidate(
            &query,
            "Hatsukoi",
            "中野家の五つ子",
            "Gotobun no Katachi / Hatsukoi - EP",
            Some(314.53),
        );
        let wrong_song = score_candidate(
            &query,
            "Other Song",
            "Someone Else",
            "Other Album",
            Some(190.0),
        );
        assert!(exact_album > ep_match);
        assert!(ep_match > 0);
        assert_eq!(wrong_song, 0);
    }
}
