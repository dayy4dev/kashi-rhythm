//! Korean Hangul -> Revised Romanization with per-word spans.

use crate::lyrics::model::RomajiSpan;

const HANGUL_BASE: u32 = 0xAC00;
const HANGUL_END: u32 = 0xD7A3;

const CHO: [&str; 19] = [
    "g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p",
    "h",
];

const JUNG: [&str; 21] = [
    "a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we",
    "wi", "yu", "eu", "ui", "i",
];

const JONG: [&str; 28] = [
    "", "k", "k", "k", "n", "n", "n", "t", "l", "k", "m", "l", "l", "l", "p", "l", "m", "p", "p",
    "t", "t", "ng", "t", "t", "k", "t", "p", "",
];

pub fn is_hangul_syllable(ch: char) -> bool {
    let code = ch as u32;
    (HANGUL_BASE..=HANGUL_END).contains(&code)
}

pub fn has_hangul(text: &str) -> bool {
    text.chars().any(is_hangul_syllable)
}

#[derive(Clone, Copy)]
struct Syl {
    cho: usize,
    jung: usize,
    jong: usize,
}

fn decompose(ch: char) -> Option<Syl> {
    let code = ch as u32;
    if !(HANGUL_BASE..=HANGUL_END).contains(&code) {
        return None;
    }
    let idx = code - HANGUL_BASE;
    let cho = (idx / (21 * 28)) as usize;
    let jung = ((idx % (21 * 28)) / 28) as usize;
    let jong = (idx % 28) as usize;
    Some(Syl { cho, jung, jong })
}

// For double batchim (e.g. ㄺ, ㄻ, ㅄ), split into (left_jong, right_cho_for_liaison).
fn split_jong_for_liaison(jong: usize) -> (usize, usize) {
    match jong {
        1 => (0, 0),    // ㄱ -> g
        2 => (0, 1),    // ㄲ -> kk
        3 => (1, 9),    // ㄳ -> k + s
        4 => (0, 2),    // ㄴ -> n
        5 => (4, 12),   // ㄵ -> n + j
        6 => (4, 18),   // ㄶ -> n + h (drops h)
        7 => (0, 3),    // ㄷ -> d
        8 => (0, 5),    // ㄹ -> r
        9 => (8, 0),    // ㄺ -> l + g
        10 => (8, 6),   // ㄻ -> l + m
        11 => (8, 7),   // ㄼ -> l + b
        12 => (8, 9),   // ㄽ -> l + s
        13 => (8, 16),  // ㄾ -> l + t
        14 => (8, 17),  // ㄿ -> l + p
        15 => (8, 18),  // ㅀ -> l + h (drops h)
        16 => (0, 6),   // ㅁ -> m
        17 => (0, 7),   // ㅂ -> b
        18 => (17, 9),  // ㅄ -> p + s
        19 => (0, 9),   // ㅅ -> s
        20 => (0, 10),  // ㅆ -> ss
        21 => (21, 11), // ㅇ stays ng
        22 => (0, 12),  // ㅈ -> j
        23 => (0, 14),  // ㅊ -> ch
        24 => (0, 15),  // ㅋ -> k
        25 => (0, 16),  // ㅌ -> t
        26 => (0, 17),  // ㅍ -> p
        27 => (0, 18),  // ㅎ silent before vowel
        _ => (jong, 11),
    }
}

fn is_k_coda(jong: usize) -> bool {
    matches!(jong, 1 | 2 | 3 | 9 | 24)
}

fn is_t_coda(jong: usize) -> bool {
    matches!(jong, 7 | 19 | 20 | 22 | 23 | 25 | 27)
}

fn is_p_coda(jong: usize) -> bool {
    matches!(jong, 14 | 17 | 18 | 26)
}

