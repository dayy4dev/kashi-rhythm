//! LRC, YRC, credit stripping, singer tagging, ad-lib splitting, and unmasking.
//!
//! LRC, YRC, and TTML lyric parsing utilities.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::lyrics::model::{CharTiming, Line, build_line, normalize_text};

const MASK: char = '*';
const MASK_WINDOW_SECS: f64 = 6.0;
const EDGE_LINES: usize = 6;

static TS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(\d+):(\d+(?:\.\d+)?)\]").unwrap());
static WORD_TS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<\d+:\d+(?:\.\d+)?>").unwrap());
static JUNK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\s*[\(\[][^\)\]]*(official|video|audio|lyric|clip|visuali[sz]er|remaster|live|hd|hq|4k|explicit|music)[^\)\]]*[\)\]]",
    )
    .unwrap()
});
static FEAT_PAREN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s*[\(\[]\s*(feat|ft)\.?[^\)\]]*[\)\]]").unwrap());
static FEAT_TAIL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s+(feat|ft)\.?\s.*$").unwrap());
static YRC_LINE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[(\d+),(\d+)\](.*)$").unwrap());
static YRC_WORD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((\d+),(\d+),-?\d+\)").unwrap());
static CREDIT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^\s*[\u{4e00}-\u{9fff} ]{1,8}\s*[:：]|纯音乐|作词|作曲|编曲|制作人|混音|母带|监制|出品|^\s*(artist|song|album|title|lyrics|lyricist|composer|producer|written by|lyrics by|composed by|produced by)\s*[:：]",
    )
    .unwrap()
});
static EDGE_CREDIT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(lyrics?|subtitles?|captions?|synced|sync|synchroni[sz]ed|timed|transcribed|translated|translation|provided|written|composed|produced|arranged|mixed|mastered|uploaded|submitted|corrected)\s+by\b|\blyrics?\s+(provided|synced|from|source|powered|courtesy)\b|\b(www\.|https?://)|\b[\w-]+\.(com|net|org|cn|io|me)\b|©|\bcopyright\b|\ball rights reserved\b|著作权|版权|歌词|翻译|字幕|制作",
    )
    .unwrap()
});
static SECTION_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(all|both|tous|toutes|ensemble|together|everyone|group|chorus|pre-?chorus|refrain|pr[eé]-?refrain|verse|couplet|bridge|pont|intro|outro|hook|interlude|instrumental)\b",
    )
    .unwrap()
});
static LEAD_TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*[\(\[]\s*([^\)\]]{1,40}?)\s*:?\s*[\)\]]\s*:?\s*(.*)$").unwrap()
});
static LEAD_COLON_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*([^\s:()\[\]][^:()\[\]]{0,24}?)\s*:\s+(.+)$").unwrap());
static CONNECTOR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s*(?:&|,|\+|/|\band\b|\bet\b|\bx\b|\bwith\b)\s*").unwrap());
static NON_WORD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}_]+").unwrap());

static INTERJECTIONS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    [
        "oh", "ooh", "oooh", "ohh", "o", "ah", "ahh", "aah", "uh", "uhh", "huh", "yeah", "yeh",
        "ya", "yah", "yea", "hey", "ho", "hoo", "woo", "wooh", "whoa", "woah", "wow", "na", "nah",
        "la", "da", "di", "do", "yo", "eh", "ey", "ay", "ayy", "mm", "mmm", "hmm", "baby", "okay",
        "ok", "oui", "non", "ouais", "wee", "skrrt", "brr", "go", "come", "on", "yes", "no",
        "uh-huh", "ha", "haha", "shh", "hello", "bye", "boom", "bang", "pow", "sha", "doo", "dum",
        "ba", "bam",
    ]
    .into_iter()
    .collect()
});

fn is_punct(ch: char) -> bool {
    matches!(ch, ',' | '.' | '!' | '?' | ';' | ':' | '…')
}

