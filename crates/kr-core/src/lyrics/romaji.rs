//! Japanese script detection and contextual under-ruby romaji conversion.
//!
//! When the `romaji-ipadic` feature is enabled, uses `lindera` with a lazily
//! initialized embedded IPADIC dictionary (0 MB RAM until Japanese text is seen)
//! plus lyric-domain contextual post-processing for particle readings, `君`
//! (`kimi` vs honorific `kun`), volitional verb merging (`行こう -> ikou`),
//! `何` (`nan` vs `nani`), common lyric compounds, and modern katakana digraphs.
//! Falls back to `wana_kana` for kana-only runs when disabled or missing a reading.

use wana_kana::ConvertJapanese;

use crate::lyrics::korean::{has_hangul, korean_spans, romanize_korean};
use crate::lyrics::model::{Line, RomajiSpan, normalize_text};

const KATAKANA_EXTENDED_DIGRAPHS: &[(&str, &str)] = &[
    ("ディ", "di"),
    ("ティ", "ti"),
    ("デュ", "dyu"),
    ("テュ", "tyu"),
    ("トゥ", "tu"),
    ("ドゥ", "du"),
    ("ファ", "fa"),
    ("フィ", "fi"),
    ("フェ", "fe"),
    ("フォ", "fo"),
    ("フュ", "fyu"),
    ("ウィ", "wi"),
    ("ウェ", "we"),
    ("ウォ", "wo"),
    ("ヴァ", "va"),
    ("ヴィ", "vi"),
    ("ヴェ", "ve"),
    ("ヴォ", "vo"),
    ("ヴ", "vu"),
    ("シェ", "she"),
    ("ジェ", "je"),
    ("チェ", "che"),
    ("ツァ", "tsa"),
    ("ツィ", "tsi"),
    ("ツェ", "tse"),
    ("ツォ", "tso"),
];

/// Returns `true` if `text` contains Hiragana or Katakana.
pub fn has_kana(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c, '\u{3040}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}'))
}

/// Returns `true` if `text` contains Hiragana, Katakana, or CJK Unified Ideographs.
pub fn has_japanese(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c,
            '\u{3040}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}'
        )
    })
}

pub fn is_japanese_song(lines: &[Line]) -> bool {
    lines
        .iter()
        .any(|l| !l.text.is_empty() && has_kana(&l.text))
}

/// Converts Katakana/Hiragana text into Hepburn romaji with accurate modern
/// katakana digraphs (e.g., `メロディー -> merodii`, `パーティー -> paatii`).
pub fn kana_to_romaji(kana: &str) -> String {
    let mut out = String::with_capacity(kana.len() * 2);
    let mut pending_kana = String::new();
    let mut rest = kana;

    let flush_pending = |buf: &mut String, out: &mut String| {
        if !buf.is_empty() {
            out.push_str(&buf.to_romaji());
            buf.clear();
        }
    };

    while !rest.is_empty() {
        if let Some((pat, roma)) = KATAKANA_EXTENDED_DIGRAPHS
            .iter()
            .find(|(pat, _)| rest.starts_with(pat))
        {
            flush_pending(&mut pending_kana, &mut out);
            out.push_str(roma);
            rest = &rest[pat.len()..];
            continue;
        }
        let ch = rest.chars().next().unwrap();
        let next = &rest[ch.len_utf8()..];
        if ch == 'ー' && pending_kana.is_empty() {
            if let Some(vowel) = out
                .chars()
                .last()
                .filter(|c| matches!(c, 'a' | 'i' | 'u' | 'e' | 'o'))
            {
                out.push(vowel);
            }
            rest = next;
            continue;
        }
        pending_kana.push(ch);
        rest = next;
    }
    flush_pending(&mut pending_kana, &mut out);

    out.replace("xtsu", "t").trim().to_owned()
}