fn romanize_word(word: &str) -> String {
    let mut syls: Vec<Syl> = word.chars().filter_map(decompose).collect();
    if syls.is_empty() {
        return String::new();
    }

    for i in 0..syls.len().saturating_sub(1) {
        let j = syls[i].jong;
        let c = syls[i + 1].cho;
        if j == 0 {
            continue;
        }

        // Aspiration with ㅎ (either batchim ㅎ/ㄶ/ㅀ or initial ㅎ).
        if matches!(j, 27 | 6 | 15) {
            let rem = match j {
                6 => 4,  // ㄴ
                15 => 8, // ㄹ
                _ => 0,
            };
            match c {
                0 => {
                    syls[i].jong = rem;
                    syls[i + 1].cho = 15; // k
                    continue;
                }
                3 => {
                    syls[i].jong = rem;
                    syls[i + 1].cho = 16; // t
                    continue;
                }
                7 => {
                    syls[i].jong = rem;
                    syls[i + 1].cho = 17; // p
                    continue;
                }
                12 => {
                    syls[i].jong = rem;
                    syls[i + 1].cho = 14; // ch
                    continue;
                }
                11 => {
                    syls[i].jong = rem; // silent ㅎ before vowel
                    continue;
                }
                _ => {}
            }
        }
        if c == 18 {
            if is_k_coda(j) {
                syls[i].jong = if j == 9 { 8 } else { 0 };
                syls[i + 1].cho = 15;
                continue;
            }
            if is_t_coda(j) {
                syls[i].jong = 0;
                syls[i + 1].cho = 16;
                continue;
            }
            if is_p_coda(j) {
                syls[i].jong = 0;
                syls[i + 1].cho = 17;
                continue;
            }
        }

        // Liaison when next syllable starts with silent ㅇ.
        if c == 11 {
            if j == 21 {
                continue; // ㅇ stays ng
            }
            // Palatalization for ㄷ/ㅌ before 이.
            if j == 7 && syls[i + 1].jung == 20 {
                syls[i].jong = 0;
                syls[i + 1].cho = 12; // j
                continue;
            }
            if j == 25 && syls[i + 1].jung == 20 {
                syls[i].jong = 0;
                syls[i + 1].cho = 14; // ch
                continue;
            }
            let (left, right) = split_jong_for_liaison(j);
            if right != 18 {
                syls[i].jong = left;
                syls[i + 1].cho = right;
                continue;
            }
        }

        // Nasalization before ㄴ(2) or ㅁ(6).
        if matches!(c, 2 | 6) {
            if is_k_coda(j) {
                syls[i].jong = 21; // ng
                continue;
            }
            if is_t_coda(j) {
                syls[i].jong = 4; // n
                continue;
            }
            if is_p_coda(j) {
                syls[i].jong = 16; // m
                continue;
            }
            if j == 8 && c == 2 {
                // ㄹ + ㄴ -> ll
                syls[i + 1].cho = 5;
                continue;
            }
        }

        // Liquidization: ㄴ + ㄹ -> ll.
        if j == 4 && c == 5 {
            syls[i].jong = 8; // l
            continue;
        }
    }

    let mut out = String::with_capacity(syls.len() * 3);
    for (i, s) in syls.iter().enumerate() {
        let mut onset = CHO[s.cho];
        // Revised Romanization renders ㄹ as "l" after another "l" coda.
        if s.cho == 5 && i > 0 && JONG[syls[i - 1].jong] == "l" {
            onset = "l";
        }
        out.push_str(onset);
        out.push_str(JUNG[s.jung]);
        out.push_str(JONG[s.jong]);
    }
    out
}

#[cfg(feature = "ko-dic-mmap")]
const MIN_SEGMENT_SYLLABLES: usize = 5;

#[cfg(feature = "ko-dic-mmap")]
mod kodic {
    use std::borrow::Cow;
    use std::path::PathBuf;
    use std::sync::Mutex;

    use lindera::dictionary::load_dictionary_with_options;
    use lindera::mode::Mode;
    use lindera::segmenter::Segmenter;

    use crate::ipc::default_data_dir;

    static SEGMENTER: Mutex<Option<Option<Segmenter>>> = Mutex::new(None);

    pub(super) fn evict_dict() {
        if let Ok(mut slot) = SEGMENTER.lock() {
            *slot = None;
        }
    }

