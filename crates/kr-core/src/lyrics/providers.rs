//! Lyrics providers (NetEase, LRCLIB, LiriQo) and line translation.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde_json::Value;

use crate::config::LyricSource;
use crate::lyrics::model::{Line, build_line, normalize_text};
use crate::lyrics::parsing;

pub const LRCLIB_API: &str = "https://lrclib.net/api";
pub const NETEASE_API: &str = "https://music.163.com/api";
pub const LIRIQO_API: &str = "https://api.liriqo-alfarrizi.my.id/v1/lyrics";
pub const TRANSLATE_API: &str = "https://translate.googleapis.com/translate_a/single";

const USER_AGENT: &str = "KashiRhythm/0.2.0 (https://github.com/dayy4dev/kashi-rhythm)";
const NETEASE_UA: &str = "Mozilla/5.0";
const LIRIQO_RESYNC: usize = 12;

static VERSION_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(live|remix|instrumental|cover|karaoke|acoustic|sped up|slowed|nightcore|8d|伴奏|现场)\b").unwrap()
});
static TTML_LINE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<p\b([^>]*)>(.*?)</p>").unwrap());
static TTML_KEY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\bkey="([^"]*)""#).unwrap());
static TTML_SPAN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<span\b[^>]*\bbegin=[^>]*>([^<]*)</span>").unwrap());