#[cfg(feature = "romaji-ipadic-mmap")]
fn clean_full_line(parts: &[String]) -> String {
    let mut joined = parts.join(" ");
    for (from, to) in [('、', ','), ('。', '.'), ('！', '!'), ('？', '?')] {
        joined = joined.replace(from, &to.to_string());
    }
    let mut out = String::with_capacity(joined.len());
    let mut prev_space = false;
    let mut prev_open = false;
    for ch in joined.chars() {
        if ch.is_whitespace() {
            if !out.is_empty() && !prev_open {
                prev_space = true;
            }
            continue;
        }
        let close_punct = matches!(
            ch,
            ',' | '.' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '>' | '…'
        );
        if prev_space && !close_punct {
            out.push(' ');
        }
        prev_space = false;
        prev_open = matches!(ch, '(' | '[' | '{' | '<');
        out.push(ch);
    }
    out.trim().to_owned()
}

/// Trait implemented by Japanese romaji tokenizers.
pub trait RomajiProvider: Send + Sync {
    fn spans(&self, text: &str) -> Vec<RomajiSpan>;
    fn full_line(&self, text: &str) -> String;
}

/// Lightweight kana-only fallback when morphological dictionaries are disabled.
#[derive(Debug, Default)]
pub struct KanaFallbackProvider;

impl RomajiProvider for KanaFallbackProvider {
    fn spans(&self, text: &str) -> Vec<RomajiSpan> {
        if text.is_empty() || !has_kana(text) {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut run_start: Option<usize> = None;
        for (idx, ch) in text.char_indices() {
            let is_kana = matches!(ch, '\u{3040}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}');
            match (is_kana, run_start) {
                (true, None) => run_start = Some(idx),
                (false, Some(start)) => {
                    let slice = &text[start..idx];
                    let reading = kana_to_romaji(slice);
                    if !reading.is_empty() && !reading.eq_ignore_ascii_case(slice) {
                        out.push(RomajiSpan {
                            byte_start: start,
                            byte_end: idx,
                            reading,
                        });
                    }
                    run_start = None;
                }
                _ => {}
            }
        }
        if let Some(start) = run_start {
            let slice = &text[start..];
            let reading = kana_to_romaji(slice);
            if !reading.is_empty() && !reading.eq_ignore_ascii_case(slice) {
                out.push(RomajiSpan {
                    byte_start: start,
                    byte_end: text.len(),
                    reading,
                });
            }
        }
        out
    }

    fn full_line(&self, text: &str) -> String {
        if text.is_empty() || !has_kana(text) {
            return String::new();
        }
        let out = kana_to_romaji(text);
        if out.eq_ignore_ascii_case(&normalize_text(text)) {
            String::new()
        } else {
            out
        }
    }
}

#[cfg(feature = "romaji-ipadic-mmap")]
mod ipadic {
    use std::borrow::Cow;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    use lindera::dictionary::load_dictionary_with_options;
    use lindera::mode::Mode;
    use lindera::segmenter::Segmenter;

    use super::{
        KanaFallbackProvider, RomajiProvider, clean_full_line, has_japanese, has_kana,
        kana_to_romaji,
    };
    use crate::ipc::default_data_dir;
    use crate::lyrics::model::{RomajiSpan, normalize_text};

    #[derive(Debug)]
    struct RawToken {
        byte_start: usize,
        byte_end: usize,
        surface: String,
        pos1: String,
        pos2: String,
        cform: String,
        reading: String,
        is_particle: bool,
    }

    static SEGMENTER: OnceLock<Option<Segmenter>> = OnceLock::new();

    pub(super) fn external_dict_candidates() -> Vec<PathBuf> {
        let mut out = Vec::new();
        if let Ok(custom) = std::env::var("KR_DICT_DIR")
            && !custom.is_empty()
        {
            out.push(PathBuf::from(custom));
        }
        out.push(default_data_dir().join("dict").join("ipadic"));
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            out.push(dir.join("dict").join("ipadic"));
        }
        out
    }