    pub(super) fn external_dict_candidates() -> Vec<PathBuf> {
        let mut out = Vec::new();
        if let Ok(custom) = std::env::var("KR_KO_DICT_DIR")
            && !custom.is_empty()
        {
            out.push(PathBuf::from(custom));
        }
        out.push(default_data_dir().join("dict").join("ko-dic"));
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            out.push(dir.join("dict").join("ko-dic"));
        }
        out
    }

    fn load_segmenter() -> Option<Segmenter> {
        for dir in external_dict_candidates() {
            if dir.join("metadata.json").is_file()
                && let Some(path_str) = dir.to_str()
                && let Ok(dict) = load_dictionary_with_options(path_str, true)
            {
                return Some(Segmenter::new(Mode::Normal, dict, None));
            }
        }
        #[cfg(feature = "ko-dic")]
        if let Ok(dict) = load_dictionary_with_options("embedded://ko-dic", false) {
            return Some(Segmenter::new(Mode::Normal, dict, None));
        }
        None
    }

    fn should_attach_to_prev(pos: &str) -> bool {
        // Attach Korean particles (J*), verb/adj endings (E*), and suffixes (XS*).
        pos.starts_with('J') || pos.starts_with('E') || pos.starts_with("XS")
    }

    pub(super) fn segment_ranges(chunk: &str) -> Option<Vec<(usize, usize)>> {
        let mut slot = SEGMENTER.lock().ok()?;
        let seg = slot.get_or_insert_with(load_segmenter).as_ref()?;
        let mut tokens = seg.segment(Cow::Borrowed(chunk)).ok()?;
        let mut ranges: Vec<(usize, usize)> = Vec::with_capacity(tokens.len());
        for tok in &mut tokens {
            let start = tok.byte_start;
            let end = tok.byte_end;
            if start >= end {
                continue;
            }
            let pos = tok.details().first().copied().unwrap_or_default();
            if let Some(prev) = ranges.last_mut()
                && should_attach_to_prev(pos)
            {
                prev.1 = end;
            } else {
                ranges.push((start, end));
            }
        }
        if ranges.is_empty() {
            None
        } else {
            Some(ranges)
        }
    }
}

fn push_romanized_chunk(out: &mut String, chunk: &str) {
    #[cfg(feature = "ko-dic-mmap")]
    if chunk.chars().count() >= MIN_SEGMENT_SYLLABLES
        && let Some(ranges) = kodic::segment_ranges(chunk)
    {
        for (i, (s, e)) in ranges.into_iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(&romanize_word(&chunk[s..e]));
        }
        return;
    }
    out.push_str(&romanize_word(chunk));
}

fn push_chunk_spans(spans: &mut Vec<RomajiSpan>, base_offset: usize, chunk: &str) {
    #[cfg(feature = "ko-dic-mmap")]
    if chunk.chars().count() >= MIN_SEGMENT_SYLLABLES
        && let Some(ranges) = kodic::segment_ranges(chunk)
    {
        for (s, e) in ranges {
            let reading = romanize_word(&chunk[s..e]);
            if !reading.is_empty() {
                spans.push(RomajiSpan {
                    byte_start: base_offset + s,
                    byte_end: base_offset + e,
                    reading,
                });
            }
        }
        return;
    }
    let reading = romanize_word(chunk);
    if !reading.is_empty() {
        spans.push(RomajiSpan {
            byte_start: base_offset,
            byte_end: base_offset + chunk.len(),
            reading,
        });
    }
}

pub fn romanize_korean(text: &str) -> String {
    if text.is_empty() || !has_hangul(text) {
        return String::new();
    }
    let mut out = String::with_capacity(text.len() * 2);
    let mut word_start: Option<usize> = None;
    for (idx, ch) in text.char_indices() {
        if is_hangul_syllable(ch) {
            if word_start.is_none() {
                word_start = Some(idx);
            }
        } else {
            if let Some(start) = word_start.take() {
                push_romanized_chunk(&mut out, &text[start..idx]);
            }
            out.push(ch);
        }
    }
    if let Some(start) = word_start {
        push_romanized_chunk(&mut out, &text[start..]);
    }
    out.trim().to_owned()
}

pub fn evict_korean_dict() {
    #[cfg(feature = "ko-dic-mmap")]
    kodic::evict_dict();
}

