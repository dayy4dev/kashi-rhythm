//! Core lyric line representation.

/// Per-character start and end timestamps in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CharTiming {
    pub start: f64,
    pub end: f64,
}

/// Held-word timing metadata computed from per-character timings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WordMeta {
    pub start: f64,
    pub end: f64,
    /// Normalized held-note intensity in `0.0..=1.0`.
    pub intensity: f32,
}

/// Contextual under-ruby romaji span indexed by byte offsets into `Line::text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomajiSpan {
    pub byte_start: usize,
    pub byte_end: usize,
    pub reading: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub time_secs: f64,
    pub text: String,
    pub singer: String,
    pub chars: Option<Vec<CharTiming>>,
    pub end_secs: Option<f64>,
    pub adlib: String,
    pub adlib_time_secs: Option<f64>,
    pub adlib_romaji: String,
    pub translation: String,
    pub romaji: String,
    pub romaji_spans: Vec<RomajiSpan>,
    /// Held-word metadata keyed by word char start index (in `Line::text.chars()`).
    pub word_meta: Vec<(usize, WordMeta)>,
    pub title_span: Option<(usize, usize)>,
    pub title_drop: bool,
    pub chorus: bool,
}

impl Line {
    pub fn new(time_secs: f64, text: impl Into<String>) -> Self {
        Self {
            time_secs,
            text: text.into(),
            singer: String::new(),
            chars: None,
            end_secs: None,
            adlib: String::new(),
            adlib_time_secs: None,
            adlib_romaji: String::new(),
            translation: String::new(),
            romaji: String::new(),
            romaji_spans: Vec::new(),
            word_meta: Vec::new(),
            title_span: None,
            title_drop: false,
            chorus: false,
        }
    }

    pub fn word_meta_at(&self, char_start: usize) -> Option<WordMeta> {
        self.word_meta
            .iter()
            .find(|(c, _)| *c == char_start)
            .map(|(_, m)| *m)
    }

    // Clamp inflated trailing punctuation/char durations from upstream providers
    // that stretch the last token across an instrumental break.
    pub fn sanitize_tail(&mut self) {
        let Some(chars) = self.chars.as_mut() else {
            return;
        };
        if chars.is_empty() {
            return;
        }
        let text_chars: Vec<char> = self.text.chars().collect();
        if text_chars.len() != chars.len() {
            return;
        }
        let mut last_idx = chars.len() - 1;
        while last_idx > 0 {
            let ct = chars[last_idx];
            let ch = text_chars[last_idx];
            let dur = ct.end - ct.start;
            let is_punct_tail = !ch.is_alphanumeric() && dur > 1.5;
            let is_absurd_tail = dur > 6.0;
            if is_punct_tail {
                let prev_end = chars[last_idx - 1].end;
                chars[last_idx] = CharTiming {
                    start: prev_end,
                    end: prev_end,
                };
                last_idx -= 1;
            } else if is_absurd_tail {
                chars[last_idx].end = ct.start + 3.0;
                break;
            } else {
                break;
            }
        }
        if let (Some(new_end), Some(cur_end)) = (chars.last().map(|c| c.end), self.end_secs)
            && new_end < cur_end
        {
            self.end_secs = Some(new_end);
        }
    }
}

/// Collapses runs of whitespace into single spaces.
pub fn normalize_text(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Builds a word-synced `Line` from `(start_secs, duration_secs, text)` segments.
pub fn build_line(segments: &[(f64, f64, String)]) -> Option<Line> {
    let mut text = String::new();
    let mut times: Vec<CharTiming> = Vec::new();
    let mut pending_space = false;

    for (start, dur, seg_text) in segments {
        let visible_count = seg_text
            .chars()
            .filter(|c| !c.is_whitespace())
            .count()
            .max(1);
        let mut k = 0usize;
        for ch in seg_text.chars() {
            if ch.is_whitespace() {
                pending_space = !text.is_empty();
                continue;
            }
            if pending_space {
                let t = start + dur * (k as f64) / (visible_count as f64);
                text.push(' ');
                times.push(CharTiming { start: t, end: t });
                pending_space = false;
            }
            let c_start = start + dur * (k as f64) / (visible_count as f64);
            let c_end = start + dur * ((k + 1) as f64) / (visible_count as f64);
            text.push(ch);
            times.push(CharTiming {
                start: c_start,
                end: c_end,
            });
            k += 1;
        }
    }

    if text.is_empty() {
        return None;
    }
    let first = segments.first()?;
    let last = segments.last()?;
    let mut line = Line::new(first.0, text);
    line.chars = Some(times);
    line.end_secs = Some(last.0 + last.1);
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_line_expands_char_timings_and_spaces() {
        let segs = vec![(1.0, 0.5, "Hi ".to_owned()), (1.5, 1.0, "you".to_owned())];
        let line = build_line(&segs).expect("valid line");
        assert_eq!(line.text, "Hi you");
        let chars = line.chars.expect("char timings");
        assert_eq!(chars.len(), line.text.chars().count());
        assert!((line.time_secs - 1.0).abs() < 0.001);
        assert!((line.end_secs.unwrap() - 2.5).abs() < 0.001);
    }

    #[test]
    fn sanitize_tail_clamps_stretched_punctuation() {
        let mut line = Line::new(153.23, "cage?");
        line.chars = Some(vec![
            CharTiming {
                start: 155.48,
                end: 155.915,
            },
            CharTiming {
                start: 155.915,
                end: 156.35,
            },
            CharTiming {
                start: 156.35,
                end: 156.785,
            },
            CharTiming {
                start: 156.785,
                end: 157.22,
            },
            CharTiming {
                start: 157.22,
                end: 195.95,
            },
        ]);
        line.end_secs = Some(195.95);
        line.sanitize_tail();
        assert!((line.end_secs.unwrap() - 157.22).abs() < 0.001);
    }
}