    fn get_segmenter() -> Option<&'static Segmenter> {
        SEGMENTER
            .get_or_init(|| {
                for dir in external_dict_candidates() {
                    if dir.join("metadata.json").is_file()
                        && let Some(path_str) = dir.to_str()
                        && let Ok(dict) = load_dictionary_with_options(path_str, true)
                    {
                        return Some(Segmenter::new(Mode::Normal, dict, None));
                    }
                }
                #[cfg(feature = "romaji-ipadic")]
                if let Ok(dict) = load_dictionary_with_options("embedded://ipadic", false) {
                    return Some(Segmenter::new(Mode::Normal, dict, None));
                }
                None
            })
            .as_ref()
    }

    fn particle_override(surface: &str) -> Option<&'static str> {
        match surface {
            "は" => Some("wa"),
            "へ" => Some("e"),
            "を" => Some("o"),
            _ => None,
        }
    }

    fn single_token_override(surface: &str, reading: &str) -> Option<&'static str> {
        match (surface, reading) {
            ("こんにちは", _) => Some("コンニチワ"),
            ("こんばんは", _) => Some("コンバンワ"),
            ("では", "デハ") => Some("デワ"),
            ("春風", "シュンプウ") => Some("ハルカゼ"),
            _ => None,
        }
    }

    fn compound_override(
        prev_pos2: Option<&str>,
        first: &str,
        second: &str,
    ) -> Option<&'static str> {
        match (first, second) {
            ("灯", "籠") => Some("トウロウ"),
            ("雨", "音") => Some("アマオト"),
            ("春", "風") => Some("ハルカゼ"),
            ("一", "人") if prev_pos2 != Some("数") => Some("ヒトリ"),
            ("二", "人") if prev_pos2 != Some("数") => Some("フタリ"),
            _ => None,
        }
    }

    fn is_katakana_only(text: &str) -> bool {
        !text.is_empty() && text.chars().all(|c| matches!(c, '\u{30A0}'..='\u{30FF}'))
    }

    fn is_person_name_prefix(prev: Option<&RawToken>) -> bool {
        let Some(p) = prev else {
            return false;
        };
        if p.pos2 == "固有名詞" {
            return true;
        }
        p.pos1 == "名詞" && is_katakana_only(&p.surface)
    }

    fn next_triggers_nan(next_surface: &str) -> bool {
        const PREFIXES: &[&str] = &["だ", "で", "ど", "な", "の", "と", "じ", "じゃ", "て"];
        PREFIXES.iter().any(|p| next_surface.starts_with(p))
    }

    fn apply_contextual_overrides(raw: &mut [RawToken]) {
        for i in 0..raw.len() {
            let single = single_token_override(&raw[i].surface, &raw[i].reading);
            if let Some(fixed) = single {
                raw[i].reading = fixed.to_owned();
                continue;
            }

            // IPADIC often mis-tags standalone 君 as honorific suffix クン after adverbs/verbs.
            if raw[i].surface == "君" && raw[i].reading == "クン" {
                let prev = i.checked_sub(1).map(|idx| &raw[idx]);
                if !is_person_name_prefix(prev) {
                    raw[i].reading = "キミ".to_owned();
                }
            }

            // Read 何 as nan before t/d/n-row words (e.g., 何でも -> nan demo, 何だ -> nan da).
            if raw[i].surface == "何"
                && raw[i].reading == "ナニ"
                && let Some(next) = raw.get(i + 1)
                && next_triggers_nan(&next.surface)
            {
                raw[i].reading = "ナン".to_owned();
            }
        }
    }

    fn tokenize_merged(text: &str) -> Vec<(usize, usize, String, String)> {
        let Some(segmenter) = get_segmenter() else {
            return Vec::new();
        };
        let Ok(mut tokens) = segmenter.segment(Cow::Borrowed(text)) else {
            return Vec::new();
        };

        let mut raw = Vec::with_capacity(tokens.len());
        let mut cursor = 0usize;
        for token in &mut tokens {
            let surface = token.surface.as_ref().to_owned();
            if surface.is_empty() {
                continue;
            }
            let start = if text[cursor..].starts_with(&surface) {
                cursor
            } else if let Some(rel) = text[cursor..].find(&surface) {
                cursor + rel
            } else {
                continue;
            };
            let end = start + surface.len();
            cursor = end;

            let details = token.details();
            let pos1 = details.first().copied().unwrap_or("").to_owned();
            let pos2 = details.get(1).copied().unwrap_or("").to_owned();
            let cform = details.get(5).copied().unwrap_or("").to_owned();
            let dict_reading = details.get(7).copied().unwrap_or("");
            let is_part_pos = pos1 == "助詞";

            let (reading, is_particle) = if is_part_pos
                && let Some(roma) = particle_override(&surface)
            {
                (roma.to_owned(), true)
            } else if !dict_reading.is_empty() && dict_reading != "*" && has_japanese(&surface) {
                (dict_reading.to_owned(), false)
            } else if has_kana(&surface) {
                (surface.clone(), false)
            } else {
                (String::new(), false)
            };

            raw.push(RawToken {
                byte_start: start,
                byte_end: end,
                surface,
                pos1,
                pos2,
                cform,
                reading,
                is_particle,
            });
        }

        apply_contextual_overrides(&mut raw);

        let mut merged = Vec::with_capacity(raw.len());
        let mut i = 0usize;
        while i < raw.len() {
            let mut byte_end = raw[i].byte_end;
            let byte_start = raw[i].byte_start;
            let mut surface = raw[i].surface.clone();
            let mut reading = raw[i].reading.clone();
            let is_particle = raw[i].is_particle;

            // Merge common lyric 2-token compounds misread or split by IPADIC.
            if i + 1 < raw.len() && raw[i + 1].byte_start == byte_end {
                let prev_pos2 = i.checked_sub(1).map(|idx| raw[idx].pos2.as_str());
                if let Some(fixed_reading) =
                    compound_override(prev_pos2, &raw[i].surface, &raw[i + 1].surface)
                {
                    i += 1;
                    byte_end = raw[i].byte_end;
                    surface.push_str(&raw[i].surface);
                    let roma = kana_to_romaji(fixed_reading);
                    merged.push((byte_start, byte_end, surface, roma));
                    i += 1;
                    continue;
                }
            }

            // Merge volitional verb + auxiliary う (e.g., 行こ + う -> ikou, 見よ + う -> miyou).
            if raw[i].cform == "未然ウ接続"
                && i + 1 < raw.len()
                && raw[i + 1].byte_start == byte_end
                && raw[i + 1].pos1 == "助動詞"
                && raw[i + 1].surface == "う"
            {
                i += 1;
                byte_end = raw[i].byte_end;
                surface.push_str(&raw[i].surface);
                reading.push_str(&raw[i].reading);
            }

            // Merge trailing sokuon (ッ/っ) with the next token for geminates
            // (e.g., 出会っ + て -> deatte, 待っ + て -> matte).
            while !reading.is_empty()
                && !is_particle
                && (reading.ends_with('ッ') || reading.ends_with('っ'))
                && i + 1 < raw.len()
                && !raw[i + 1].reading.is_empty()
                && !raw[i + 1].is_particle
                && raw[i + 1].byte_start == byte_end
            {
                i += 1;
                byte_end = raw[i].byte_end;
                surface.push_str(&raw[i].surface);
                reading.push_str(&raw[i].reading);
            }

            let roma = if reading.is_empty() || is_particle {
                reading
            } else {
                kana_to_romaji(&reading)
            };
            merged.push((byte_start, byte_end, surface, roma));
            i += 1;
        }
        merged
    }

    /// Contextual Japanese romaji provider backed by lazily loaded IPADIC.
    #[derive(Debug, Default)]
    pub struct LinderaRomajiProvider;

    impl RomajiProvider for LinderaRomajiProvider {
        fn spans(&self, text: &str) -> Vec<RomajiSpan> {
            if text.is_empty() || !has_japanese(text) {
                return Vec::new();
            }
            if get_segmenter().is_none() {
                return KanaFallbackProvider.spans(text);
            }
            let tokens = tokenize_merged(text);
            let mut out = Vec::new();
            for (start, end, surface, reading) in tokens {
                let trimmed = surface.trim();
                if trimmed.is_empty()
                    || !has_japanese(trimmed)
                    || reading.is_empty()
                    || reading.eq_ignore_ascii_case(trimmed)
                {
                    continue;
                }
                let lead = surface.len() - surface.trim_start().len();
                let trail = surface.len() - surface.trim_end().len();
                out.push(RomajiSpan {
                    byte_start: start + lead,
                    byte_end: end - trail,
                    reading,
                });
            }
            out
        }

        fn full_line(&self, text: &str) -> String {
            if text.is_empty() || !has_japanese(text) {
                return String::new();
            }
            if get_segmenter().is_none() {
                return KanaFallbackProvider.full_line(text);
            }
            let tokens = tokenize_merged(text);
            let parts: Vec<String> = tokens
                .into_iter()
                .filter_map(|(_, _, surface, reading)| {
                    let chosen = if reading.is_empty() { surface } else { reading };
                    let trimmed = chosen.trim();
                    (!trimmed.is_empty()).then(|| trimmed.to_owned())
                })
                .collect();
            if parts.is_empty() {
                return String::new();
            }
            let joined = clean_full_line(&parts);
            if joined.is_empty() || joined.eq_ignore_ascii_case(&normalize_text(text)) {
                String::new()
            } else {
                joined
            }
        }
    }
}