/// Result of a lyrics fetch indicating whether failures were transient network errors.
#[derive(Debug, Clone)]
pub struct FetchOutcome {
    pub lines: Option<Vec<Line>>,
    /// `true` when safe to cache negatively (no transient HTTP 429/5xx or network failure).
    pub cacheable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricCandidateSource {
    NetEase,
    LrcLib,
}

impl LyricCandidateSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::NetEase => "NetEase",
            Self::LrcLib => "LRCLIB",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LyricCandidate {
    pub provider: LyricCandidateSource,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: f64,
    pub has_synced: bool,
    pub synced_lrc: Option<String>,
}

pub struct LyricsClient {
    agent: ureq::Agent,
    liriqo_agent: ureq::Agent,
}

impl Default for LyricsClient {
    fn default() -> Self {
        Self::new()
    }
}

impl LyricsClient {
    pub fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(8)))
            .http_status_as_error(false)
            .build()
            .into();
        let liriqo_agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            agent,
            liriqo_agent,
        }
    }

    fn get_json(
        agent: &ureq::Agent,
        url: &str,
        headers: &[(&str, &str)],
        failed: &mut bool,
    ) -> Option<Value> {
        let mut req = agent.get(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let mut resp = match req.call() {
            Ok(r) => r,
            Err(_) => {
                *failed = true;
                return None;
            }
        };
        let status = resp.status().as_u16();
        if status >= 500 || status == 429 {
            *failed = true;
            return None;
        }
        if !(200..300).contains(&status) {
            return None;
        }
        match resp.body_mut().read_json::<Value>() {
            Ok(val) => Some(val),
            Err(_) => {
                *failed = true;
                None
            }
        }
    }

    fn lrclib_get(
        &self,
        path: &str,
        params: &[(&str, String)],
        failed: &mut bool,
    ) -> Option<Value> {
        let query = encode_query(params);
        let url = format!("{LRCLIB_API}/{path}?{query}");
        Self::get_json(&self.agent, &url, &[("User-Agent", USER_AGENT)], failed)
    }

    fn best_lrclib(results: Option<&Value>, duration_secs: f64) -> Option<String> {
        let list = results?.as_array()?;
        let mut synced: Vec<&Value> = list
            .iter()
            .filter(|r| {
                r.get("syncedLyrics")
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.is_empty())
            })
            .collect();
        if synced.is_empty() {
            return None;
        }
        if duration_secs > 0.0 {
            synced.sort_by(|a, b| {
                let da = (a.get("duration").and_then(Value::as_f64).unwrap_or(0.0) - duration_secs)
                    .abs();
                let db = (b.get("duration").and_then(Value::as_f64).unwrap_or(0.0) - duration_secs)
                    .abs();
                da.total_cmp(&db)
            });
            let best_diff = (synced[0]
                .get("duration")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                - duration_secs)
                .abs();
            if best_diff > 15.0 {
                return None;
            }
        }
        synced[0]
            .get("syncedLyrics")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    fn lrclib_strict(
        &self,
        track: &str,
        artist: &str,
        album: &str,
        duration_secs: f64,
        failed: &mut bool,
    ) -> Option<Vec<Line>> {
        if artist.is_empty() {
            return None;
        }
        let mut params = vec![
            ("track_name", track.to_owned()),
            ("artist_name", artist.to_owned()),
        ];
        if !album.is_empty() {
            params.push(("album_name", album.to_owned()));
        }
        if duration_secs > 0.0 {
            params.push(("duration", duration_secs.round().to_string()));
        }
        if let Some(hit) = self.lrclib_get("get", &params, failed)
            && let Some(lrc) = hit.get("syncedLyrics").and_then(Value::as_str)
            && !lrc.is_empty()
        {
            return Some(parsing::parse_lrc(lrc));
        }
        let search_params = vec![
            ("track_name", track.to_owned()),
            ("artist_name", artist.to_owned()),
        ];
        let hit = self.lrclib_get("search", &search_params, failed);
        let lrc = Self::best_lrclib(hit.as_ref(), duration_secs)?;
        Some(parsing::parse_lrc(&lrc))
    }

    fn lrclib_loose(
        &self,
        track: &str,
        artist: &str,
        duration_secs: f64,
        failed: &mut bool,
    ) -> Option<Vec<Line>> {
        let q = format!("{artist} {track}").trim().to_owned();
        let hit = self.lrclib_get("search", &[("q", q)], failed);
        let lrc = Self::best_lrclib(hit.as_ref(), duration_secs)?;
        Some(parsing::parse_lrc(&lrc))
    }

    fn netease_search(
        &self,
        track: &str,
        artist: &str,
        duration_secs: f64,
        failed: &mut bool,
    ) -> Vec<(bool, u64)> {
        let q = urlencoding::encode(format!("{track} {artist}").trim()).into_owned();
        let url = format!("{NETEASE_API}/search/get?s={q}&type=1&limit=10");
        let headers = [
            ("User-Agent", NETEASE_UA),
            ("Referer", "https://music.163.com/"),
        ];
        let Some(res) = Self::get_json(&self.agent, &url, &headers, failed) else {
            return Vec::new();
        };
        score_netease_hits(&res, track, artist, duration_secs)
    }

    fn netease_lyrics(
        &self,
        ids: &[u64],
        failed: &mut bool,
    ) -> (Option<Vec<Line>>, Option<Vec<Line>>) {
        let headers = [
            ("User-Agent", NETEASE_UA),
            ("Referer", "https://music.163.com/"),
        ];
        let mut line_level: Option<Vec<Line>> = None;
        for &sid in ids {
            let url = format!("{NETEASE_API}/song/lyric/v1?id={sid}&lv=1&yv=1&tv=-1");
            let Some(ly) = Self::get_json(&self.agent, &url, &headers, failed) else {
                continue;
            };
            if let Some(yrc) = ly.pointer("/yrc/lyric").and_then(Value::as_str)
                && !yrc.is_empty()
            {
                let words = parsing::parse_yrc(yrc);
                if words.len() >= 3 {
                    return (Some(words), None);
                }
            }
            if line_level.is_none()
                && let Some(lrc) = ly.pointer("/lrc/lyric").and_then(Value::as_str)
                && !lrc.is_empty()
            {
                let parsed = parsing::parse_lrc(lrc);
                if parsed.len() >= 3 {
                    line_level = Some(parsed);
                }
            }
        }
        (None, line_level)
    }

    fn netease_pass(
        &self,
        found: &[Vec<(bool, u64)>],
        sure: bool,
        limit: usize,
        failed: &mut bool,
    ) -> (Option<Vec<Line>>, Option<Vec<Line>>) {
        let mut fallback: Option<Vec<Line>> = None;
        for hits in found {
            let ids: Vec<u64> = hits
                .iter()
                .filter(|(ok, _)| *ok == sure)
                .map(|(_, sid)| *sid)
                .take(limit)
                .collect();
            let (words, ne_lines) = self.netease_lyrics(&ids, failed);
            if let Some(w) = words {
                return (Some(parsing::add_pauses(w, 4.0)), None);
            }
            if fallback.is_none() {
                fallback = ne_lines;
            }
        }
        (None, fallback)
    }

    pub fn fetch_lyrics_ex(
        &self,
        title: &str,
        artist: &str,
        album: &str,
        duration_secs: f64,
        source: LyricSource,
    ) -> FetchOutcome {
        let mut failed = false;
        let all_candidates = parsing::candidates(title, artist);
        let found: Vec<Vec<(bool, u64)>> = if source == LyricSource::LrcLib {
            Vec::new()
        } else {
            all_candidates
                .iter()
                .map(|(t, a)| self.netease_search(t, a, duration_secs, &mut failed))
                .collect()
        };
        let lrclib_candidates: &[(String, String)] = if source == LyricSource::NetEase {
            &[]
        } else {
            &all_candidates
        };

        let (mut lines, fallback) = self.netease_pass(&found, true, 3, &mut failed);
        for (t, a) in lrclib_candidates {
            if lines.is_some() {
                break;
            }
            lines = self.lrclib_strict(t, a, album, duration_secs, &mut failed);
        }
        lines = lines.or(fallback);
        if lines.is_none() {
            let (ne_loose, ne_fb) = self.netease_pass(&found, false, 2, &mut failed);
            lines = ne_loose.or(ne_fb);
        }
        for (t, a) in lrclib_candidates {
            if lines.is_some() {
                break;
            }
            lines = self.lrclib_loose(t, a, duration_secs, &mut failed);
        }
        if let Some(ref mut found_lines) = lines
            && parsing::has_masked(found_lines)
        {
            for (t, a) in lrclib_candidates {
                if let Some(reference) = self.lrclib_strict(t, a, album, duration_secs, &mut failed)
                {
                    parsing::restore_masked(found_lines, &reference);
                    break;
                }
            }
        }

        let tidied = lines.map(|l| tidy(l, title, artist));
        let cacheable = !(tidied.is_none() && failed);
        FetchOutcome {
            lines: tidied,
            cacheable,
        }
    }

    pub fn fetch_liriqo(
        &self,
        title: &str,
        artist: &str,
        duration_secs: f64,
        want_words: bool,
    ) -> FetchOutcome {
        let mut params = vec![("title", title.to_owned()), ("fast", "1".to_owned())];
        if !artist.is_empty() {
            params.push(("artist", artist.to_owned()));
        }
        if duration_secs > 0.0 {
            params.push(("duration", duration_secs.round().to_string()));
        }
        let url = format!("{LIRIQO_API}?{}", encode_query(&params));
        let mut failed = false;
        let Some(data) = Self::get_json(
            &self.liriqo_agent,
            &url,
            &[("User-Agent", USER_AGENT)],
            &mut failed,
        ) else {
            return FetchOutcome {
                lines: None,
                cacheable: !failed,
            };
        };
        let Some(track) = data.get("primary").and_then(Value::as_object) else {
            return FetchOutcome {
                lines: None,
                cacheable: true,
            };
        };
        if !liriqo_matches(&data, title, duration_secs) {
            return FetchOutcome {
                lines: None,
                cacheable: true,
            };
        }
        let lines = parse_liriqo(track);
        if lines.len() < 3 || (want_words && !has_word_timings(&lines)) {
            return FetchOutcome {
                lines: None,
                cacheable: true,
            };
        }
        let tidied = parsing::add_pauses(parsing::strip_credits(lines, title, artist), 4.0);
        FetchOutcome {
            lines: Some(parsing::split_adlibs(parsing::extract_singers(
                tidied, artist,
            ))),
            cacheable: true,
        }
    }

    /// Searches LRCLIB and NetEase for candidate synced lyrics matching a free-text query.
    pub fn search_candidates(&self, query: &str, limit_per_provider: usize) -> Vec<LyricCandidate> {
        let q = query.trim();
        if q.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut failed = false;

        if let Some(items) = self
            .lrclib_get("search", &[("q", q.to_owned())], &mut failed)
            .and_then(|v| v.as_array().cloned())
        {
            for item in items.into_iter().take(limit_per_provider.max(1) * 2) {
                let synced = item
                    .get("syncedLyrics")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let Some(lrc) = synced else {
                    continue;
                };
                let title = item
                    .get("trackName")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                if title.is_empty() {
                    continue;
                }
                let artist = item
                    .get("artistName")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let album = item
                    .get("albumName")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let duration_secs = item.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
                let id = item
                    .get("id")
                    .and_then(Value::as_u64)
                    .map(|n| n.to_string())
                    .unwrap_or_default();
                out.push(LyricCandidate {
                    provider: LyricCandidateSource::LrcLib,
                    id,
                    title,
                    artist,
                    album,
                    duration_secs,
                    has_synced: true,
                    synced_lrc: Some(lrc),
                });
                if out.len() >= limit_per_provider {
                    break;
                }
            }
        }

        let ne_q = urlencoding::encode(q).into_owned();
        let ne_url = format!(
            "{NETEASE_API}/search/get?s={ne_q}&type=1&limit={}",
            limit_per_provider.max(1)
        );
        let headers = [
            ("User-Agent", NETEASE_UA),
            ("Referer", "https://music.163.com/"),
        ];
        if let Some(songs) =
            Self::get_json(&self.agent, &ne_url, &headers, &mut failed).and_then(|v| {
                v.pointer("/result/songs")
                    .and_then(Value::as_array)
                    .cloned()
            })
        {
            for song in songs.into_iter().take(limit_per_provider) {
                let Some(id) = song.get("id").and_then(Value::as_u64) else {
                    continue;
                };
                let title = song
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                if title.is_empty() {
                    continue;
                }
                let artist = song
                    .get("artists")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|a| a.get("name").and_then(Value::as_str))
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                let album = song
                    .pointer("/album/name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let duration_secs = song
                    .get("duration")
                    .and_then(Value::as_f64)
                    .map(|ms| ms / 1000.0)
                    .unwrap_or(0.0);
                out.push(LyricCandidate {
                    provider: LyricCandidateSource::NetEase,
                    id: id.to_string(),
                    title,
                    artist,
                    album,
                    duration_secs,
                    has_synced: true,
                    synced_lrc: None,
                });
            }
        }

        out
    }

    /// Fetches and normalizes lyrics for a user-selected search candidate.
    pub fn fetch_candidate_lyrics(
        &self,
        candidate: &LyricCandidate,
        target_title: &str,
        target_artist: &str,
    ) -> Option<Vec<Line>> {
        let lines = match candidate.provider {
            LyricCandidateSource::LrcLib => {
                let lrc = candidate.synced_lrc.as_deref()?;
                parsing::parse_lrc(lrc)
            }
            LyricCandidateSource::NetEase => {
                let id = candidate.id.parse::<u64>().ok()?;
                let mut failed = false;
                let (words, plain_synced) = self.netease_lyrics(&[id], &mut failed);
                if let Some(w) = words {
                    parsing::add_pauses(w, 4.0)
                } else {
                    plain_synced?
                }
            }
        };
        let cleaned = tidy(lines, target_title, target_artist);
        if cleaned.is_empty() {
            None
        } else {
            Some(cleaned)
        }
    }

    /// Translates lyric lines using Google Translate's `translate_a/single` endpoint.
    /// Returns the detected source language code if translation succeeded.
    pub fn translate_lines(&self, lines: &mut [Line], target: &str) -> Option<String> {
        let mut seen = HashSet::new();
        let mut texts = Vec::new();
        for line in lines.iter() {
            if !line.text.is_empty() && seen.insert(line.text.clone()) {
                texts.push(line.text.clone());
            }
        }
        if texts.is_empty() {
            return None;
        }
        let url = format!(
            "{TRANSLATE_API}?client=gtx&sl=auto&tl={}&dt=t",
            urlencoding::encode(target)
        );
        let joined = texts.join("\n");
        let body = format!("q={}", urlencoding::encode(&joined));
        let mut resp = self
            .agent
            .post(&url)
            .header("User-Agent", NETEASE_UA)
            .header(
                "Content-Type",
                "application/x-www-form-urlencoded;charset=utf-8",
            )
            .send(body)
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let data: Value = resp.body_mut().read_json().ok()?;
        let src = data.get(2).and_then(Value::as_str).map(str::to_owned);
        if src.as_deref() == Some(target) {
            return src;
        }
        let full: String = data
            .get(0)
            .and_then(Value::as_array)?
            .iter()
            .filter_map(|seg| seg.get(0).and_then(Value::as_str))
            .collect();
        let parts: Vec<&str> = full.split('\n').collect();
        if parts.len() != texts.len() {
            return None;
        }
        let mapping: HashMap<String, String> = texts
            .into_iter()
            .zip(parts)
            .map(|(k, v)| (k, v.trim().to_owned()))
            .collect();
        for line in lines.iter_mut() {
            if let Some(tr) = mapping.get(&line.text)
                && !tr.is_empty()
                && !tr.eq_ignore_ascii_case(&line.text)
            {
                line.translation = tr.clone();
            } else {
                line.translation.clear();
            }
        }
        src
    }
}

