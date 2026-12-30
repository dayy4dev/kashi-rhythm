use crate::lyrics::model::Line;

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