#[cfg(feature = "romaji-ipadic-mmap")]
pub use ipadic::LinderaRomajiProvider;

/// Returns the best available romaji provider for the active Cargo features.
pub fn default_romaji_provider() -> Box<dyn RomajiProvider> {
    #[cfg(feature = "romaji-ipadic-mmap")]
    {
        Box::new(LinderaRomajiProvider)
    }
    #[cfg(not(feature = "romaji-ipadic-mmap"))]
    {
        Box::new(KanaFallbackProvider)
    }
}

pub fn is_romaji_song(lines: &[Line]) -> bool {
    lines.iter().any(|l| {
        (!l.text.is_empty() && (has_kana(&l.text) || has_hangul(&l.text)))
            || (!l.adlib.is_empty() && (has_kana(&l.adlib) || has_hangul(&l.adlib)))
    })
}

fn romanize_text(
    text: &str,
    provider: &dyn RomajiProvider,
    japanese: bool,
    korean: bool,
) -> String {
    let has_jp = japanese && has_japanese(text);
    let has_kr = korean && has_hangul(text);
    if !has_jp && !has_kr {
        return String::new();
    }
    let base = if has_jp {
        provider.full_line(text)
    } else {
        text.to_owned()
    };
    if has_kr { romanize_korean(&base) } else { base }
}