pub fn tidy(lines: Vec<Line>, title: &str, artist: &str) -> Vec<Line> {
    let stripped = parsing::strip_credits(lines, title, artist);
    parsing::split_adlibs(parsing::extract_singers(stripped, artist))
}

pub fn has_word_timings(lines: &[Line]) -> bool {
    lines
        .iter()
        .any(|l| l.chars.as_ref().is_some_and(|c| !c.is_empty()))
}

fn encode_query(params: &[(&str, String)]) -> String {
    params
        .iter()
        .map(|(k, v)| format!("{}={}", urlencoding::encode(k), urlencoding::encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn same_artist(want: &str, names: &[String]) -> bool {
    let tight = want.replace(' ', "");
    if tight.chars().count() < 2 {
        return false;
    }
    names.iter().any(|name| {
        let other = name.replace(' ', "");
        other.chars().count() >= 2 && (other.contains(&tight) || tight.contains(&other))
    })
}

fn score_netease_hits(
    res: &Value,
    track: &str,
    artist: &str,
    duration_secs: f64,
) -> Vec<(bool, u64)> {
    let Some(songs) = res.pointer("/result/songs").and_then(Value::as_array) else {
        return Vec::new();
    };
    let want_t = parsing::simplify(track);
    let want_a = parsing::simplify(artist);
    let asked_version = VERSION_RE.is_match(track);
    let mut scored = Vec::new();

    for song in songs {
        let name = song.get("name").and_then(Value::as_str).unwrap_or("");
        let got_t = parsing::simplify(&parsing::clean_title(name));
        if got_t.is_empty() || want_t.is_empty() {
            continue;
        }
        let exact = got_t == want_t;
        let min_len = got_t.len().min(want_t.len()) as f64;
        let max_len = got_t.len().max(want_t.len()) as f64;
        let close =
            (want_t.contains(&got_t) || got_t.contains(&want_t)) && (min_len / max_len) > 0.6;
        if !(exact || close) {
            continue;
        }
        let artist_names: Vec<String> = song
            .get("artists")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .map(|a| parsing::simplify(a.get("name").and_then(Value::as_str).unwrap_or("")))
                    .collect()
            })
            .unwrap_or_default();
        let art_ok = same_artist(&want_a, &artist_names);
        let d_secs = song.get("duration").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
        let diff = (duration_secs > 0.0 && d_secs > 0.0).then_some((d_secs - duration_secs).abs());
        if diff.is_some_and(|delta| delta > 6.0) {
            continue;
        }
        let dur_ok = diff.is_some_and(|delta| delta <= 3.0);
        if !(art_ok || (exact && dur_ok)) {
            continue;
        }
        let mut score =
            if exact { 2 } else { 1 } + if art_ok { 3 } else { 0 } + if dur_ok { 2 } else { 0 };
        if VERSION_RE.is_match(name) && !asked_version {
            score -= 4;
        }
        let Some(sid) = song.get("id").and_then(Value::as_u64) else {
            continue;
        };
        scored.push((score, -diff.unwrap_or(6.0), art_ok, sid));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.total_cmp(&a.1)));
    scored
        .into_iter()
        .map(|(_, _, ok, sid)| (ok, sid))
        .collect()
}