pub fn parse_lrc(lrc: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for raw in lrc.lines() {
        let stamps: Vec<(f64, f64)> = TS_RE
            .captures_iter(raw)
            .filter_map(|cap| {
                let mins: f64 = cap.get(1)?.as_str().parse().ok()?;
                let secs: f64 = cap.get(2)?.as_str().parse().ok()?;
                Some((mins, secs))
            })
            .collect();
        if stamps.is_empty() {
            continue;
        }
        let no_ts = TS_RE.replace_all(raw, "");
        let no_word_ts = WORD_TS_RE.replace_all(&no_ts, "");
        let text = normalize_text(&no_word_ts);
        if CREDIT_RE.is_match(&text) {
            continue;
        }
        for (mins, secs) in stamps {
            lines.push(Line::new(mins * 60.0 + secs, text.clone()));
        }
    }
    lines.sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));
    lines
}

pub fn parse_yrc(yrc: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for raw in yrc.lines() {
        let trimmed = raw.trim();
        let Some(cap) = YRC_LINE_RE.captures(trimmed) else {
            continue;
        };
        let body = cap.get(3).map_or("", |m| m.as_str());
        let marks: Vec<_> = YRC_WORD_RE.captures_iter(body).collect();
        if marks.is_empty() {
            continue;
        }
        let mut segments = Vec::with_capacity(marks.len());
        for (i, mark) in marks.iter().enumerate() {
            let full = mark.get(0).unwrap();
            let start_ms: f64 = mark.get(1).unwrap().as_str().parse().unwrap_or(0.0);
            let dur_ms: f64 = mark.get(2).unwrap().as_str().parse().unwrap_or(0.0);
            let next_start = marks
                .get(i + 1)
                .map_or(body.len(), |n| n.get(0).unwrap().start());
            let txt = body[full.end()..next_start].to_owned();
            segments.push((start_ms / 1000.0, dur_ms / 1000.0, txt));
        }
        if let Some(line) = build_line(&segments)
            && !CREDIT_RE.is_match(&line.text)
        {
            lines.push(line);
        }
    }
    lines.sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));
    lines
}

pub fn add_pauses(lines: Vec<Line>, min_gap_secs: f64) -> Vec<Line> {
    let mut out = Vec::with_capacity(lines.len());
    for i in 0..lines.len() {
        let mut cur = lines[i].clone();
        cur.sanitize_tail();
        let next = lines.get(i + 1);
        let pause_at = match (cur.end_secs, next) {
            (Some(end), Some(b))
                if end > 0.0
                    && !cur.text.is_empty()
                    && !b.text.is_empty()
                    && b.time_secs - end > min_gap_secs =>
            {
                Some(end + 0.4)
            }
            (None, Some(b))
                if !cur.text.is_empty()
                    && !b.text.is_empty()
                    && b.time_secs - cur.time_secs > 12.0 =>
            {
                let est = (cur.text.chars().count() as f64 * 0.08).clamp(3.5, 6.0);
                let end = cur.time_secs + est;
                if b.time_secs - end > min_gap_secs {
                    Some(end + 0.4)
                } else {
                    None
                }
            }
            _ => None,
        };
        out.push(cur);
        if let Some(t) = pause_at {
            out.push(Line::new(t, ""));
        }
    }
    out
}

fn squash(line: &Line, idxs: &[usize]) -> (String, Option<Vec<CharTiming>>) {
    let chars_vec: Vec<char> = line.text.chars().collect();
    let mut out_chars = Vec::new();
    let mut out_times: Vec<CharTiming> = Vec::new();
    let has_times = line.chars.is_some();

    for &i in idxs {
        let Some(&ch) = chars_vec.get(i) else {
            continue;
        };
        let timing = line.chars.as_ref().and_then(|c| c.get(i).copied());
        if ch.is_whitespace() {
            if !out_chars.is_empty() && *out_chars.last().unwrap() != ' ' {
                out_chars.push(' ');
                if let Some(t) = timing {
                    out_times.push(t);
                }
            }
            continue;
        }
        if is_punct(ch) && out_chars.last().copied() == Some(' ') {
            out_chars.pop();
            if has_times {
                out_times.pop();
            }
        }
        out_chars.push(ch);
        if let Some(t) = timing {
            out_times.push(t);
        }
    }

    while out_chars.last().copied() == Some(' ') {
        out_chars.pop();
        if has_times {
            out_times.pop();
        }
    }
    (
        out_chars.into_iter().collect(),
        if has_times { Some(out_times) } else { None },
    )
}

