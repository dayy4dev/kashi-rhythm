//! Local lyrics reader for sidecar `.lrc` files and embedded audio tags.
//!
//! Reads sidecar `.lrc` files and embedded lyrics tags.
//! - Sidecar `.lrc` next to the audio file or inside a `Lyrics/` subfolder.
//! - Embedded tags in FLAC, OGG/Opus (Vorbis comments), MP4/M4A (`©lyr`),
//!   MP3 (ID3v2 `USLT`/`TXXX`), and APEv2 footers.
//! - Common lyrics directories (`foobar2000-v2/lyrics`, `foobar2000/lyrics`,
//!   `~/Music/Lyrics`, `~/Music/lyrics`, and optional player directories).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::lyrics::model::Line;
use crate::lyrics::parsing;

pub const AUDIO_EXTS: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "opus", "m4a", "mp4", "aac", "alac", "wav", "wv", "ape", "mpc",
    "wma", "aiff", "aif", "dsf", "tak",
];

pub const LYRIC_KEYS: &[&str] = &[
    "SYNCEDLYRICS",
    "LYRICS",
    "UNSYNCEDLYRICS",
    "UNSYNCED LYRICS",
    "SYNCED LYRICS",
    "LYRICS-ENG",
];

const MAX_TAG_BYTES: usize = 4_000_000;
const MAX_LRC_BYTES: usize = 1_000_000;
const MIN_LINES: usize = 3;

fn parse_lrc_if_valid(text: &str) -> Option<Vec<Line>> {
    if text.is_empty() || !text.contains('[') {
        return None;
    }
    let lines = parsing::parse_lrc(text);
    (lines.len() >= MIN_LINES).then_some(lines)
}

fn read_text(path: &Path) -> String {
    let Ok(file) = File::open(path) else {
        return String::new();
    };
    let mut raw = Vec::new();
    if file
        .take(MAX_LRC_BYTES as u64)
        .read_to_end(&mut raw)
        .is_err()
    {
        return String::new();
    }
    // Strip UTF-8 BOM if present.
    if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
        if let Ok(s) = std::str::from_utf8(&raw[3..]) {
            return s.to_owned();
        }
    } else if let Ok(s) = std::str::from_utf8(&raw) {
        return s.to_owned();
    }
    // Try UTF-16 LE / BE with BOM.
    if raw.starts_with(&[0xFF, 0xFE]) && raw.len() >= 4 {
        let u16s: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let text = String::from_utf16_lossy(&u16s);
        if text.matches('[').count() > 2 {
            return text;
        }
    } else if raw.starts_with(&[0xFE, 0xFF]) && raw.len() >= 4 {
        let u16s: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        let text = String::from_utf16_lossy(&u16s);
        if text.matches('[').count() > 2 {
            return text;
        }
    }
    // Windows-1252 / Latin-1 byte-preserving fallback.
    raw.into_iter().map(|b| b as char).collect()
}

