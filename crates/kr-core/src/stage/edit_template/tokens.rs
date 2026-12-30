use crate::lyrics::model::RomajiSpan;

const CJK_CHUNK: usize = 4;
const MAX_GROUP_CHARS: usize = 5;

pub fn is_cjk(ch: char) -> bool {
    matches!(
        ch,
        '\u{3040}'..='\u{30FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{AC00}'..='\u{D7AF}'
    )
}

fn is_kana(ch: char) -> bool {
    matches!(ch, '\u{3040}'..='\u{30FF}')
}

fn is_edge_punct(ch: char) -> bool {
    !ch.is_alphanumeric() && !is_cjk(ch)
}

fn is_ascii_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '\''
}

fn byte_to_char_idx(text: &str, byte_idx: usize) -> Option<usize> {
    if byte_idx == text.len() {
        return Some(text.chars().count());
    }
    if !text.is_char_boundary(byte_idx) {
        return None;
    }
    Some(text[..byte_idx].chars().count())
}

fn normalize_spans(text: &str, spans: &[RomajiSpan]) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    for sp in spans {
        let reading = sp.reading.trim();
        if reading.is_empty() || sp.byte_start >= sp.byte_end || sp.byte_end > text.len() {
            continue;
        }
        let (Some(s), Some(e)) = (
            byte_to_char_idx(text, sp.byte_start),
            byte_to_char_idx(text, sp.byte_end),
        ) else {
            continue;
        };
        if s < e {
            out.push((s, e, reading.to_owned()));
        }
    }
    out.sort_by_key(|(s, e, _)| (*s, *e));
    out
}

pub fn tokenize_cjk(text: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut run = String::new();
    let mut run_start = 0usize;
    let mut char_idx = 0usize;

    let flush = |run: &mut String, start: usize, out: &mut Vec<(String, usize)>| {
        if run.is_empty() {
            return;
        }
        let chars: Vec<char> = run.chars().collect();
        if chars.len() > CJK_CHUNK + 1 && chars.iter().copied().any(is_cjk) {
            let mut i = 0usize;
            while i < chars.len() {
                let end = (i + CJK_CHUNK).min(chars.len());
                let chunk: String = chars[i..end].iter().collect();
                out.push((chunk, start + i));
                i = end;
            }
        } else {
            out.push((std::mem::take(run), start));
        }
        run.clear();
    };

    for ch in text.chars() {
        if ch.is_whitespace() {
            flush(&mut run, run_start, &mut out);
        } else {
            if run.is_empty() {
                run_start = char_idx;
            }
            run.push(ch);
        }
        char_idx += 1;
    }
    flush(&mut run, run_start, &mut out);
    out
}

#[derive(Clone)]
struct SpanSeg {
    start: usize,
    end: usize,
    reading: String,
}

fn push_reading(dst: &mut String, part: &str) {
    let trimmed = part.trim();
    if trimmed.is_empty() {
        return;
    }
    if !dst.is_empty() {
        dst.push(' ');
    }
    dst.push_str(trimmed);
}

fn push_chunked_gap(
    chars: &[char],
    run_start: usize,
    local_s: usize,
    local_e: usize,
    out: &mut Vec<SpanSeg>,
) {
    let mut i = local_s;
    while i < local_e {
        if is_ascii_word_char(chars[i]) {
            let ws = i;
            while i < local_e && is_ascii_word_char(chars[i]) {
                i += 1;
            }
            out.push(SpanSeg {
                start: run_start + ws,
                end: run_start + i,
                reading: String::new(),
            });
        } else {
            let gs = i;
            while i < local_e && !is_ascii_word_char(chars[i]) && is_edge_punct(chars[i]) {
                i += 1;
            }
            if i == gs {
                while i < local_e && !is_ascii_word_char(chars[i]) && !is_edge_punct(chars[i]) {
                    i += 1;
                }
            }
            out.push(SpanSeg {
                start: run_start + gs,
                end: run_start + i,
                reading: String::new(),
            });
        }
    }
}