pub fn split_adlibs(lines: Vec<Line>) -> Vec<Line> {
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        if !line.text.contains('(') {
            out.push(line);
            continue;
        }
        let mut main_idx = Vec::new();
        let mut ad_idx = Vec::new();
        let mut depth = 0usize;
        for (i, ch) in line.text.chars().enumerate() {
            match ch {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ if depth > 0 => ad_idx.push(i),
                _ => main_idx.push(i),
            }
        }
        let (mt, mc) = squash(&line, &main_idx);
        let (at, ac) = squash(&line, &ad_idx);
        if mt.is_empty() || at.is_empty() {
            let mut merged = main_idx;
            merged.extend(ad_idx);
            merged.sort_unstable();
            let (txt, chars) = squash(&line, &merged);
            let mut next = Line::new(line.time_secs, txt);
            next.singer = line.singer;
            next.chars = chars;
            next.end_secs = line.end_secs;
            next.translation = line.translation;
            out.push(next);
            continue;
        }
        let mut next = Line::new(line.time_secs, mt);
        next.singer = line.singer;
        next.chars = mc;
        next.end_secs = line.end_secs;
        next.adlib = at;
        next.adlib_time_secs = ac.and_then(|v| v.first().map(|c| c.start));
        next.translation = line.translation;
        out.push(next);
    }
    out
}

fn name_words(text: &str) -> Vec<&str> {
    CONNECTOR_RE
        .split(text.trim())
        .flat_map(|part| part.split_whitespace())
        .filter(|w| !w.is_empty())
        .collect()
}

fn plausible_name(text: &str) -> bool {
    let words = name_words(text);
    if words.is_empty() || words.len() > 4 || text.chars().count() > 30 {
        return false;
    }
    if !words.iter().all(|w| {
        w.chars()
            .next()
            .is_some_and(|c| !c.is_alphabetic() || c.is_uppercase())
    }) {
        return false;
    }
    let lowered = text.to_lowercase();
    let parts: Vec<&str> = lowered
        .split(|c: char| c.is_whitespace() || matches!(c, '-' | ',' | '!' | '.' | '?' | '\'' | '~'))
        .filter(|p| !p.is_empty())
        .collect();
    !parts.iter().all(|p| INTERJECTIONS.contains(p))
}

fn sub_line(line: &Line, rest: &str, singer: String) -> Line {
    let rest_norm = normalize_text(rest);
    let chars = line.chars.as_ref().and_then(|c| {
        let byte_off = line.text.rfind(&rest_norm)?;
        let char_off = line.text[..byte_off].chars().count();
        let char_len = rest_norm.chars().count();
        c.get(char_off..char_off + char_len).map(|s| s.to_vec())
    });
    let t = chars
        .as_ref()
        .and_then(|c| c.first().map(|x| x.start))
        .unwrap_or(line.time_secs);
    let mut out = Line::new(t, rest_norm);
    out.singer = singer;
    out.chars = chars;
    out.end_secs = line.end_secs;
    out
}

fn lead_candidate(text: &str) -> Option<(String, String, char)> {
    if let Some(cap) = LEAD_TAG_RE.captures(text) {
        let form = text.trim_start().chars().next().unwrap_or('(');
        return Some((
            cap.get(1)?.as_str().to_owned(),
            cap.get(2)?.as_str().trim().to_owned(),
            form,
        ));
    }
    if let Some(cap) = LEAD_COLON_RE.captures(text) {
        return Some((
            cap.get(1)?.as_str().to_owned(),
            cap.get(2)?.as_str().trim().to_owned(),
            ':',
        ));
    }
    None
}

