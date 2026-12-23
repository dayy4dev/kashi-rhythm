//! Song-level lyric analysis and chorus/title detection.

use std::collections::{HashMap, HashSet};

use crate::lyrics::model::{Line, WordMeta};
use crate::lyrics::parsing::{candidates, simplify};

const COMMON_WORDS: &[&str] = &[
    "avec", "dans", "pour", "plus", "mais", "comme", "tout", "tous", "toute", "cette", "elle",
    "elles", "nous", "vous", "leur", "leurs", "sans", "sous", "quand", "alors", "aussi", "encore",
    "jamais", "toujours", "etre", "avoir", "fait", "faire", "suis", "sont", "etait", "veux",
    "peux", "vais", "that", "this", "with", "from", "your", "what", "when", "where", "have",
    "just", "like", "dont", "cant", "youre", "they", "them", "then", "than", "there", "here",
    "were", "been", "will", "would", "could", "should", "about", "into", "over", "some", "know",
    "want", "gonna", "wanna", "yeah",
];

pub fn is_common_word(key: &str) -> bool {
    COMMON_WORDS.contains(&key)
}

pub fn word_key(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for ch in word.chars().flat_map(char::to_lowercase) {
        let mapped = match ch {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c if c.is_ascii_alphanumeric() => c,
            _ => continue,
        };
        out.push(mapped);
    }
    out
}

/// Computes per-word held-note intensity relative to the track's median per-char rate.
pub fn compute_word_meta(lines: &mut [Line]) {
    let mut per_char = Vec::new();
    for line in lines.iter() {
        let Some(ref chars) = line.chars else {
            continue;
        };
        let mut c = 0usize;
        for w in line.text.split_whitespace() {
            let wlen = w.chars().count();
            if wlen >= 2 && c + wlen <= chars.len() {
                let d = chars[c + wlen - 1].end - chars[c].start;
                if d > 0.0 {
                    per_char.push(d / wlen as f64);
                }
            }
            c += wlen + 1;
        }
    }
    let base = if per_char.is_empty() {
        0.07
    } else {
        per_char.sort_by(f64::total_cmp);
        let mid = per_char.len() / 2;
        if per_char.len().is_multiple_of(2) {
            (per_char[mid - 1] + per_char[mid]) * 0.5
        } else {
            per_char[mid]
        }
    };

    for line in lines.iter_mut() {
        line.word_meta.clear();
        let Some(ref chars) = line.chars else {
            continue;
        };
        let mut c = 0usize;
        for w in line.text.split_whitespace() {
            let wlen = w.chars().count();
            if wlen > 0 && c + wlen <= chars.len() {
                let start = chars[c].start;
                let end = chars[c + wlen - 1].end;
                let d = end - start;
                let ratio = d / (wlen as f64 * base + 0.12);
                let intensity = if d >= 0.45 {
                    ((ratio - 2.0) / 2.5).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                line.word_meta.push((
                    c,
                    WordMeta {
                        start,
                        end,
                        intensity,
                    },
                ));
            }
            c += wlen + 1;
        }
    }
}

/// Marks repeated lyric lines as chorus segments.
pub fn mark_chorus(lines: &mut [Line]) {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in lines.iter() {
        let key = simplify(&line.text);
        if key.chars().count() >= 6 {
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    let non_empty: Vec<&Line> = lines.iter().filter(|l| !l.text.is_empty()).collect();
    let rep = non_empty
        .iter()
        .filter(|l| counts.get(&simplify(&l.text)).copied().unwrap_or(0) >= 2)
        .count();
    let need = if !non_empty.is_empty() && (rep as f64 / non_empty.len() as f64) > 0.6 {
        3
    } else {
        2
    };
    for line in lines.iter_mut() {
        let key = simplify(&line.text);
        line.chorus = counts.get(&key).copied().unwrap_or(0) >= need;
    }
}

/// Counts in how many distinct lines each normalized word key appears.
pub fn count_word_lines(lines: &[Line]) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for line in lines {
        let uniq: HashSet<String> = line
            .text
            .split_whitespace()
            .map(word_key)
            .filter(|k| !k.is_empty())
            .collect();
        for key in uniq {
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    counts
}

/// Tags occurrences of the track title in lyric lines for hero scoring and title drops.
pub fn mark_title_lines(lines: &mut [Line], title: &str, artist: &str, cooldown_secs: f64) {
    let mut wanted: Vec<Vec<String>> = Vec::new();
    for (t, _) in candidates(title, artist) {
        let w: Vec<String> = simplify(&t).split_whitespace().map(str::to_owned).collect();
        if !w.is_empty() && !wanted.contains(&w) {
            wanted.push(w);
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
            if n > 7 || (n == 1 && tw[0].chars().count() < 4) {
                continue;
            }
            if n <= words.len() {
                for i in 0..=(words.len() - n) {
                    if &words[i..i + n] == tw.as_slice() {
                        line.title_span = Some((i, n));
                        break;
                    }
                }
            }
            if line.title_span.is_some() {
                break;
            }
        }
        if line.title_span.is_some() && line.time_secs - last >= cooldown_secs {
            line.title_drop = true;
            last = line.time_secs;
        }
    }
}

/// Runs the post-load lyric analysis pipeline.
pub fn prepare_lines(lines: &mut Vec<Line>, title: &str, artist: &str) -> HashMap<String, usize> {
    if let Some(first) = lines.first()
        && first.time_secs > 0.5
    {
        lines.insert(0, Line::new(0.0, ""));
    }
    compute_word_meta(lines);
    mark_chorus(lines);
    mark_title_lines(lines, title, artist, 20.0);
    count_word_lines(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::model::CharTiming;

    #[test]
    fn marks_chorus_and_title_drop() {
        let mut lines = vec![
            Line::new(1.0, "Verse one line here"),
            Line::new(4.0, "Golden Sky tonight"),
            Line::new(8.0, "Verse two line here"),
            Line::new(30.0, "Golden Sky tonight"),
        ];
        mark_chorus(&mut lines);
        assert!(!lines[0].chorus);
        assert!(lines[1].chorus);
        assert!(lines[3].chorus);

        mark_title_lines(&mut lines, "Golden Sky", "Artist", 20.0);
        assert_eq!(lines[1].title_span, Some((0, 2)));
        assert!(lines[1].title_drop);
        assert!(lines[3].title_drop);
    }

    #[test]
    fn computes_held_word_intensity() {
        let mut normal = Line::new(0.0, "hello");
        normal.chars = Some(
            (0..5)
                .map(|i| CharTiming {
                    start: i as f64 * 0.07,
                    end: (i + 1) as f64 * 0.07,
                })
                .collect(),
        );
        let mut normal2 = Line::new(0.5, "world");
        normal2.chars = Some(
            (0..5)
                .map(|i| CharTiming {
                    start: 0.5 + i as f64 * 0.07,
                    end: 0.5 + (i + 1) as f64 * 0.07,
                })
                .collect(),
        );
        let mut held = Line::new(1.0, "go");
        held.chars = Some(vec![
            CharTiming {
                start: 1.0,
                end: 1.6,
            },
            CharTiming {
                start: 1.6,
                end: 2.4,
            },
        ]);
        let mut lines = vec![normal, normal2, held];
        compute_word_meta(&mut lines);
        let meta = lines[2].word_meta_at(0).expect("meta");
        assert!(meta.intensity > 0.5, "got {}", meta.intensity);
    }
}
