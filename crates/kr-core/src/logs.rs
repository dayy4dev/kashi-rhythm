use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 512_000;
const TAIL_READ_BYTES: u64 = 64 * 1024;
const LOG_FILE_NAME: &str = "kashi-rhythm.log";
static LOG_MUTEX: Mutex<()> = Mutex::new(());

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
    let _guard = LOG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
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
    if max_lines == 0 {
        return String::new();
    }
    let path = log_path(data_dir);
    let Ok(mut file) = File::open(&path) else {
        return String::new();
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut window = TAIL_READ_BYTES.min(len.max(1));
    loop {
        let offset = len.saturating_sub(window);
        if file.seek(SeekFrom::Start(offset)).is_err() {
            return String::new();
        }
        let mut buf = Vec::with_capacity(window as usize);
        if file.read_to_end(&mut buf).is_err() {
            return String::new();
        }
        let text = String::from_utf8_lossy(&buf);
        let mut lines: Vec<&str> = text.lines().collect();
        if offset > 0 && !lines.is_empty() {
            lines.remove(0);
        }
        if lines.len() >= max_lines || offset == 0 {
            let start = lines.len().saturating_sub(max_lines);
            return lines[start..].join("\n");
        }
        window = window.saturating_mul(2).min(len);
    }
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