pub fn extract_singers(lines: Vec<Line>, artist: &str) -> Vec<Line> {
    let artist_l = artist.to_lowercase();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in &lines {
        if let Some((tag, _, _)) = lead_candidate(&line.text)
            && plausible_name(&tag)
        {
            *counts.entry(tag.to_lowercase()).or_insert(0) += 1;
        }
    }
    let several = counts.len() >= 2;

    let in_artist = |tag: &str| {
        if artist_l.is_empty() {
            return false;
        }
        tag.to_lowercase().contains(&artist_l)
            || artist_l.contains(&tag.to_lowercase())
            || name_words(tag)
                .iter()
                .any(|w| w.len() > 2 && artist_l.contains(&w.to_lowercase()))
    };

    let is_tag = |tag: &str, form: char| {
        if SECTION_RE.is_match(tag) || form == '[' {
            return true;
        }
        if !plausible_name(tag) {
            return false;
        }
        let strong = in_artist(tag)
            || counts.get(&tag.to_lowercase()).copied().unwrap_or(0) >= 2
            || CONNECTOR_RE.is_match(tag);
        if form == ':' {
            strong
        } else {
            strong || several
        }
    };

    let mut out = Vec::with_capacity(lines.len());
    let mut pending = String::new();
    for line in lines {
        let Some((raw_singer, rest, form)) = lead_candidate(&line.text) else {
            if line.text.is_empty() {
                out.push(Line::new(line.time_secs, ""));
            } else {
                let mut kept = line;
                kept.singer = std::mem::take(&mut pending);
                out.push(kept);
            }
            continue;
        };
        if !is_tag(&raw_singer, form) {
            let mut kept = line;
            kept.singer = std::mem::take(&mut pending);
            out.push(kept);
            continue;
        }
        let mut singer = match raw_singer.split_once(':') {
            Some((_, after)) => after.trim().to_owned(),
            None => raw_singer,
        };
        if SECTION_RE.is_match(&singer) {
            singer.clear();
        }
        if rest.is_empty() {
            if !singer.is_empty() {
                pending = singer;
            }
            continue;
        }
        let chosen = if !singer.is_empty() {
            singer
        } else {
            pending.clone()
        };
        out.push(sub_line(&line, &rest, chosen));
        pending.clear();
    }
    out
}

pub fn has_masked(lines: &[Line]) -> bool {
    lines.iter().any(|l| l.text.contains(MASK))
}

fn core_word(word: &str) -> &str {
    let start = word
        .char_indices()
        .find(|(_, c)| c.is_alphanumeric() || *c == '_' || *c == MASK)
        .map_or(word.len(), |(i, _)| i);
    let end = word
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_alphanumeric() || *c == '_' || *c == MASK)
        .map_or(start, |(i, c)| i + c.len_utf8());
    &word[start..end]
}

fn unmask_word(masked: &str, reference: &str, shout: bool) -> Option<String> {
    let start = masked
        .char_indices()
        .find(|(_, c)| c.is_alphanumeric() || *c == '_' || *c == MASK)
        .map_or(masked.len(), |(i, _)| i);
    let end = masked
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_alphanumeric() || *c == '_' || *c == MASK)
        .map_or(start, |(i, c)| i + c.len_utf8());
    let (lead, core, trail) = (&masked[..start], &masked[start..end], &masked[end..]);
    let found = core_word(reference);
    if found.is_empty() || found.contains(MASK) {
        return None;
    }

    let mut pattern = String::from("(?i)^");
    let mut in_mask = false;
    let mut literal = String::new();
    for ch in core.chars() {
        if ch == MASK {
            if !literal.is_empty() {
                pattern.push_str(&regex::escape(&literal));
                literal.clear();
            }
            if !in_mask {
                pattern.push_str(r"[^\s*]+");
                in_mask = true;
            }
        } else {
            in_mask = false;
            literal.push(ch);
        }
    }
    if !literal.is_empty() {
        pattern.push_str(&regex::escape(&literal));
    }
    pattern.push('$');

    let re = Regex::new(&pattern).ok()?;
    if !re.is_match(found) {
        return None;
    }
    let letters: Vec<char> = core.chars().filter(|c| c.is_alphabetic()).collect();
    let all_upper = if letters.is_empty() {
        shout
    } else {
        letters.iter().all(|c| c.is_uppercase())
    };
    let replacement = if all_upper {
        found.to_uppercase()
    } else {
        found.to_owned()
    };
    Some(format!("{lead}{replacement}{trail}"))
}