fn seg_is_punct(chars: &[char], run_start: usize, seg: &SpanSeg) -> bool {
    let ls = seg.start - run_start;
    let le = seg.end - run_start;
    ls < le && chars[ls..le].iter().all(|&c| is_edge_punct(c))
}

fn seg_is_tiny_kana_particle(chars: &[char], run_start: usize, seg: &SpanSeg) -> bool {
    let len = seg.end.saturating_sub(seg.start);
    if len != 1 || seg.reading.is_empty() || seg.reading.len() > 2 {
        return false;
    }
    is_kana(chars[seg.start - run_start])
}

/// Splits text into tokens while keeping every `RomajiSpan` unbroken and attached to one token.
pub fn tokenize_with_spans(text: &str, spans: &[RomajiSpan]) -> Vec<(String, usize, String)> {
    let norm = normalize_spans(text, spans);
    if norm.is_empty() {
        return tokenize_cjk(text)
            .into_iter()
            .map(|(t, c)| (t, c, String::new()))
            .collect();
    }

    let chars: Vec<char> = text.chars().collect();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut run_start: Option<usize> = None;
    for (ci, &ch) in chars.iter().enumerate() {
        if ch.is_whitespace() {
            if let Some(rs) = run_start.take() {
                runs.push((rs, ci));
            }
        } else if run_start.is_none() {
            run_start = Some(ci);
        }
    }
    if let Some(rs) = run_start {
        runs.push((rs, chars.len()));
    }
    if runs.is_empty() {
        return Vec::new();
    }

    let mut run_readings: Vec<Vec<(usize, usize, String)>> = vec![Vec::new(); runs.len()];
    for (s, e, reading) in norm {
        let mid = s + (e - s) / 2;
        if let Some(idx) = runs
            .iter()
            .position(|&(rs, re)| mid >= rs && mid < re)
            .or_else(|| runs.iter().position(|&(rs, re)| s < re && e > rs))
        {
            run_readings[idx].push((s, e, reading));
        }
    }

    let mut out = Vec::new();
    for ((rs, re), r_spans) in runs.into_iter().zip(run_readings) {
        let rlen = re - rs;
        let run_slice = &chars[rs..re];
        let has_cjk_char = run_slice.iter().copied().any(is_cjk);
        if rlen <= CJK_CHUNK + 1 || !has_cjk_char {
            let mut joined = String::new();
            for (_, _, reading) in &r_spans {
                push_reading(&mut joined, reading);
            }
            let tok: String = run_slice.iter().collect();
            out.push((tok, rs, joined));
            continue;
        }
        if r_spans.is_empty() {
            let mut i = 0usize;
            while i < rlen {
                let end = (i + CJK_CHUNK).min(rlen);
                let chunk: String = run_slice[i..end].iter().collect();
                out.push((chunk, rs + i, String::new()));
                i = end;
            }
            continue;
        }

        // Merge overlapping spans so no character is duplicated across scraps.
        let mut merged_spans: Vec<SpanSeg> = Vec::new();
        for (s, e, reading) in r_spans {
            let cs = s.max(rs);
            let ce = e.min(re);
            if cs >= ce {
                continue;
            }
            if let Some(prev) = merged_spans.last_mut()
                && cs < prev.end
            {
                prev.end = prev.end.max(ce);
                push_reading(&mut prev.reading, &reading);
            } else {
                merged_spans.push(SpanSeg {
                    start: cs,
                    end: ce,
                    reading,
                });
            }
        }

        let mut segs: Vec<SpanSeg> = Vec::new();
        let mut cursor = rs;
        for sp in merged_spans {
            if cursor < sp.start {
                push_chunked_gap(run_slice, rs, cursor - rs, sp.start - rs, &mut segs);
            }
            cursor = sp.end;
            segs.push(sp);
        }
        if cursor < re {
            push_chunked_gap(run_slice, rs, cursor - rs, re - rs, &mut segs);
        }

        // Attach standalone punctuation to adjacent non-empty scraps.
        let mut compact: Vec<SpanSeg> = Vec::with_capacity(segs.len());
        let mut pending_lead: Option<SpanSeg> = None;
        for seg in segs {
            if seg_is_punct(run_slice, rs, &seg) {
                if let Some(prev) = compact.last_mut()
                    && !seg_is_punct(run_slice, rs, prev)
                {
                    prev.end = seg.end;
                } else if let Some(lead) = pending_lead.as_mut() {
                    lead.end = seg.end;
                } else {
                    pending_lead = Some(seg);
                }
                continue;
            }
            let mut cur = seg;
            if let Some(lead) = pending_lead.take() {
                cur.start = lead.start;
            }
            compact.push(cur);
        }
        if let Some(leftover) = pending_lead {
            if let Some(prev) = compact.last_mut() {
                prev.end = leftover.end;
            } else {
                compact.push(leftover);
            }
        }

        // Merge lone 1-char kana particles into adjacent romaji-bearing scraps only.
        let mut grouped: Vec<SpanSeg> = Vec::with_capacity(compact.len());
        let mut i = 0usize;
        while i < compact.len() {
            let cur = compact[i].clone();
            if seg_is_tiny_kana_particle(run_slice, rs, &cur) {
                let prev_ok = grouped.last().is_some_and(|p| {
                    !p.reading.is_empty()
                        && p.end == cur.start
                        && (cur.end - p.start) <= MAX_GROUP_CHARS
                });
                let next_ok = compact.get(i + 1).is_some_and(|n| {
                    !n.reading.is_empty()
                        && cur.end == n.start
                        && (n.end - cur.start) <= MAX_GROUP_CHARS
                });
                if prev_ok {
                    let prev = grouped.last_mut().unwrap();
                    prev.end = cur.end;
                    push_reading(&mut prev.reading, &cur.reading);
                    i += 1;
                    continue;
                } else if next_ok {
                    let mut next = compact[i + 1].clone();
                    next.start = cur.start;
                    let mut joined = cur.reading;
                    push_reading(&mut joined, &next.reading);
                    next.reading = joined;
                    grouped.push(next);
                    i += 2;
                    continue;
                }
            }
            grouped.push(cur);
            i += 1;
        }

        for seg in grouped {
            let tok: String = chars[seg.start..seg.end].iter().collect();
            if !tok.is_empty() {
                out.push((tok, seg.start, seg.reading));
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(text: &str, needle: &str, reading: &str) -> RomajiSpan {
        let byte_start = text.find(needle).expect("needle present");
        RomajiSpan {
            byte_start,
            byte_end: byte_start + needle.len(),
            reading: reading.to_owned(),
        }
    }

    #[test]
    fn keeps_japanese_spans_intact_and_merges_tiny_particles() {
        let text = "みっつ まっすぐなこの気持ち 気づいて";
        let spans = vec![
            span(text, "みっつ", "mittsu"),
            span(text, "まっすぐ", "massugu"),
            span(text, "な", "na"),
            span(text, "この", "kono"),
            span(text, "気持ち", "kimochi"),
            span(text, "気づいて", "kizuite"),
        ];
        let toks = tokenize_with_spans(text, &spans);
        assert!(toks.iter().any(|(t, _, r)| t == "気持ち" && r == "kimochi"));
        assert!(toks.iter().any(|(t, _, r)| t == "みっつ" && r == "mittsu"));
        assert!(
            toks.iter()
                .any(|(t, _, r)| t == "気づいて" && r == "kizuite")
        );
        assert!(!toks.iter().any(|(t, _, _)| t == "な"));
        assert!(
            toks.iter().all(|(t, _, _)| !(t.contains('気')
                && !t.contains("持ち")
                && !t.contains("づいて")))
        );
    }

    #[test]
    fn maps_korean_and_mixed_english_words_one_to_one() {
        let text = "그렇게나 말하고 싶던 I say I love you";
        let spans = vec![
            span(text, "그렇게나", "geureokena"),
            span(text, "말하고", "malhago"),
            span(text, "싶던", "sipdeon"),
        ];
        let toks = tokenize_with_spans(text, &spans);
        assert_eq!(toks.len(), 8);
        assert_eq!(toks[0].0, "그렇게나");
        assert_eq!(toks[0].2, "geureokena");
        assert_eq!(toks[1].0, "말하고");
        assert_eq!(toks[1].2, "malhago");
        assert_eq!(toks[2].0, "싶던");
        assert_eq!(toks[2].2, "sipdeon");
        for tok in &toks[3..] {
            assert!(
                tok.2.is_empty(),
                "english word '{}' got romaji '{}'",
                tok.0,
                tok.2
            );
        }
    }

    #[test]
    fn separates_ascii_from_japanese_and_attaches_punctuation() {
        let text = "夏のPartyで声を！";
        let spans = vec![
            span(text, "夏の", "natsu no"),
            span(text, "で", "de"),
            span(text, "声を", "koe o"),
        ];
        let toks = tokenize_with_spans(text, &spans);
        assert!(toks.iter().any(|(t, _, r)| t == "Party" && r.is_empty()));
        assert!(
            toks.iter()
                .any(|(t, _, r)| t.contains("声を！") && r.contains("koe o"))
        );
        assert!(!toks.iter().any(|(t, _, _)| t == "！"));
    }

    #[test]
    fn handles_corrupted_overlapping_and_out_of_bounds_spans() {
        let text = "君の名前を呼ぶよ";
        let spans = vec![
            RomajiSpan {
                byte_start: 1, // mid-UTF-8 boundary
                byte_end: 4,
                reading: "bad".to_owned(),
            },
            RomajiSpan {
                byte_start: 0,
                byte_end: 999,
                reading: "oob".to_owned(),
            },
            span(text, "君の", "kimi no"),
            span(text, "の名前", "no namae"),
            span(text, "を呼ぶよ", "o yobu yo"),
        ];
        let toks = tokenize_with_spans(text, &spans);
        assert!(!toks.is_empty());
        assert!(
            !toks
                .iter()
                .any(|(_, _, r)| r.contains("bad") || r.contains("oob"))
        );
        let joined_r = toks
            .iter()
            .map(|(_, _, r)| r.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(joined_r.matches("namae").count(), 1);
    }

    #[test]
    fn keeps_unspaced_korean_compound_spans_intact() {
        let text = "사랑해줘요영원히";
        let spans = vec![
            span(text, "사랑해", "saranghae"),
            span(text, "줘요", "jwoyo"),
            span(text, "영원히", "yeongwonhi"),
        ];
        let toks = tokenize_with_spans(text, &spans);
        assert_eq!(toks.len(), 3);
        assert_eq!(toks[0].0, "사랑해");
        assert_eq!(toks[0].2, "saranghae");
        assert_eq!(toks[1].0, "줘요");
        assert_eq!(toks[1].2, "jwoyo");
        assert_eq!(toks[2].0, "영원히");
        assert_eq!(toks[2].2, "yeongwonhi");
    }

    #[test]
    fn attaches_quotes_and_punctuation_without_orphan_scraps() {
        let text = "「ねぇ、教えてくれる？」";
        let spans = vec![
            span(text, "ねぇ", "nee"),
            span(text, "教えて", "oshiete"),
            span(text, "くれる", "kureru"),
        ];
        let toks = tokenize_with_spans(text, &spans);
        assert_eq!(toks.len(), 3);
        assert!(toks[0].0.starts_with('「') && toks[0].2 == "nee");
        assert!(toks[2].0.ends_with('」') && toks[2].2 == "kureru");
    }
}