fn fold_quotes(s: &str) -> String {
    s.chars()
        .map(|ch| match ch {
            '\u{2018}' | '\u{2019}' | '\u{02bc}' | '`' => '\'',
            '\u{201c}' | '\u{201d}' => '"',
            other => {
                let mut lower = other.to_lowercase();
                match (lower.next(), lower.next()) {
                    (Some(c), None) => c,
                    _ => other,
                }
            }
        })
        .collect()
}

fn ttml_glue(ttml: Option<&str>) -> HashMap<String, Vec<bool>> {
    let mut out = HashMap::new();
    let Some(ttml) = ttml else {
        return out;
    };
    for (n, cap) in TTML_LINE_RE.captures_iter(ttml).enumerate() {
        let attrs = cap.get(1).map_or("", |m| m.as_str());
        let body = cap.get(2).map_or("", |m| m.as_str());
        let key = TTML_KEY_RE
            .captures(attrs)
            .and_then(|c| c.get(1))
            .map_or_else(|| format!("#{n}"), |m| m.as_str().to_owned());
        let mut flags = Vec::new();
        let mut last_end: Option<usize> = None;
        for span in TTML_SPAN_RE.captures_iter(body) {
            let content = span.get(1).map_or("", |m| m.as_str());
            if content.trim().is_empty() {
                continue;
            }
            let full = span.get(0).unwrap();
            flags.push(last_end.is_some_and(|prev| body[prev..full.start()].is_empty()));
            last_end = Some(full.end());
        }
        out.insert(key, flags);
    }
    out
}