fn retime_line(line: &mut Line, words: &[String]) {
    let old_words: Vec<&str> = line.text.split(' ').collect();
    let Some(old_chars) = line.chars.take() else {
        line.text = words.join(" ");
        return;
    };
    if old_chars.len() != line.text.chars().count() || old_words.len() != words.len() {
        line.text = words.join(" ");
        line.chars = Some(old_chars);
        return;
    }
    let mut next_chars = Vec::new();
    let mut at = 0usize;
    for (k, (before, after)) in old_words.iter().zip(words.iter()).enumerate() {
        if k > 0 {
            next_chars.push(old_chars[at]);
            at += 1;
        }
        let b_len = before.chars().count();
        let span = &old_chars[at..at + b_len];
        at += b_len;
        if before == after || span.is_empty() {
            next_chars.extend_from_slice(span);
            continue;
        }
        let start = span[0].start;
        let end = span.last().unwrap().end;
        let n = after.chars().count().max(1);
        for i in 0..n {
            next_chars.push(CharTiming {
                start: start + (end - start) * (i as f64) / (n as f64),
                end: start + (end - start) * ((i + 1) as f64) / (n as f64),
            });
        }
    }
    line.text = words.join(" ");
    line.chars = Some(next_chars);
}

pub fn restore_masked(lines: &mut [Line], reference: &[Line]) {
    for line in lines.iter_mut() {
        if !line.text.contains(MASK) {
            continue;
        }
        let words: Vec<&str> = line.text.split(' ').collect();
        let plain: Vec<char> = words
            .iter()
            .filter(|w| !w.contains(MASK))
            .flat_map(|w| w.chars())
            .filter(|c| c.is_alphabetic())
            .collect();
        let shout = !plain.is_empty() && plain.iter().all(|c| c.is_uppercase());

        let mut near: Vec<&Line> = reference
            .iter()
            .filter(|r| {
                !r.text.is_empty() && (r.time_secs - line.time_secs).abs() <= MASK_WINDOW_SECS
            })
            .collect();
        near.sort_by(|a, b| {
            (a.time_secs - line.time_secs)
                .abs()
                .total_cmp(&(b.time_secs - line.time_secs).abs())
        });

        let mut best: Option<(usize, Vec<String>)> = None;
        for ref_line in near {
            let ref_words: Vec<&str> = ref_line.text.split(' ').collect();
            if ref_words.len() != words.len() {
                continue;
            }
            let mut candidate: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
            let mut done = false;
            for (i, (&w, &rw)) in words.iter().zip(ref_words.iter()).enumerate() {
                if !w.contains(MASK) {
                    continue;
                }
                if let Some(fixed) = unmask_word(w, rw, shout) {
                    candidate[i] = fixed;
                    done = true;
                }
            }
            if !done {
                continue;
            }
            let remaining = candidate.iter().filter(|w| w.contains(MASK)).count();
            if best.as_ref().is_none_or(|(b_left, _)| remaining < *b_left) {
                best = Some((remaining, candidate));
            }
            if remaining == 0 {
                break;
            }
        }

        if let Some((_, fixed)) = best {
            retime_line(line, &fixed);
        }
    }
}

fn is_header(text: &str, title: &str, artist: &str) -> bool {
    let got = simplify(text);
    let want_t = simplify(&clean_title(title));
    let want_a = simplify(artist);
    if got.is_empty() || want_t.is_empty() || want_a.is_empty() {
        return false;
    }
    got == format!("{want_t} {want_a}") || got == format!("{want_a} {want_t}")
}

pub fn strip_credits(mut lines: Vec<Line>, title: &str, artist: &str) -> Vec<Line> {
    let is_credit = |line: &Line, head: bool| {
        CREDIT_RE.is_match(&line.text)
            || EDGE_CREDIT_RE.is_match(&line.text)
            || (head && is_header(&line.text, title, artist))
    };

    for head in [true, false] {
        let mut drop_idx = HashSet::new();
        let mut seen = 0usize;
        let indices: Vec<usize> = if head {
            (0..lines.len()).collect()
        } else {
            (0..lines.len()).rev().collect()
        };
        for i in indices {
            if lines[i].text.is_empty() {
                continue;
            }
            if seen >= EDGE_LINES || !is_credit(&lines[i], head) {
                break;
            }
            drop_idx.insert(i);
            seen += 1;
        }
        let non_empty = lines.iter().filter(|l| !l.text.is_empty()).count();
        if drop_idx.len() < non_empty {
            lines = lines
                .into_iter()
                .enumerate()
                .filter_map(|(i, l)| (!drop_idx.contains(&i)).then_some(l))
                .collect();
        }
    }
    lines
}

