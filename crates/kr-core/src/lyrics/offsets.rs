//! Per-track timing offset overrides stored in `track_offsets.json`.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::write_atomic;
use crate::lyrics::cache::cache_hash;

pub const TRACK_OFFSETS_FILE: &str = "track_offsets.json";
pub const MIN_TRACK_OFFSET_SECS: f32 = -15.0;
pub const MAX_TRACK_OFFSET_SECS: f32 = 15.0;
const ZERO_EPSILON: f32 = 0.001;

pub fn track_offsets_path(data_dir: &Path) -> PathBuf {
    data_dir.join(TRACK_OFFSETS_FILE)
}

pub fn load_track_offsets(data_dir: &Path) -> BTreeMap<String, f32> {
    let Ok(text) = fs::read_to_string(track_offsets_path(data_dir)) else {
        return BTreeMap::new();
    };
    serde_json::from_str::<BTreeMap<String, f32>>(&text).unwrap_or_default()
}

pub fn save_track_offsets(data_dir: &Path, offsets: &BTreeMap<String, f32>) -> io::Result<()> {
    let json = serde_json::to_vec_pretty(offsets)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    write_atomic(&track_offsets_path(data_dir), &json)
}

pub fn get_track_offset(data_dir: &Path, title: &str, artist: &str) -> f32 {
    if title.trim().is_empty() {
        return 0.0;
    }
    let key = cache_hash(title, artist);
    load_track_offsets(data_dir)
        .get(&key)
        .copied()
        .unwrap_or(0.0)
        .clamp(MIN_TRACK_OFFSET_SECS, MAX_TRACK_OFFSET_SECS)
}

pub fn set_track_offset(
    data_dir: &Path,
    title: &str,
    artist: &str,
    offset_secs: f32,
) -> io::Result<()> {
    if title.trim().is_empty() {
        return Ok(());
    }
    let mut map = load_track_offsets(data_dir);
    let key = cache_hash(title, artist);
    let clamped = if offset_secs.is_finite() {
        offset_secs.clamp(MIN_TRACK_OFFSET_SECS, MAX_TRACK_OFFSET_SECS)
    } else {
        0.0
    };
    if clamped.abs() < ZERO_EPSILON {
        map.remove(&key);
    } else {
        let rounded = (clamped * 100.0).round() / 100.0;
        map.insert(key, rounded);
    }
    save_track_offsets(data_dir, &map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_clamps_and_clears_zero_offset() {
        let dir = std::env::temp_dir().join(format!("kr-offsets-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(get_track_offset(&dir, "Song", "Artist"), 0.0);

        set_track_offset(&dir, "Song", "Artist", 1.25).expect("save offset");
        assert!((get_track_offset(&dir, "Song", "Artist") - 1.25).abs() < 0.001);
        assert!((get_track_offset(&dir, "song", "artist") - 1.25).abs() < 0.001);

        set_track_offset(&dir, "Song", "Artist", 99.0).expect("clamp high");
        assert_eq!(
            get_track_offset(&dir, "Song", "Artist"),
            MAX_TRACK_OFFSET_SECS
        );

        set_track_offset(&dir, "Song", "Artist", 0.0).expect("clear zero");
        assert_eq!(get_track_offset(&dir, "Song", "Artist"), 0.0);
        assert!(load_track_offsets(&dir).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
