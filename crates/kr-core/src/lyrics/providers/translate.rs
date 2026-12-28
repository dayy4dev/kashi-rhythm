use serde_json::Value;

use crate::lyrics::model::Line;

use super::{NETEASE_UA, TRANSLATE_API};

const MAX_CHUNK_CHARS: usize = 1800;
const MAX_SPLIT_BUDGET: usize = 12;

// Avoid `sl=auto` misclassifying mixed-script songs (e.g. J-pop with English choruses).
pub(super) fn detect_source_lang(texts: &[String], target: &str) -> (&'static str, bool) {
    let mut kana = 0usize;
    let mut hangul = 0usize;
    let mut han = 0usize;
    let mut cyrillic = 0usize;
    let mut latin = 0usize;

    for text in texts {
        for ch in text.chars() {
            match ch {
                '\u{3040}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' => kana += 1,
                '\u{AC00}'..='\u{D7AF}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' => {
                    hangul += 1;
                }
                '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' => han += 1,
                '\u{0400}'..='\u{04FF}' => cyrillic += 1,
                'A'..='Z' | 'a'..='z' => latin += 1,
                _ => {}
            }
        }
    }

    let total = kana + hangul + han + cyrillic + latin;
    if total == 0 {
        return ("auto", false);
    }

    let detected = if kana >= 4 || (kana > 0 && (kana + han) * 100 >= total * 15 && kana * 8 >= han)
    {
        "ja"
    } else if hangul >= 4 || (hangul > 0 && hangul * 100 >= total * 15) {
        "ko"
    } else if han >= 8 && kana == 0 && hangul == 0 {
        "zh-CN"
    } else if cyrillic >= 10 && cyrillic >= latin {
        "ru"
    } else {
        "auto"
    };

    if detected == target {
        // Mixed-script songs targeting the dominant script still need foreign lines translated.
        let skip = match detected {
            "ja" | "ko" | "zh-CN" | "ru" => latin <= 8,
            _ => false,
        };
        if skip {
            return (detected, true);
        }
        return ("auto", false);
    }

    (detected, false)
}