pub fn clean_title(title: &str) -> String {
    let no_junk = JUNK_RE.replace_all(title, "");
    let no_feat_paren = FEAT_PAREN_RE.replace_all(&no_junk, "");
    let no_feat_tail = FEAT_TAIL_RE.replace_all(&no_feat_paren, "");
    no_feat_tail.trim().to_owned()
}

pub fn simplify(input: &str) -> String {
    let decomposed: String = input
        .to_lowercase()
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .collect();
    NON_WORD_RE
        .replace_all(&decomposed, " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn candidates(title: &str, artist: &str) -> Vec<(String, String)> {
    let cleaned = clean_title(title);
    let mut out = vec![(cleaned.clone(), artist.to_owned())];
    if let Some((a, b)) = cleaned.split_once(" - ") {
        out.push((clean_title(b), a.trim().to_owned()));
    }
    out
}

pub fn mark_title_lines(lines: &mut [Line], title: &str, artist: &str, cooldown_secs: f64) {
    let mut wanted: Vec<Vec<String>> = Vec::new();
    for (t, _) in candidates(title, artist) {
        let words: Vec<String> = simplify(&t).split_whitespace().map(str::to_owned).collect();
        if !words.is_empty() && !wanted.contains(&words) {
            wanted.push(words);
        }
    }

    let mut last = -1e9_f64;
    for line in lines.iter_mut() {
        line.title_span = None;
        line.title_drop = false;
        if line.text.is_empty() {
            continue;
        }
        let words: Vec<String> = line.text.split_whitespace().map(simplify).collect();
        for tw in &wanted {
            let n = tw.len();
            if n > 7 || (n == 1 && tw[0].chars().count() < 4) || words.len() < n {
                continue;
            }
            if let Some(pos) = (0..=words.len() - n).find(|&i| words[i..i + n] == tw[..]) {
                line.title_span = Some((pos, n));
                break;
            }
        }
        if line.title_span.is_some() && line.time_secs - last >= cooldown_secs {
            line.title_drop = true;
            last = line.time_secs;
        }
    }
}

fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}')
}

fn is_kana_or_hangul(c: char) -> bool {
    matches!(
        c,
        '\u{3040}'..='\u{309f}'
            | '\u{30a0}'..='\u{30ff}'
            | '\u{1100}'..='\u{11ff}'
            | '\u{3130}'..='\u{318f}'
            | '\u{ac00}'..='\u{d7af}'
    )
}