pub fn korean_spans_and_full(text: &str) -> (Vec<RomajiSpan>, String) {
    if text.is_empty() || !has_hangul(text) {
        return (Vec::new(), String::new());
    }
    let mut spans = Vec::new();
    let mut out = String::with_capacity(text.len() * 2);
    let mut word_start: Option<usize> = None;
    let flush = |start: usize, chunk: &str, spans: &mut Vec<RomajiSpan>, out: &mut String| {
        #[cfg(feature = "ko-dic-mmap")]
        if chunk.chars().count() >= MIN_SEGMENT_SYLLABLES
            && let Some(ranges) = kodic::segment_ranges(chunk)
        {
            for (i, (s, e)) in ranges.into_iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                let reading = romanize_word(&chunk[s..e]);
                out.push_str(&reading);
                if !reading.is_empty() {
                    spans.push(RomajiSpan {
                        byte_start: start + s,
                        byte_end: start + e,
                        reading,
                    });
                }
            }
            return;
        }
        let reading = romanize_word(chunk);
        out.push_str(&reading);
        if !reading.is_empty() {
            spans.push(RomajiSpan {
                byte_start: start,
                byte_end: start + chunk.len(),
                reading,
            });
        }
    };
    for (idx, ch) in text.char_indices() {
        if is_hangul_syllable(ch) {
            if word_start.is_none() {
                word_start = Some(idx);
            }
        } else {
            if let Some(start) = word_start.take() {
                flush(start, &text[start..idx], &mut spans, &mut out);
            }
            out.push(ch);
        }
    }
    if let Some(start) = word_start {
        flush(start, &text[start..], &mut spans, &mut out);
    }
    (spans, out.trim().to_owned())
}

pub fn korean_spans(text: &str) -> Vec<RomajiSpan> {
    if text.is_empty() || !has_hangul(text) {
        return Vec::new();
    }
    let mut spans = Vec::new();
    let mut word_start: Option<usize> = None;
    for (idx, ch) in text.char_indices() {
        if is_hangul_syllable(ch) {
            if word_start.is_none() {
                word_start = Some(idx);
            }
        } else if let Some(start) = word_start.take() {
            push_chunk_spans(&mut spans, start, &text[start..idx]);
        }
    }
    if let Some(start) = word_start {
        push_chunk_spans(&mut spans, start, &text[start..]);
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_hangul_and_romanizes_mixed_lyric_line() {
        assert!(has_hangul("사랑해"));
        assert!(!has_hangul("Hello world"));
        assert!(!has_hangul("かわいくてごめん"));

        let line = "그렇게나 말하고 싶던 I say I love you";
        let spans = korean_spans(line);
        assert_eq!(spans.len(), 3);
        assert_eq!(&line[spans[0].byte_start..spans[0].byte_end], "그렇게나");
        assert_eq!(spans[0].reading, "geureokena");
        assert_eq!(spans[1].reading, "malhago");
        assert_eq!(spans[2].reading, "sipdeon");
        assert_eq!(
            romanize_korean(line),
            "geureokena malhago sipdeon I say I love you"
        );
    }

    #[test]
    fn applies_liaison_nasalization_and_liquidization() {
        assert_eq!(romanize_korean("음악"), "eumak");
        assert_eq!(romanize_korean("있어"), "isseo");
        assert_eq!(romanize_korean("합니다"), "hamnida");
        assert_eq!(romanize_korean("없는"), "eomneun");
        assert_eq!(romanize_korean("신라"), "silla");
        assert_eq!(romanize_korean("좋아"), "joa");
        assert_eq!(romanize_korean("같이"), "gachi");
    }

    #[cfg(feature = "ko-dic-mmap")]
    #[test]
    fn kodic_segments_spaceless_korean_lyrics() {
        let available = cfg!(feature = "ko-dic")
            || kodic::external_dict_candidates()
                .iter()
                .any(|d| d.join("metadata.json").is_file());
        if !available {
            return;
        }
        let line = "그게언제쯤일까어떤사람일까";
        let rom = romanize_korean(line);
        let spans = korean_spans(line);
        assert!(
            spans.len() >= 2,
            "expected multiple Korean spans, got {spans:?}"
        );
        assert!(
            rom.contains(' '),
            "expected spaced Korean romanization, got {rom:?}"
        );
    }
}