fn liriqo_segments(text: &str, words: &[Value], glue: Option<&[bool]>) -> Vec<(f64, f64, String)> {
    let valid: Vec<(&str, f64, f64)> = words
        .iter()
        .filter_map(|w| {
            let txt = w.get("text").and_then(Value::as_str)?.trim();
            if txt.is_empty() {
                return None;
            }
            let start = w.get("start").and_then(Value::as_f64)?;
            let end = w.get("end").and_then(Value::as_f64)?;
            Some((txt, start, end))
        })
        .collect();

    let mut segments: Vec<(f64, f64, String)> = Vec::with_capacity(valid.len());
    if let Some(flags) = glue
        && flags.len() == valid.len()
    {
        for ((txt, start, end), &glued) in valid.iter().zip(flags) {
            let prefix = if glued || segments.is_empty() {
                ""
            } else {
                " "
            };
            segments.push((
                *start / 1000.0,
                ((end - start) / 1000.0).max(0.0),
                format!("{prefix}{txt}"),
            ));
        }
        return segments;
    }

    let folded_chars: Vec<char> = fold_quotes(text).chars().collect();
    let orig_chars: Vec<char> = text.chars().collect();
    let mut pos = 0usize;
    for (txt, start, end) in valid {
        let needle_chars: Vec<char> = fold_quotes(txt).chars().collect();
        let search_end = (pos + LIRIQO_RESYNC + needle_chars.len()).min(folded_chars.len());
        let found = (!needle_chars.is_empty())
            .then(|| {
                (pos..=search_end.saturating_sub(needle_chars.len()))
                    .find(|&idx| folded_chars[idx..idx + needle_chars.len()] == needle_chars[..])
            })
            .flatten();
        let mut piece = txt.to_owned();
        let spaced = if let Some(at) = found {
            let before_space = at > 0 && orig_chars[at - 1].is_whitespace();
            let piece_end = (at + needle_chars.len()).min(orig_chars.len());
            piece = orig_chars[at..piece_end].iter().collect();
            pos = piece_end;
            before_space
        } else {
            true
        };
        let prefix = if spaced && !segments.is_empty() {
            " "
        } else {
            ""
        };
        segments.push((
            start / 1000.0,
            ((end - start) / 1000.0).max(0.0),
            format!("{prefix}{piece}"),
        ));
    }
    segments
}

