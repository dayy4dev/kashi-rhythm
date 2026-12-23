//! Lightweight cross-platform file IPC between the lazy `--settings` child process
//! and the background overlay daemon.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::write_atomic;

pub const PREVIEW_SIGNAL_FILE: &str = "ipc-preview.stamp";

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