pub fn fill_romaji(lines: &mut [Line], provider: &dyn RomajiProvider) -> usize {
    fill_romaji_scripts(lines, provider, true, true)
}

pub fn fill_romaji_scripts(
    lines: &mut [Line],
    provider: &dyn RomajiProvider,
    japanese: bool,
    korean: bool,
) -> usize {
    if (!japanese && !korean) || !is_romaji_song(lines) {
        return 0;
    }
    let mut count = 0usize;
    for line in lines.iter_mut() {
        let mut filled = false;
        if !line.text.is_empty() {
            let has_kr = korean && has_hangul(&line.text);
            let has_jp = japanese && has_japanese(&line.text);
            if has_kr || has_jp {
                if line.romaji_spans.is_empty() {
                    if has_jp && has_kr {
                        let mut merged = provider.spans(&line.text);
                        merged.extend(korean_spans(&line.text));
                        merged.sort_by_key(|sp| sp.byte_start);
                        line.romaji_spans = merged;
                    } else if has_kr {
                        line.romaji_spans = korean_spans(&line.text);
                    } else {
                        line.romaji_spans = provider.spans(&line.text);
                    }
                }
                if line.romaji.is_empty() {
                    line.romaji = romanize_text(&line.text, provider, japanese, korean);
                }
                filled |= !line.romaji_spans.is_empty() || !line.romaji.is_empty();
            }
        }
        if !line.adlib.is_empty() && line.adlib_romaji.is_empty() {
            let ad_r = romanize_text(&line.adlib, provider, japanese, korean);
            if !ad_r.is_empty() {
                line.adlib_romaji = ad_r;
                filled = true;
            }
        }
        if filled {
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_kana_and_kanji() {
        assert!(has_kana("かわいくてごめん"));
        assert!(!has_kana("可愛"));
        assert!(has_japanese("可愛くてごめん"));
        assert!(!has_japanese("Hello world"));
    }

    #[test]
    fn kana_fallback_produces_spans_and_full_line() {
        let provider = KanaFallbackProvider;
        let spans = provider.spans("ごめんね");
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].reading, "gomenne");
        assert_eq!(provider.full_line("ごめんね"), "gomenne");
    }

    #[test]
    fn fills_adlib_romaji_for_japanese_and_korean() {
        let provider = KanaFallbackProvider;
        let mut jp = Line::new(1.0, "Hello");
        jp.adlib = "ごめんね".to_owned();
        let mut kr = Line::new(2.0, "World");
        kr.adlib = "사랑해요".to_owned();
        let mut lines = vec![jp, kr];
        fill_romaji_scripts(&mut lines, &provider, true, true);
        assert_eq!(lines[0].adlib_romaji, "gomenne");
        assert_eq!(lines[1].adlib_romaji, "saranghaeyo");
    }

    #[test]
    fn converts_modern_katakana_digraphs_and_long_vowels() {
        assert_eq!(kana_to_romaji("メロディー"), "merodii");
        assert_eq!(kana_to_romaji("パーティー"), "paatii");
        assert_eq!(kana_to_romaji("スーパーヒーロー"), "suupaahiiroo");
        assert_eq!(kana_to_romaji("カフェ"), "kafe");
    }

    #[cfg(feature = "romaji-ipadic-mmap")]
    fn ipadic_dict_available() -> bool {
        cfg!(feature = "romaji-ipadic")
            || ipadic::external_dict_candidates()
                .iter()
                .any(|p| p.exists())
    }

    #[cfg(feature = "romaji-ipadic-mmap")]
    #[test]
    fn lindera_handles_particles_kanji_and_sokuon() {
        if !ipadic_dict_available() {
            return;
        }
        let provider = LinderaRomajiProvider;
        let spans = provider.spans("君は待っている");
        let readings: Vec<&str> = spans.iter().map(|s| s.reading.as_str()).collect();
        assert!(readings.contains(&"wa"), "got {readings:?}");
        assert!(
            readings.iter().any(|r| r.contains("matte")),
            "expected geminate matte, got {readings:?}"
        );
        let kawaii = provider.full_line("可愛くてごめん");
        assert!(kawaii.contains("gomen"), "got {kawaii}");
    }

    #[cfg(feature = "romaji-ipadic-mmap")]
    #[test]
    fn lindera_fixes_lyric_readings_without_breaking_names() {
        if !ipadic_dict_available() {
            return;
        }
        let provider = LinderaRomajiProvider;
        assert_eq!(
            provider.full_line("早く君に伝えなきゃね"),
            "hayaku kimi ni tsutae nakya ne"
        );
        assert_eq!(provider.full_line("太郎君と遊んだ"), "tarou kun to ason da");
        assert_eq!(
            provider.full_line("田中君は優しい"),
            "tanaka kun wa yasashii"
        );
        assert_eq!(provider.full_line("夢灯籠"), "yume tourou");
        assert_eq!(provider.full_line("何処へ行こう"), "doko e ikou");
        assert_eq!(provider.full_line("見ようよ"), "miyou yo");
        assert_eq!(provider.full_line("食べよう"), "tabeyou");
        assert_eq!(provider.full_line("何でもないや"), "nan de mo nai ya");
        assert_eq!(provider.full_line("何がしたいの"), "nani ga shi tai no");
        assert_eq!(
            provider.full_line("二人だけの秘密"),
            "futari dake no himitsu"
        );
        assert_eq!(provider.full_line("こんにちは"), "konnichiwa");
        assert_eq!(provider.full_line("こんばんは"), "konbanwa");
        assert_eq!(provider.full_line("メロディー"), "merodii");
        assert_eq!(provider.full_line("雨音が響く"), "amaoto ga hibiku");
        assert_eq!(
            provider.full_line("春風に吹かれて"),
            "harukaze ni fuka re te"
        );
        assert_eq!(provider.full_line("十二人"), "juu ni nin");
    }
}
