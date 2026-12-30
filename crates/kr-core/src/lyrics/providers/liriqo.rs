use std::collections::HashMap;

use serde_json::Value;

use crate::lyrics::model::{Line, build_line, normalize_text};
use crate::lyrics::parsing;

use super::search::fold_quotes;
use super::{
    FetchOutcome, LIRIQO_API, LIRIQO_RESYNC, LyricsClient, TTML_KEY_RE, TTML_LINE_RE, TTML_SPAN_RE,
    USER_AGENT, encode_query, has_word_timings,
};

impl LyricsClient {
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
                source: None,
                duration_secs: None,
            };
        };
        let Some(track) = data.get("primary").and_then(Value::as_object) else {
            return FetchOutcome {
                lines: None,
                cacheable: true,
                source: None,
                duration_secs: None,
            };
        };
        if !liriqo_matches(&data, title, duration_secs) {
            return FetchOutcome {
                lines: None,
                cacheable: true,
                source: None,
                duration_secs: None,
            };
        }
        let lines = parse_liriqo(track);
        if lines.len() < 3 || (want_words && !has_word_timings(&lines)) {
            return FetchOutcome {
                lines: None,
                cacheable: true,
                source: None,
                duration_secs: None,
            };
        }
        let found_dur = data
            .pointer("/metadata/duration")
            .and_then(Value::as_f64)
            .filter(|d| *d > 0.0);
        let tidied = parsing::add_pauses(super::tidy(lines, title, artist), 4.0);
        FetchOutcome {
            lines: Some(tidied),
            cacheable: true,
            source: Some("LiriQo".to_owned()),
            duration_secs: found_dur,
        }
    }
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
        let found = if !needle_chars.is_empty() && folded_chars.len() >= needle_chars.len() {
            let max_start = search_end.saturating_sub(needle_chars.len());
            (pos <= max_start)
                .then(|| {
                    (pos..=max_start).find(|&idx| {
                        folded_chars[idx..idx + needle_chars.len()] == needle_chars[..]
                    })
                })
                .flatten()
        } else {
            None
        };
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
    if want.is_empty() || got.is_empty() {
        return false;
    }
    let exact = got == want;
    let min_len = got.len().min(want.len()) as f64;
    let max_len = got.len().max(want.len()) as f64;
    let close = (want.contains(&got) || got.contains(&want)) && (min_len / max_len) >= 0.6;
    if !(exact || close) {
        return false;
    }
    let found_dur = data
        .pointer("/metadata/duration")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if duration_secs > 0.0 && found_dur > 0.0 {
        return (found_dur - duration_secs).abs() <= 6.0;
    }
    // Never accept an unverified duration against long videos/streams.
    duration_secs <= 600.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn liriqo_rejects_short_substring_and_long_unverified_duration() {
        let short_hit = json!({
            "metadata": { "title": "Land", "duration": 0 }
        });
        assert!(!liriqo_matches(
            &short_hit,
            "Doug and Chat's mission to land on the moon",
            4242.6
        ));

        let missing_dur = json!({
            "metadata": { "title": "Doug and Chat's mission to land on the moon" }
        });
        assert!(!liriqo_matches(
            &missing_dur,
            "Doug and Chat's mission to land on the moon",
            4242.6
        ));

        let valid = json!({
            "metadata": { "title": "Blue Bird", "duration": 216.0 }
        });
        assert!(liriqo_matches(&valid, "Blue Bird", 215.0));
    }

    #[test]
    fn align_segments_handles_needle_longer_than_line() {
        let words = vec![json!({
            "text": "superlongword",
            "start": 0.0,
            "end": 100.0
        })];
        let segs = liriqo_segments("hi", &words, None);
        assert_eq!(segs.len(), 1);
    }
}