pub(super) fn sanitize_line_for_transport(text: &str) -> String {
    if text.contains(['\r', '\n']) {
        text.split(['\r', '\n'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        text.to_owned()
    }
}

pub(super) fn chunk_texts(texts: &[String], max_chars: usize) -> Vec<&[String]> {
    let mut chunks = Vec::new();
    let mut start = 0;
    let mut chars_in_chunk = 0;

    for (idx, text) in texts.iter().enumerate() {
        let len = text.chars().count() + 1;
        if idx > start && chars_in_chunk + len > max_chars {
            chunks.push(&texts[start..idx]);
            start = idx;
            chars_in_chunk = 0;
        }
        chars_in_chunk += len;
    }

    if start < texts.len() {
        chunks.push(&texts[start..]);
    }
    chunks
}

pub(super) fn parse_google_response(
    data: &Value,
    expected_len: usize,
) -> (Option<String>, Option<Vec<String>>) {
    let src = data.get(2).and_then(Value::as_str).map(str::to_owned);
    let Some(segments) = data.get(0).and_then(Value::as_array) else {
        return (src, None);
    };
    let full: String = segments
        .iter()
        .filter_map(|seg| seg.get(0).and_then(Value::as_str))
        .collect();

    if expected_len == 1 {
        return (src, Some(vec![full.trim().to_owned()]));
    }

    let mut parts: Vec<&str> = full.split('\n').collect();
    if parts.len() == expected_len + 1 && parts.last().is_some_and(|s| s.trim().is_empty()) {
        parts.pop();
    }
    if parts.len() == expected_len {
        let mapped = parts.into_iter().map(|p| p.trim().to_owned()).collect();
        (src, Some(mapped))
    } else {
        (src, None)
    }
}

fn send_google_chunk(
    agent: &ureq::Agent,
    chunk: &[String],
    source_lang: &str,
    target: &str,
) -> Option<(Option<String>, Option<Vec<String>>)> {
    let url = format!(
        "{TRANSLATE_API}?client=gtx&sl={}&tl={}&dt=t",
        urlencoding::encode(source_lang),
        urlencoding::encode(target),
    );
    let joined = chunk.join("\n");
    let body = format!("q={}", urlencoding::encode(&joined));
    let mut resp = agent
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
    Some(parse_google_response(&data, chunk.len()))
}

fn translate_chunk_resilient(
    agent: &ureq::Agent,
    chunk: &[String],
    source_lang: &str,
    target: &str,
    budget: &mut usize,
) -> Option<(Option<String>, Vec<String>)> {
    let (src, parsed) = send_google_chunk(agent, chunk, source_lang, target)?;
    if let Some(lines) = parsed {
        return Some((src, lines));
    }
    if chunk.len() <= 1 || *budget == 0 {
        return None;
    }
    // Bisect mismatched chunks to isolate any line Google merged or split.
    *budget -= 1;
    let mid = chunk.len() / 2;
    let (left_src, mut left) =
        translate_chunk_resilient(agent, &chunk[..mid], source_lang, target, budget)?;
    let (right_src, right) =
        translate_chunk_resilient(agent, &chunk[mid..], source_lang, target, budget)?;
    left.extend(right);
    Some((left_src.or(right_src), left))
}

pub(super) fn apply_translations(lines: &mut [Line], indices: &[usize], translated: Vec<String>) {
    for (idx, raw_tr) in indices.iter().zip(translated) {
        let line = &mut lines[*idx];
        let tr = raw_tr.trim();
        if !tr.is_empty() && !tr.eq_ignore_ascii_case(line.text.trim()) {
            line.translation = tr.to_owned();
        } else {
            line.translation.clear();
        }
    }
}

pub(super) fn collect_translatable_lines(lines: &[Line]) -> (Vec<usize>, Vec<String>) {
    let mut indices = Vec::new();
    let mut texts = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.text.trim();
        if !trimmed.is_empty() {
            indices.push(idx);
            texts.push(sanitize_line_for_transport(trimmed));
        }
    }
    (indices, texts)
}

pub(super) fn translate_lines_google(
    agent: &ureq::Agent,
    lines: &mut [Line],
    target: &str,
) -> Option<String> {
    let (indices, texts) = collect_translatable_lines(lines);
    if texts.is_empty() {
        return None;
    }

    let (source_lang, skip_same_lang) = detect_source_lang(&texts, target);
    if skip_same_lang {
        for line in lines.iter_mut() {
            line.translation.clear();
        }
        return Some(source_lang.to_owned());
    }

    let mut translated_all = Vec::with_capacity(texts.len());
    let mut detected_src: Option<String> = if source_lang == "auto" {
        None
    } else {
        Some(source_lang.to_owned())
    };
    let mut budget = MAX_SPLIT_BUDGET;

    for chunk in chunk_texts(&texts, MAX_CHUNK_CHARS) {
        let (src, translated) =
            translate_chunk_resilient(agent, chunk, source_lang, target, &mut budget)?;
        if src.as_deref() == Some(target) && source_lang == "auto" {
            for line in lines.iter_mut() {
                line.translation.clear();
            }
            return src;
        }
        if detected_src.is_none() {
            detected_src = src;
        }
        translated_all.extend(translated);
    }

    if translated_all.len() != indices.len() {
        return None;
    }
    apply_translations(lines, &indices, translated_all);
    detected_src.or_else(|| Some("auto".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn detects_mixed_script_source_languages() {
        let jp_mix = vec![
            "君の声が聞こえる".to_owned(),
            "Oh baby don't stop tonight".to_owned(),
        ];
        assert_eq!(detect_source_lang(&jp_mix, "en"), ("ja", false));
        assert_eq!(detect_source_lang(&jp_mix, "ja"), ("auto", false));

        let jp_only = vec!["夜に駆ける".to_owned(), "さよならだけだった".to_owned()];
        assert_eq!(detect_source_lang(&jp_only, "ja"), ("ja", true));

        let kr_mix = vec!["사랑해요 forever".to_owned(), "다시 만나자".to_owned()];
        assert_eq!(detect_source_lang(&kr_mix, "id"), ("ko", false));

        let zh = vec!["我们一起走过这段路程".to_owned()];
        assert_eq!(detect_source_lang(&zh, "en"), ("zh-CN", false));

        let en = vec!["Hello world".to_owned(), "Stay with me".to_owned()];
        assert_eq!(detect_source_lang(&en, "id"), ("auto", false));
    }

    #[test]
    fn parses_google_response_with_trailing_newline() {
        let payload = json!([[["Halo\n", "Hello\n"], ["Dunia\n", "World\n"]], null, "en"]);
        let (src, lines) = parse_google_response(&payload, 2);
        assert_eq!(src.as_deref(), Some("en"));
        assert_eq!(lines, Some(vec!["Halo".to_owned(), "Dunia".to_owned()]));
    }

    #[test]
    fn chunks_preserving_order() {
        let texts = vec!["12345".to_owned(), "67890".to_owned(), "abc".to_owned()];
        let chunks = chunk_texts(&texts, 10);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0], &texts[..1]);
        assert_eq!(chunks[1], &texts[1..]);
    }
}