fn read_u32_le(data: &[u8], pos: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(pos..pos + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

fn read_vorbis(data: &[u8], mut pos: usize) -> BTreeMap<String, String> {
    let mut tags = BTreeMap::new();
    let Some(vendor_len) = read_u32_le(data, pos) else {
        return tags;
    };
    pos = pos.saturating_add(4 + vendor_len as usize);
    let Some(count) = read_u32_le(data, pos) else {
        return tags;
    };
    pos = pos.saturating_add(4);
    for _ in 0..count.min(10_000) {
        let Some(size) = read_u32_le(data, pos) else {
            break;
        };
        pos = pos.saturating_add(4);
        let end = pos.saturating_add(size as usize);
        let Some(slice) = data.get(pos..end) else {
            break;
        };
        pos = end;
        let entry = String::from_utf8_lossy(slice);
        if let Some((k, v)) = entry.split_once('=') {
            tags.entry(k.to_ascii_uppercase())
                .or_insert_with(|| v.to_owned());
        }
    }
    tags
}

fn read_flac(f: &mut File) -> BTreeMap<String, String> {
    let mut tags = BTreeMap::new();
    if f.seek(SeekFrom::Start(4)).is_err() {
        return tags;
    }
    loop {
        let mut head = [0u8; 4];
        if f.read_exact(&mut head).is_err() {
            return tags;
        }
        let last = (head[0] & 0x80) != 0;
        let kind = head[0] & 0x7F;
        let size = ((head[1] as usize) << 16) | ((head[2] as usize) << 8) | (head[3] as usize);
        if kind == 4 && size <= MAX_TAG_BYTES {
            let mut buf = vec![0u8; size];
            if f.read_exact(&mut buf).is_err() {
                return tags;
            }
            for (k, v) in read_vorbis(&buf, 0) {
                tags.entry(k).or_insert(v);
            }
        } else if f.seek(SeekFrom::Current(size as i64)).is_err() {
            return tags;
        }
        if last {
            return tags;
        }
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn read_ogg(f: &mut File) -> BTreeMap<String, String> {
    let mut data = Vec::new();
    if f.take(MAX_TAG_BYTES as u64).read_to_end(&mut data).is_err() {
        return BTreeMap::new();
    }
    for magic in [b"\x03vorbis".as_slice(), b"OpusTags".as_slice()] {
        if let Some(at) = find_subslice(&data, magic) {
            return read_vorbis(&data, at + magic.len());
        }
    }
    BTreeMap::new()
}

fn decode_id3_text(enc: u8, raw: &[u8]) -> String {
    let decoded = match enc {
        0 => raw.iter().map(|&b| b as char).collect::<String>(),
        1 => {
            let (body, be) = if raw.starts_with(&[0xFE, 0xFF]) {
                (&raw[2..], true)
            } else if raw.starts_with(&[0xFF, 0xFE]) {
                (&raw[2..], false)
            } else {
                (raw, false)
            };
            let u16s: Vec<u16> = body
                .chunks_exact(2)
                .map(|c| {
                    if be {
                        u16::from_be_bytes([c[0], c[1]])
                    } else {
                        u16::from_le_bytes([c[0], c[1]])
                    }
                })
                .collect();
            String::from_utf16_lossy(&u16s)
        }
        2 => {
            let u16s: Vec<u16> = raw
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&u16s)
        }
        3 => String::from_utf8_lossy(raw).into_owned(),
        _ => return String::new(),
    };
    decoded.replace('\0', "\n").trim().to_owned()
}

fn split_id3_null(enc: u8, raw: &[u8]) -> (&[u8], &[u8]) {
    if enc == 1 || enc == 2 {
        let mut i = 0;
        while i + 1 < raw.len() {
            if raw[i] == 0 && raw[i + 1] == 0 {
                return (&raw[..i], &raw[i + 2..]);
            }
            i += 2;
        }
        (raw, &[])
    } else if let Some(at) = raw.iter().position(|&b| b == 0) {
        (&raw[..at], &raw[at + 1..])
    } else {
        (raw, &[])
    }
}

fn read_id3(f: &mut File) -> BTreeMap<String, String> {
    let mut head = [0u8; 10];
    if f.read_exact(&mut head).is_err() || &head[..3] != b"ID3" {
        return BTreeMap::new();
    }
    let major = head[3];
    let mut size: usize = 0;
    for &b in &head[6..10] {
        size = (size << 7) | ((b & 0x7F) as usize);
    }
    let read_len = size.min(MAX_TAG_BYTES);
    let mut data = vec![0u8; read_len];
    if f.read_exact(&mut data).is_err() {
        return BTreeMap::new();
    }
    let mut tags = BTreeMap::new();
    let mut pos = 0;
    while pos + 10 <= data.len() {
        let frame = &data[pos..pos + 4];
        if frame.iter().all(|&b| b == 0) {
            break;
        }
        let raw_size = &data[pos + 4..pos + 8];
        let n = if major >= 4 {
            raw_size
                .iter()
                .fold(0usize, |acc, &b| (acc << 7) | ((b & 0x7F) as usize))
        } else {
            u32::from_be_bytes([raw_size[0], raw_size[1], raw_size[2], raw_size[3]]) as usize
        };
        let body_start = pos + 10;
        let Some(body) = data.get(body_start..body_start.saturating_add(n)) else {
            break;
        };
        pos = body_start.saturating_add(n);
        if body.is_empty() {
            continue;
        }
        let enc = body[0];
        match frame {
            b"TIT2" => {
                tags.entry("TITLE".to_owned())
                    .or_insert_with(|| decode_id3_text(enc, &body[1..]));
            }
            b"TPE1" => {
                tags.entry("ARTIST".to_owned())
                    .or_insert_with(|| decode_id3_text(enc, &body[1..]));
            }
            b"USLT" if body.len() > 4 => {
                let (_, text) = split_id3_null(enc, &body[4..]);
                tags.entry("LYRICS".to_owned())
                    .or_insert_with(|| decode_id3_text(enc, text));
            }
            b"TXXX" => {
                let (desc, text) = split_id3_null(enc, &body[1..]);
                let key = decode_id3_text(enc, desc).to_ascii_uppercase();
                if LYRIC_KEYS.contains(&key.as_str()) {
                    tags.entry(key)
                        .or_insert_with(|| decode_id3_text(enc, text));
                }
            }
            _ => {}
        }
    }
    tags
}

fn mp4_atoms(f: &mut File, end: u64) -> Vec<([u8; 4], u64, u64)> {
    let mut out = Vec::new();
    while let Ok(start) = f.stream_position() {
        if start + 8 > end {
            break;
        }
        let mut head = [0u8; 8];
        if f.read_exact(&mut head).is_err() {
            break;
        }
        let mut size = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64;
        let kind = [head[4], head[5], head[6], head[7]];
        if size == 1 {
            let mut ext = [0u8; 8];
            if f.read_exact(&mut ext).is_err() {
                break;
            }
            size = u64::from_be_bytes(ext);
        } else if size == 0 {
            size = end.saturating_sub(start);
        }
        if size < 8 {
            break;
        }
        let finish = start.saturating_add(size);
        out.push((kind, start, finish));
        if f.seek(SeekFrom::Start(finish)).is_err() {
            break;
        }
    }
    out
}

fn walk_mp4(f: &mut File, stop: u64, depth: &[&[u8; 4]], tags: &mut BTreeMap<String, String>) {
    let in_ilst = depth == [b"moov", b"udta", b"meta", b"ilst"];
    for (kind, start, finish) in mp4_atoms(f, stop) {
        if in_ilst {
            let key = match &kind {
                b"\xa9lyr" => Some("LYRICS"),
                b"\xa9nam" => Some("TITLE"),
                b"\xa9ART" => Some("ARTIST"),
                _ => None,
            };
            if let Some(key) = key
                && f.seek(SeekFrom::Start(start + 8)).is_ok()
            {
                for (sub, s0, s1) in mp4_atoms(f, finish) {
                    if &sub == b"data"
                        && s1.saturating_sub(s0) <= MAX_TAG_BYTES as u64
                        && s1 > s0 + 16
                    {
                        let len = (s1 - s0 - 16) as usize;
                        if f.seek(SeekFrom::Start(s0 + 16)).is_ok() {
                            let mut buf = vec![0u8; len];
                            if f.read_exact(&mut buf).is_ok() {
                                tags.entry(key.to_owned())
                                    .or_insert_with(|| String::from_utf8_lossy(&buf).into_owned());
                            }
                        }
                    }
                }
            }
            continue;
        }
        if matches!(&kind, b"moov" | b"udta" | b"meta" | b"ilst") {
            let header_skip = if &kind == b"meta" { 12 } else { 8 };
            if f.seek(SeekFrom::Start(start + header_skip)).is_ok() {
                let mut next_depth = depth.to_vec();
                next_depth.push(&kind);
                walk_mp4(f, finish, &next_depth, tags);
            }
        }
    }
}

fn read_mp4(f: &mut File) -> BTreeMap<String, String> {
    let Ok(end) = f.seek(SeekFrom::End(0)) else {
        return BTreeMap::new();
    };
    if f.seek(SeekFrom::Start(0)).is_err() {
        return BTreeMap::new();
    }
    let mut tags = BTreeMap::new();
    walk_mp4(f, end, &[], &mut tags);
    tags
}

fn read_ape(f: &mut File) -> BTreeMap<String, String> {
    let mut tags = BTreeMap::new();
    let Ok(file_len) = f.seek(SeekFrom::End(0)) else {
        return tags;
    };
    let tail_len = file_len.min(160);
    if f.seek(SeekFrom::End(-(tail_len as i64))).is_err() {
        return tags;
    }
    let mut tail = vec![0u8; tail_len as usize];
    if f.read_exact(&mut tail).is_err() {
        return tags;
    }
    let Some(at) = tail.windows(8).rposition(|w| w == b"APETAGEX") else {
        return tags;
    };
    if tail.len() - at < 32 {
        return tags;
    }
    let (Some(size), Some(count)) = (read_u32_le(&tail, at + 12), read_u32_le(&tail, at + 16))
    else {
        return tags;
    };
    let size = size as usize;
    if size <= 32 || size > MAX_TAG_BYTES {
        return tags;
    }
    let offset = (tail.len() - at) as i64 + size as i64 - 32;
    if offset as u64 > file_len || f.seek(SeekFrom::End(-offset)).is_err() {
        return tags;
    }
    let mut data = vec![0u8; size - 32];
    if f.read_exact(&mut data).is_err() {
        return tags;
    }
    let mut pos = 0;
    for _ in 0..count.min(10_000) {
        let Some(n) = read_u32_le(&data, pos) else {
            break;
        };
        pos = pos.saturating_add(8);
        let Some(rel_end) = data.get(pos..).and_then(|s| s.iter().position(|&b| b == 0)) else {
            break;
        };
        let key_end = pos + rel_end;
        let key = data[pos..key_end]
            .iter()
            .map(|&b| (b as char).to_ascii_uppercase())
            .collect::<String>();
        let val_start = key_end + 1;
        let val_end = val_start.saturating_add(n as usize);
        let Some(val) = data.get(val_start..val_end) else {
            break;
        };
        pos = val_end;
        tags.entry(key)
            .or_insert_with(|| String::from_utf8_lossy(val).into_owned());
    }
    tags
}

pub fn read_tags(path: &Path) -> BTreeMap<String, String> {
    let Ok(mut f) = File::open(path) else {
        return BTreeMap::new();
    };
    let mut magic = [0u8; 12];
    let n = f.read(&mut magic).unwrap_or(0);
    if f.seek(SeekFrom::Start(0)).is_err() {
        return BTreeMap::new();
    }
    let mut tags = if n >= 4 && &magic[..4] == b"fLaC" {
        read_flac(&mut f)
    } else if n >= 4 && &magic[..4] == b"OggS" {
        read_ogg(&mut f)
    } else if n >= 8 && &magic[4..8] == b"ftyp" {
        read_mp4(&mut f)
    } else if n >= 3 && &magic[..3] == b"ID3" {
        read_id3(&mut f)
    } else {
        BTreeMap::new()
    };
    if !LYRIC_KEYS.iter().any(|k| tags.contains_key(*k)) {
        for (k, v) in read_ape(&mut f) {
            tags.entry(k).or_insert(v);
        }
    }
    tags
}

fn same_simplified(a: &str, b: &str) -> bool {
    let sa = parsing::simplify(a);
    !sa.is_empty() && sa == parsing::simplify(b)
}

fn title_fits(path: &Path, tags: &BTreeMap<String, String>, title: &str) -> bool {
    if let Some(tag_title) = tags.get("TITLE").filter(|s| !s.is_empty()) {
        return same_simplified(tag_title, title)
            || same_simplified(
                &parsing::clean_title(tag_title),
                &parsing::clean_title(title),
            );
    }
    let want = parsing::simplify(&parsing::clean_title(title));
    if want.is_empty() {
        return false;
    }
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    parsing::simplify(stem).contains(&want)
}

pub fn from_audio(path: &Path) -> Option<Vec<Line>> {
    let sidecar_same = path.with_extension("lrc");
    let stem = path.file_stem()?;
    let sidecar_sub = path.parent().map(|p| {
        p.join("Lyrics")
            .join(format!("{}.lrc", stem.to_string_lossy()))
    });
    for candidate in [Some(sidecar_same), sidecar_sub].into_iter().flatten() {
        if candidate.is_file()
            && let Some(lines) = parse_lrc_if_valid(&read_text(&candidate))
        {
            return Some(lines);
        }
    }
    let tags = read_tags(path);
    for key in LYRIC_KEYS {
        if let Some(val) = tags.get(*key)
            && let Some(lines) = parse_lrc_if_valid(val)
        {
            return Some(lines);
        }
    }
    None
}

pub fn pick_audio(paths: &[PathBuf], title: &str) -> Vec<PathBuf> {
    let mut seen = BTreeSet::new();
    let audio: Vec<PathBuf> = paths
        .iter()
        .filter(|p| seen.insert((*p).clone()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| AUDIO_EXTS.contains(&e.to_ascii_lowercase().as_str()))
                .unwrap_or(false)
        })
        .cloned()
        .collect();
    let fitting: Vec<PathBuf> = audio
        .iter()
        .filter(|p| title_fits(p, &read_tags(p), title))
        .cloned()
        .collect();
    if !fitting.is_empty() {
        return fitting;
    }
    if audio.len() == 1 { audio } else { Vec::new() }
}

pub fn lyric_dirs(player_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut raw = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        let base = PathBuf::from(appdata);
        raw.push(base.join("foobar2000-v2").join("lyrics"));
        raw.push(base.join("foobar2000").join("lyrics"));
    }
    for d in player_dirs {
        raw.push(d.join("profile").join("lyrics"));
        raw.push(d.join("lyrics"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let base = PathBuf::from(home);
        raw.push(base.join("Music").join("Lyrics"));
        raw.push(base.join("Music").join("lyrics"));
    }
    let mut seen = BTreeSet::new();
    raw.into_iter()
        .filter(|d| seen.insert(d.clone()) && d.is_dir())
        .collect()
}

pub fn from_dirs(title: &str, artist: &str, dirs: &[PathBuf]) -> Option<Vec<Line>> {
    let a = parsing::simplify(artist);
    let mut wanted = BTreeSet::new();
    for t in [
        parsing::simplify(&parsing::clean_title(title)),
        parsing::simplify(title),
    ] {
        if !t.is_empty() {
            wanted.insert(format!("{a} {t}").trim().to_owned());
            wanted.insert(t.clone());
            wanted.insert(format!("{t} {a}").trim().to_owned());
        }
    }
    if wanted.is_empty() {
        return None;
    }
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_lrc = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("lrc"))
                .unwrap_or(false);
            if !is_lrc {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if wanted.contains(&parsing::simplify(stem))
                && let Some(lines) = parse_lrc_if_valid(&read_text(&path))
            {
                return Some(lines);
            }
        }
    }
    None
}

pub fn find(
    title: &str,
    artist: &str,
    paths: &[PathBuf],
    player_dirs: &[PathBuf],
) -> Option<Vec<Line>> {
    for path in pick_audio(paths, title) {
        if let Some(lines) = from_audio(&path) {
            return Some(lines);
        }
    }
    from_dirs(title, artist, &lyric_dirs(player_dirs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kr_local_test_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[test]
    fn reads_sidecar_lrc_and_directory_match() {
        let dir = temp_dir("sidecar");
        let lrc_content = "[00:01.00]First line\n[00:03.00]Second line\n[00:05.00]Third line\n";
        let audio = dir.join("My Song.flac");
        let lrc = dir.join("My Song.lrc");
        fs::write(&audio, b"fLaC").expect("write audio");
        fs::write(&lrc, lrc_content).expect("write lrc");

        let lines = from_audio(&audio).expect("sidecar lines");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "First line");

        let by_dir =
            from_dirs("My Song", "Some Artist", std::slice::from_ref(&dir)).expect("dir match");
        assert_eq!(by_dir.len(), 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_embedded_vorbis_comment_in_flac() {
        let mut comment = Vec::new();
        let vendor = b"test";
        comment.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
        comment.extend_from_slice(vendor);
        let entries = [
            "TITLE=Embedded Song",
            "LYRICS=[00:01.00]Line A\n[00:02.00]Line B\n[00:03.00]Line C",
        ];
        comment.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for entry in entries {
            let bytes = entry.as_bytes();
            comment.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            comment.extend_from_slice(bytes);
        }

        let mut flac = Vec::new();
        flac.extend_from_slice(b"fLaC");
        let len = comment.len();
        flac.push(0x84); // last=1, kind=4 (VORBIS_COMMENT)
        flac.push(((len >> 16) & 0xFF) as u8);
        flac.push(((len >> 8) & 0xFF) as u8);
        flac.push((len & 0xFF) as u8);
        flac.extend_from_slice(&comment);

        let dir = temp_dir("flac");
        let path = dir.join("track.flac");
        fs::write(&path, flac).expect("write flac");

        let lines = from_audio(&path).expect("embedded flac lyrics");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1].text, "Line B");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_embedded_id3v2_uslt_frame() {
        let mut frame_body = Vec::new();
        frame_body.push(3); // UTF-8
        frame_body.extend_from_slice(b"eng");
        frame_body.push(0); // empty description
        frame_body.extend_from_slice(b"[00:01.00]One\n[00:02.00]Two\n[00:03.00]Three");

        let mut frame = Vec::new();
        frame.extend_from_slice(b"USLT");
        frame.extend_from_slice(&(frame_body.len() as u32).to_be_bytes());
        frame.extend_from_slice(&[0, 0]);
        frame.extend_from_slice(&frame_body);

        let mut mp3 = Vec::new();
        mp3.extend_from_slice(b"ID3\x03\x00\x00");
        let size = frame.len();
        mp3.push(((size >> 21) & 0x7F) as u8);
        mp3.push(((size >> 14) & 0x7F) as u8);
        mp3.push(((size >> 7) & 0x7F) as u8);
        mp3.push((size & 0x7F) as u8);
        mp3.extend_from_slice(&frame);

        let dir = temp_dir("mp3");
        let path = dir.join("track.mp3");
        fs::write(&path, mp3).expect("write mp3");

        let lines = from_audio(&path).expect("embedded id3 lyrics");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[2].text, "Three");
        let _ = fs::remove_dir_all(&dir);
    }
}
