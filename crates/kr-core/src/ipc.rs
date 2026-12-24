//! Lightweight cross-platform file IPC between the lazy `--settings` child process
//! and the background overlay daemon.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::write_atomic;

pub const PREVIEW_SIGNAL_FILE: &str = "ipc-preview.stamp";
pub const OVERLAY_STATE_FILE: &str = "ipc-overlay.state";
pub const RELOAD_SIGNAL_FILE: &str = "ipc-reload.stamp";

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

/// Emits a monotonic preview-notch signal readable by the daemon loop.
pub fn send_preview_signal(data_dir: &Path) -> io::Result<()> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    write_atomic(&preview_signal_path(data_dir), stamp.to_string().as_bytes())
}

/// Returns the latest preview signal value, if present.
pub fn read_preview_signal(data_dir: &Path) -> Option<String> {
    fs::read_to_string(preview_signal_path(data_dir))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

pub fn overlay_state_path(data_dir: &Path) -> PathBuf {
    data_dir.join(OVERLAY_STATE_FILE)
}

/// Writes the desired overlay visibility (`"1"` = shown, `"0"` = hidden) for live IPC.
pub fn send_overlay_enabled(data_dir: &Path, enabled: bool) -> io::Result<()> {
    write_atomic(
        &overlay_state_path(data_dir),
        if enabled { b"1" } else { b"0" },
    )
}

/// Reads the desired overlay visibility from the IPC state file, if written.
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

/// Emits a monotonic signal telling the daemon to reload cached lyrics and track offsets.
pub fn send_reload_signal(data_dir: &Path) -> io::Result<()> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    write_atomic(&reload_signal_path(data_dir), stamp.to_string().as_bytes())
}

/// Returns the latest lyrics/offset reload signal value, if present.
pub fn read_reload_signal(data_dir: &Path) -> Option<String> {
    fs::read_to_string(reload_signal_path(data_dir))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}
