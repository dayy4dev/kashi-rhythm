use serde_json::Value;

use crate::lyrics::model::Line;
use crate::lyrics::parsing;

use super::{
    LyricCandidate, LyricCandidateSource, LyricsClient, NETEASE_API, NETEASE_UA, VERSION_RE, tidy,
};

impl LyricsClient {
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
                let (words, plain_synced) =
                    self.netease_lyrics(&[(id, candidate.duration_secs)], &mut failed);
                if let Some((w, _)) = words {
                    parsing::add_pauses(w, 4.0)
                } else {
                    plain_synced?.0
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
}

pub(super) fn encode_query(params: &[(&str, String)]) -> String {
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

pub(super) fn score_netease_hits_with_dur(
    res: &Value,
    track: &str,
    artist: &str,
    duration_secs: f64,
) -> Vec<(bool, u64, f64)> {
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
        scored.push((score, -diff.unwrap_or(6.0), art_ok, sid, d_secs));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.total_cmp(&a.1)));
    scored
        .into_iter()
        .map(|(_, _, ok, sid, d_secs)| (ok, sid, d_secs))
        .collect()
}

#[cfg(test)]
pub(super) fn score_netease_hits(
    res: &Value,
    track: &str,
    artist: &str,
    duration_secs: f64,
) -> Vec<(bool, u64)> {
    score_netease_hits_with_dur(res, track, artist, duration_secs)
        .into_iter()
        .map(|(ok, sid, _)| (ok, sid))
        .collect()
}

pub(super) fn fold_quotes(s: &str) -> String {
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
