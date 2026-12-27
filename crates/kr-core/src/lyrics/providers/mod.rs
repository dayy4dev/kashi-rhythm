mod liriqo;
mod search;

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde_json::Value;

use crate::config::LyricSource;
use crate::lyrics::model::Line;
use crate::lyrics::parsing;

pub const LRCLIB_API: &str = "https://lrclib.net/api";
pub const NETEASE_API: &str = "https://music.163.com/api";
pub const LIRIQO_API: &str = "https://api.liriqo-alfarrizi.my.id/v1/lyrics";
pub const TRANSLATE_API: &str = "https://translate.googleapis.com/translate_a/single";

const USER_AGENT: &str = "KashiRhythm/0.6.5 (https://github.com/dayy4dev/kashi-rhythm)";
const NETEASE_UA: &str = "Mozilla/5.0";
const LIRIQO_RESYNC: usize = 12;

type TimedLines = (Vec<Line>, Option<f64>);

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
    pub source: Option<String>,
    pub duration_secs: Option<f64>,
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

    fn best_lrclib(results: Option<&Value>, duration_secs: f64) -> Option<(String, Option<f64>)> {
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
            let best_dur = synced[0]
                .get("duration")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            if best_dur <= 0.0 && duration_secs > 600.0 {
                return None;
            }
            if best_dur > 0.0 && (best_dur - duration_secs).abs() > 15.0 {
                return None;
            }
        }
        let dur = synced[0]
            .get("duration")
            .and_then(Value::as_f64)
            .filter(|d| *d > 0.0);
        synced[0]
            .get("syncedLyrics")
            .and_then(Value::as_str)
            .map(|s| (s.to_owned(), dur))
    }

    fn lrclib_strict(
        &self,
        track: &str,
        artist: &str,
        album: &str,
        duration_secs: f64,
        failed: &mut bool,
    ) -> Option<TimedLines> {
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
            let dur = hit
                .get("duration")
                .and_then(Value::as_f64)
                .filter(|d| *d > 0.0);
            return Some((parsing::parse_lrc(lrc), dur));
        }
        let search_params = vec![
            ("track_name", track.to_owned()),
            ("artist_name", artist.to_owned()),
        ];
        let hit = self.lrclib_get("search", &search_params, failed);
        let (lrc, dur) = Self::best_lrclib(hit.as_ref(), duration_secs)?;
        Some((parsing::parse_lrc(&lrc), dur))
    }

    fn lrclib_loose(
        &self,
        track: &str,
        artist: &str,
        duration_secs: f64,
        failed: &mut bool,
    ) -> Option<TimedLines> {
        let q = format!("{artist} {track}").trim().to_owned();
        let hit = self.lrclib_get("search", &[("q", q)], failed);
        let (lrc, dur) = Self::best_lrclib(hit.as_ref(), duration_secs)?;
        Some((parsing::parse_lrc(&lrc), dur))
    }

    fn netease_search(
        &self,
        track: &str,
        artist: &str,
        duration_secs: f64,
        failed: &mut bool,
    ) -> Vec<(bool, u64, f64)> {
        let q = urlencoding::encode(format!("{track} {artist}").trim()).into_owned();
        let url = format!("{NETEASE_API}/search/get?s={q}&type=1&limit=10");
        let headers = [
            ("User-Agent", NETEASE_UA),
            ("Referer", "https://music.163.com/"),
        ];
        let Some(res) = Self::get_json(&self.agent, &url, &headers, failed) else {
            return Vec::new();
        };
        score_netease_hits_with_dur(&res, track, artist, duration_secs)
    }

    fn netease_lyrics(
        &self,
        ids: &[(u64, f64)],
        failed: &mut bool,
    ) -> (Option<TimedLines>, Option<TimedLines>) {
        let headers = [
            ("User-Agent", NETEASE_UA),
            ("Referer", "https://music.163.com/"),
        ];
        let mut line_level: Option<TimedLines> = None;
        for &(sid, d_secs) in ids {
            let dur = (d_secs > 0.0).then_some(d_secs);
            let url = format!("{NETEASE_API}/song/lyric/v1?id={sid}&lv=1&yv=1&tv=-1");
            let Some(ly) = Self::get_json(&self.agent, &url, &headers, failed) else {
                continue;
            };
            if let Some(yrc) = ly.pointer("/yrc/lyric").and_then(Value::as_str)
                && !yrc.is_empty()
            {
                let words = parsing::parse_yrc(yrc);
                if words.len() >= 3 {
                    return (Some((words, dur)), None);
                }
            }
            if line_level.is_none()
                && let Some(lrc) = ly.pointer("/lrc/lyric").and_then(Value::as_str)
                && !lrc.is_empty()
            {
                let parsed = parsing::parse_lrc(lrc);
                if parsed.len() >= 3 {
                    line_level = Some((parsed, dur));
                }
            }
        }
        (None, line_level)
    }

    fn netease_pass(
        &self,
        found: &[Vec<(bool, u64, f64)>],
        sure: bool,
        limit: usize,
        failed: &mut bool,
    ) -> (Option<TimedLines>, Option<TimedLines>) {
        let mut fallback: Option<TimedLines> = None;
        for hits in found {
            let ids: Vec<(u64, f64)> = hits
                .iter()
                .filter(|(ok, _, _)| *ok == sure)
                .map(|(_, sid, d)| (*sid, *d))
                .take(limit)
                .collect();
            let (words, ne_lines) = self.netease_lyrics(&ids, failed);
            if let Some((w, dur)) = words {
                return (Some((parsing::add_pauses(w, 4.0), dur)), None);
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
        let found: Vec<Vec<(bool, u64, f64)>> = if source == LyricSource::LrcLib {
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

        let mut picked_source: Option<&str> = None;
        let (mut picked, fallback) = self.netease_pass(&found, true, 3, &mut failed);
        if picked.is_some() {
            picked_source = Some("NetEase");
        }
        for (t, a) in lrclib_candidates {
            if picked.is_some() {
                break;
            }
            if let Some(hit) = self.lrclib_strict(t, a, album, duration_secs, &mut failed) {
                picked = Some(hit);
                picked_source = Some("LRCLIB");
            }
        }
        if picked.is_none()
            && let Some(fb) = fallback
        {
            picked = Some(fb);
            picked_source = Some("NetEase");
        }
        if picked.is_none() {
            let (ne_loose, ne_fb) = self.netease_pass(&found, false, 2, &mut failed);
            if let Some(hit) = ne_loose.or(ne_fb) {
                picked = Some(hit);
                picked_source = Some("NetEase");
            }
        }
        for (t, a) in lrclib_candidates {
            if picked.is_some() {
                break;
            }
            if let Some(hit) = self.lrclib_loose(t, a, duration_secs, &mut failed) {
                picked = Some(hit);
                picked_source = Some("LRCLIB");
            }
        }
        let (mut lines, picked_dur) = match picked {
            Some((l, d)) => (Some(l), d),
            None => (None, None),
        };
        if let Some(ref mut found_lines) = lines
            && parsing::has_masked(found_lines)
        {
            for (t, a) in lrclib_candidates {
                if let Some((reference, _)) =
                    self.lrclib_strict(t, a, album, duration_secs, &mut failed)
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
            source: picked_source.map(str::to_owned),
            duration_secs: picked_dur,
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
    let cleaned = parsing::strip_inline_cjk_translations(stripped);
    parsing::split_adlibs(parsing::extract_singers(cleaned, artist))
}

pub fn has_word_timings(lines: &[Line]) -> bool {
    lines
        .iter()
        .any(|l| l.chars.as_ref().is_some_and(|c| !c.is_empty()))
}

pub use self::liriqo::parse_liriqo;
#[cfg(test)]
use self::search::score_netease_hits;
use self::search::{encode_query, score_netease_hits_with_dur};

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
