use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 512_000;
const LOG_FILE_NAME: &str = "kashi-rhythm.log";

pub fn log_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("logs")
}

pub fn log_path(data_dir: &Path) -> PathBuf {
    log_dir(data_dir).join(LOG_FILE_NAME)
}

fn rotate_if_needed(path: &Path) {
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if size < MAX_LOG_BYTES {
        return;
    }
    let backup1 = path.with_file_name(format!("{LOG_FILE_NAME}.1"));
    let backup2 = path.with_file_name(format!("{LOG_FILE_NAME}.2"));
    let _ = fs::remove_file(&backup2);
    if backup1.exists() {
        let _ = fs::rename(&backup1, &backup2);
    }
    let _ = fs::rename(path, &backup1);
}

fn epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn log_line(data_dir: &Path, level: &str, msg: &str) {
    let dir = log_dir(data_dir);
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join(LOG_FILE_NAME);
    rotate_if_needed(&path);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let ts = epoch_secs();
        let line = msg.replace(['\r', '\n'], " ");
        let _ = writeln!(file, "{ts} {level} {line}");
    }
}

pub fn read_tail(data_dir: &Path, max_lines: usize) -> String {
    let path = log_path(data_dir);
    let Ok(text) = fs::read_to_string(&path) else {
        return String::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

pub fn log_size_bytes(data_dir: &Path) -> u64 {
    fs::metadata(log_path(data_dir))
        .map(|m| m.len())
        .unwrap_or(0)
}

pub fn clear_logs(data_dir: &Path) {
    let dir = log_dir(data_dir);
    for name in [
        LOG_FILE_NAME.to_owned(),
        format!("{LOG_FILE_NAME}.1"),
        format!("{LOG_FILE_NAME}.2"),
    ] {
        let _ = fs::remove_file(dir.join(name));
    }
}

pub fn cache_file_count(data_dir: &Path) -> usize {
    fs::read_dir(data_dir.join("cache"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
                .count()
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_reads_tail_and_clears_log() {
        let dir = std::env::temp_dir().join(format!("kr-logs-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        log_line(&dir, "INFO", "first");
        log_line(&dir, "WARN", "second");
        log_line(&dir, "ERROR", "third");

        let tail = read_tail(&dir, 2);
        assert!(!tail.contains("first"));
        assert!(tail.contains("second"));
        assert!(tail.contains("third"));
        assert!(log_size_bytes(&dir) > 0);

        clear_logs(&dir);
        assert_eq!(log_size_bytes(&dir), 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