pub fn parse_liriqo(track: &serde_json::Map<String, Value>) -> Vec<Line> {
    let level = track.get("syncLevel").and_then(Value::as_str).unwrap_or("");
    let word_level = matches!(level, "syllable" | "word" | "character");
    let fallback = track.get("words").and_then(Value::as_array);
    let glue = ttml_glue(track.get("ttml").and_then(Value::as_str));
    let Some(timed) = track.get("timed").and_then(Value::as_array) else {
        return Vec::new();
    };

    let mut lines = Vec::new();
    for (index, raw) in timed.iter().enumerate() {
        let raw_text = raw.get("text").and_then(Value::as_str).unwrap_or("");
        let text = normalize_text(raw_text);
        let Some(start) = raw.get("start").and_then(Value::as_f64) else {
            continue;
        };
        if text.is_empty()
            || raw
                .get("isInstrumental")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        {
            continue;
        }
        let words = raw
            .get("words")
            .and_then(Value::as_array)
            .filter(|w| !w.is_empty())
            .or_else(|| {
                fallback
                    .and_then(|fb| fb.get(index))
                    .and_then(Value::as_array)
            });

        let mut built = None;
        if word_level
            && let Some(w_list) = words
            && !w_list.is_empty()
        {
            let key_opt = raw.get("key").and_then(Value::as_str);
            let flags = key_opt
                .and_then(|k| glue.get(k))
                .or_else(|| glue.get(&format!("#{index}")))
                .map(Vec::as_slice);
            built = build_line(&liriqo_segments(&text, w_list, flags));
        }

        let line = built.unwrap_or_else(|| {
            let mut l = Line::new(start / 1000.0, text);
            l.end_secs = raw.get("end").and_then(Value::as_f64).map(|e| e / 1000.0);
            l
        });
        lines.push(line);
    }
    lines.sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));
    lines
}