/// Removes Chinese translations glued onto English lyric lines by upstream
/// aggregators (e.g. LiriQo/QQ/NetEase) without touching real CJK or mixed
/// J-pop/K-pop songs.
pub fn strip_inline_cjk_translations(lines: Vec<Line>) -> Vec<Line> {
    let mut total = 0usize;
    let mut latin_lines = 0usize;
    let mut han_lines = 0usize;
    for line in &lines {
        if line.text.trim().is_empty() {
            continue;
        }
        if line.text.chars().any(is_kana_or_hangul) {
            return lines;
        }
        total += 1;
        if line.text.chars().any(|c| c.is_ascii_alphabetic()) {
            latin_lines += 1;
        }
        if line.text.chars().any(is_han) {
            han_lines += 1;
        }
    }
    if total == 0 || han_lines == 0 || latin_lines * 10 < total * 6 {
        return lines;
    }

    let mut out = Vec::with_capacity(lines.len());
    for mut line in lines {
        if line.text.trim().is_empty() {
            out.push(line);
            continue;
        }
        let has_latin = line.text.chars().any(|c| c.is_ascii_alphabetic());
        let has_han = line.text.chars().any(is_han);
        if has_han && !has_latin {
            continue;
        }
        if has_han
            && let Some(first_han_idx) = line
                .text
                .char_indices()
                .find(|&(_, c)| is_han(c))
                .map(|(i, _)| i)
        {
            let trimmed = line.text[..first_han_idx].trim_end();
            if !trimmed.is_empty() {
                let keep_chars = trimmed.chars().count();
                if let Some(ref mut ct) = line.chars {
                    if ct.len() > keep_chars {
                        ct.truncate(keep_chars);
                    }
                    if ct.is_empty() {
                        line.chars = None;
                    }
                }
                line.text = trimmed.to_owned();
            }
        }
        out.push(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_multi_timestamp_and_skips_credits() {
        let lrc = "[00:05.00]Lyrics by: Someone\n[00:10.50][01:02.00]Hello <00:10.80>world\n";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "Hello world");
        assert!((lines[0].time_secs - 10.5).abs() < 0.001);
        assert!((lines[1].time_secs - 62.0).abs() < 0.001);
    }

    #[test]
    fn parses_yrc_word_timings() {
        let yrc = "[1000,2000](1000,500,0)Hel(1500,500,0)lo (2000,1000,0)world\n";
        let lines = parse_yrc(yrc);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Hello world");
        assert_eq!(lines[0].chars.as_ref().unwrap().len(), 11);
    }

    #[test]
    fn cleans_title_and_splits_adlibs() {
        assert_eq!(
            clean_title("Song Name (Official Video) feat. Guest"),
            "Song Name"
        );
        let split = split_adlibs(vec![Line::new(1.0, "I love you (yeah)")]);
        assert_eq!(split[0].text, "I love you");
        assert_eq!(split[0].adlib, "yeah");
    }

    #[test]
    fn restores_masked_words_from_reference() {
        let mut masked = vec![Line::new(10.0, "What the f*** now")];
        let reference = vec![Line::new(10.2, "What the fuck now")];
        restore_masked(&mut masked, &reference);
        assert_eq!(masked[0].text, "What the fuck now");
    }

    #[test]
    fn extracts_singers_and_adds_pauses() {
        let lines = extract_singers(
            vec![
                Line::new(1.0, "[Verse 1]"),
                Line::new(2.0, "Alice: Hello there"),
                Line::new(4.0, "Bob: Hi back"),
                Line::new(6.0, "Alice: Nice"),
            ],
            "Alice",
        );
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].singer, "Alice");
        assert_eq!(lines[0].text, "Hello there");

        let mut a = Line::new(1.0, "Start");
        a.end_secs = Some(2.0);
        let b = Line::new(9.0, "After pause");
        let paused = add_pauses(vec![a, b], 4.0);
        assert_eq!(paused.len(), 3);
        assert!(paused[1].text.is_empty());
    }

    #[test]
    fn strips_inline_han_translations_from_latin_songs_only() {
        let cupid = vec![
            Line::new(1.0, "A hopeless romantic all my life我一生都是浪漫主义者"),
            Line::new(4.0, "Cupid is so dumb丘比特一点也不靠谱"),
            Line::new(4.5, "You'll find lovers like you and me 像我们这样的伴侣"),
            Line::new(5.0, "寂寞"),
            Line::new(6.0, "Oh why, oh why?"),
        ];
        let cleaned = strip_inline_cjk_translations(cupid);
        assert_eq!(cleaned.len(), 4);
        assert_eq!(cleaned[0].text, "A hopeless romantic all my life");
        assert_eq!(cleaned[1].text, "Cupid is so dumb");
        assert_eq!(cleaned[2].text, "You'll find lovers like you and me");
        assert_eq!(cleaned[3].text, "Oh why, oh why?");

        let jpop = vec![
            Line::new(1.0, "Hello world"),
            Line::new(2.0, "Jump higher now"),
            Line::new(3.0, "君の名前だよ"),
        ];
        assert_eq!(strip_inline_cjk_translations(jpop.clone()), jpop);

        let kpop = vec![
            Line::new(1.0, "I love you"),
            Line::new(2.0, "Hold me close"),
            Line::new(3.0, "사랑해"),
        ];
        assert_eq!(strip_inline_cjk_translations(kpop.clone()), kpop);
    }
}
