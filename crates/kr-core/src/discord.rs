//! Clean-room Discord Rich Presence domain logic and IPC framing.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::config::{DiscordSettings, KASHI_RHYTHM_REPO_URL};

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
const COVER_USER_AGENT: &str = "KashiRhythm/0.3.1 (https://github.com/dayy4dev/kashi-rhythm)";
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

fn names_match(wanted: &str, candidate: &str) -> bool {
    let a = normalize_name(wanted);
    let b = normalize_name(candidate);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a.contains(&b) || b.contains(&a)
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

/// Builds a `SET_ACTIVITY` activity payload, or `None` when presence should be cleared.
pub fn build_activity(
    track: Option<&PresenceTrack>,
    cover_url: Option<&str>,
    cfg: &DiscordSettings,
) -> Option<Value> {
    let track = track?;
    if !track.playing && cfg.clear_on_pause {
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
        if track.duration_secs.is_finite() && track.duration_secs > 0.0 {
            let end_ms = start_ms.saturating_add((track.duration_secs * 1000.0).round() as i64);
            stamps
                .as_object_mut()
                .expect("object")
                .insert("end".to_owned(), json!(end_ms));
        }
        obj.insert("timestamps".to_owned(), stamps);
    }

    let album_text = clip_text(&track.album)
        .filter(|alb| normalize_name(alb) != normalize_name(&track.title))
        .unwrap_or_else(|| "Kashi Rhythm".to_owned());

    let mut assets = json!({ "large_text": album_text });
    if cfg.show_cover
        && let Some(url) = cover_url.filter(|u| u.starts_with("https://"))
    {
        assets
            .as_object_mut()
            .expect("object")
            .insert("large_image".to_owned(), Value::String(url.to_owned()));
    }
    obj.insert("assets".to_owned(), assets);

    if cfg.show_button {
        obj.insert(
            "buttons".to_owned(),
            json!([{ "label": "Kashi Rhythm", "url": KASHI_RHYTHM_REPO_URL }]),
        );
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

/// Bounded in-memory cover URL resolver backed by public Deezer and iTunes endpoints.
pub struct CoverLookup {
    agent: ureq::Agent,
    cache: HashMap<String, Option<String>>,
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

    pub fn lookup(&mut self, title: &str, artist: &str) -> Option<String> {
        let song = strip_title_annotations(title);
        if song.is_empty() {
            return None;
        }
        let singer = primary_artist(artist);
        let key = format!("{}|{}", normalize_name(&song), normalize_name(&singer));
        if let Some(cached) = self.cache.get(&key) {
            return cached.clone();
        }
        let found = self
            .query_deezer(&song, &singer)
            .or_else(|| self.query_itunes(&song, &singer));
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

    fn query_deezer(&self, song: &str, singer: &str) -> Option<String> {
        let q = format!("{singer} {song}").trim().to_owned();
        let url = format!("{DEEZER_SEARCH_URL}?q={}&limit=8", urlencoding::encode(&q));
        let data = self.get_json(&url)?;
        for item in data.get("data")?.as_array()? {
            let item_title = item.get("title").and_then(Value::as_str).unwrap_or("");
            let item_artist = item
                .pointer("/artist/name")
                .and_then(Value::as_str)
                .unwrap_or("");
            if !names_match(song, &strip_title_annotations(item_title)) {
                continue;
            }
            if !singer.is_empty() && !names_match(singer, item_artist) {
                continue;
            }
            let art = item
                .pointer("/album/cover_big")
                .or_else(|| item.pointer("/album/cover_xl"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if art.starts_with("https://") {
                return Some(art.to_owned());
            }
        }
        None
    }

    fn query_itunes(&self, song: &str, singer: &str) -> Option<String> {
        let term = format!("{singer} {song}").trim().to_owned();
        let url = format!(
            "{ITUNES_SEARCH_URL}?term={}&media=music&entity=song&limit=8",
            urlencoding::encode(&term)
        );
        let data = self.get_json(&url)?;
        for item in data.get("results")?.as_array()? {
            let item_title = item.get("trackName").and_then(Value::as_str).unwrap_or("");
            let item_artist = item.get("artistName").and_then(Value::as_str).unwrap_or("");
            if !names_match(song, &strip_title_annotations(item_title)) {
                continue;
            }
            if !singer.is_empty() && !names_match(singer, item_artist) {
                continue;
            }
            let art = item
                .get("artworkUrl100")
                .and_then(Value::as_str)
                .unwrap_or("");
            if art.starts_with("https://") {
                return Some(art.replace("100x100bb", "512x512bb"));
            }
        }
        None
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
        };
        let mut t2 = t1.clone();
        t2.observed_at_ms += 1_500;

        let a1 = build_activity(Some(&t1), Some("https://cdn.example.com/a.jpg"), &cfg);
        let a2 = build_activity(Some(&t2), Some("https://cdn.example.com/a.jpg"), &cfg);
        assert!(same_activity(a1.as_ref(), a2.as_ref()));

        let mut t3 = t1.clone();
        t3.observed_at_ms += 5_000;
        let a3 = build_activity(Some(&t3), Some("https://cdn.example.com/a.jpg"), &cfg);
        assert!(!same_activity(a1.as_ref(), a3.as_ref()));

        let mut paused = t1;
        paused.playing = false;
        assert!(build_activity(Some(&paused), None, &cfg).is_none());

        let mut keep_paused = cfg;
        keep_paused.clear_on_pause = false;
        let paused_act = build_activity(Some(&paused), None, &keep_paused).expect("kept");
        assert!(paused_act.get("timestamps").is_none());
    }
}
