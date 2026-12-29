//! File IPC between the `--settings` child process and the overlay daemon.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::config::write_atomic;

pub const PREVIEW_SIGNAL_FILE: &str = "ipc-preview.stamp";
pub const OVERLAY_STATE_FILE: &str = "ipc-overlay.state";
pub const RELOAD_SIGNAL_FILE: &str = "ipc-reload.stamp";
pub const DISCORD_STATE_FILE: &str = "ipc-discord.state";
pub const HOTKEY_CONFLICTS_FILE: &str = "ipc-hotkeys.state";
pub const TRACK_SYNC_FILE: &str = "ipc-track-sync.json";
pub const SETTINGS_TAB_FILE: &str = "ipc-settings-tab.state";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackSyncInfo {
    pub title: String,
    pub artist: String,
    pub source: String,
    pub lyrics_duration_secs: f64,
    pub lines: Vec<(f64, String)>,
}

pub fn default_data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("KR_DATA_DIR")
        && !custom.is_empty()
    {
        return PathBuf::from(custom);
    }
    #[cfg(windows)]
    if let Ok(appdata) = std::env::var("APPDATA")
        && !appdata.is_empty()
    {
        return PathBuf::from(appdata).join("KashiRhythm");
    }
    #[cfg(not(windows))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
            && !xdg.is_empty()
        {
            return PathBuf::from(xdg).join("KashiRhythm");
        }
        if let Ok(home) = std::env::var("HOME")
            && !home.is_empty()
        {
            return PathBuf::from(home).join(".config").join("KashiRhythm");
        }
    }
    PathBuf::from(".")
}

pub fn preview_signal_path(data_dir: &Path) -> PathBuf {
    data_dir.join(PREVIEW_SIGNAL_FILE)
}

pub fn send_preview_signal(data_dir: &Path) -> io::Result<()> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    write_atomic(&preview_signal_path(data_dir), stamp.to_string().as_bytes())
}

pub fn read_preview_signal(data_dir: &Path) -> Option<String> {
    fs::read_to_string(preview_signal_path(data_dir))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

pub fn overlay_state_path(data_dir: &Path) -> PathBuf {
    data_dir.join(OVERLAY_STATE_FILE)
}

pub fn send_overlay_enabled(data_dir: &Path, enabled: bool) -> io::Result<()> {
    write_atomic(
        &overlay_state_path(data_dir),
        if enabled { b"1" } else { b"0" },
    )
}

pub fn read_overlay_enabled(data_dir: &Path) -> Option<bool> {
    match fs::read_to_string(overlay_state_path(data_dir))
        .ok()?
        .trim()
    {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

pub fn reload_signal_path(data_dir: &Path) -> PathBuf {
    data_dir.join(RELOAD_SIGNAL_FILE)
}

pub fn send_reload_signal(data_dir: &Path) -> io::Result<()> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    write_atomic(&reload_signal_path(data_dir), stamp.to_string().as_bytes())
}

pub fn read_reload_signal(data_dir: &Path) -> Option<String> {
    fs::read_to_string(reload_signal_path(data_dir))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

pub fn discord_state_path(data_dir: &Path) -> PathBuf {
    data_dir.join(DISCORD_STATE_FILE)
}

pub fn write_discord_state(data_dir: &Path, state: &str) -> io::Result<()> {
    write_atomic(&discord_state_path(data_dir), state.as_bytes())
}

pub fn read_discord_state(data_dir: &Path) -> Option<String> {
    fs::read_to_string(discord_state_path(data_dir))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

pub fn hotkey_conflicts_path(data_dir: &Path) -> PathBuf {
    data_dir.join(HOTKEY_CONFLICTS_FILE)
}

pub fn write_hotkey_conflicts(data_dir: &Path, ids: &[String]) -> io::Result<()> {
    let bytes =
        serde_json::to_vec(ids).map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    write_atomic(&hotkey_conflicts_path(data_dir), &bytes)
}

pub fn read_hotkey_conflicts(data_dir: &Path) -> Vec<String> {
    fs::read_to_string(hotkey_conflicts_path(data_dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn track_sync_path(data_dir: &Path) -> PathBuf {
    data_dir.join(TRACK_SYNC_FILE)
}

pub fn write_track_sync(data_dir: &Path, info: &TrackSyncInfo) -> io::Result<()> {
    let bytes =
        serde_json::to_vec(info).map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    write_atomic(&track_sync_path(data_dir), &bytes)
}

pub fn read_track_sync(data_dir: &Path) -> Option<TrackSyncInfo> {
    let text = fs::read_to_string(track_sync_path(data_dir)).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn settings_tab_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SETTINGS_TAB_FILE)
}

pub fn send_settings_tab(data_dir: &Path, tab: &str) -> io::Result<()> {
    write_atomic(&settings_tab_path(data_dir), tab.as_bytes())
}

pub fn take_settings_tab(data_dir: &Path) -> Option<String> {
    let path = settings_tab_path(data_dir);
    let text = fs::read_to_string(&path).ok()?;
    let _ = fs::remove_file(&path);
    let name = text.trim();
    (!name.is_empty()).then(|| name.to_owned())
}