fn liriqo_matches(data: &Value, title: &str, duration_secs: f64) -> bool {
    let want = parsing::simplify(&parsing::clean_title(title));
    let got_title = data
        .pointer("/metadata/title")
        .and_then(Value::as_str)
        .unwrap_or("");
    let got = parsing::simplify(&parsing::clean_title(got_title));
    if !want.is_empty() && !got.is_empty() && !(want.contains(&got) || got.contains(&want)) {
        return false;
    }
    let found_dur = data
        .pointer("/metadata/duration")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    !(duration_secs > 0.0 && found_dur > 0.0 && (found_dur - duration_secs).abs() > 6.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scores_netease_hits_and_penalizes_unrequested_live_version() {
        let payload = json!({
            "result": {
                "songs": [
                    { "id": 1, "name": "My Song (Live)", "duration": 200000, "artists": [{"name": "Artist"}] },
                    { "id": 2, "name": "My Song", "duration": 200000, "artists": [{"name": "Artist"}] }
                ]
            }
        });
        let hits = score_netease_hits(&payload, "My Song", "Artist", 200.0);
        assert_eq!(hits, vec![(true, 2), (true, 1)]);
    }

    #[test]
    fn parses_liriqo_with_ttml_glue() {
        let track = json!({
            "syncLevel": "syllable",
            "ttml": r#"<p key="L1"><span begin="0">Hel</span><span begin="1">lo</span> <span begin="2">world</span></p>"#,
            "timed": [{
                "key": "L1",
                "text": "Hello world",
                "start": 1000,
                "end": 3000,
                "words": [
                    { "text": "Hel", "start": 1000, "end": 1500 },
                    { "text": "lo", "start": 1500, "end": 2000 },
                    { "text": "world", "start": 2000, "end": 3000 }
                ]
            }]
        });
        let lines = parse_liriqo(track.as_object().unwrap());
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Hello world");
        assert!(has_word_timings(&lines));
    }
}
