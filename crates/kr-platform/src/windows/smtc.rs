//! Windows SMTC (System Media Transport Controls) session reader.

use std::collections::BTreeSet;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use kr_core::playback::{NowPlaying, clean_artist, sanitize_speed};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as SmtcSession,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
};
use windows::core::BOOL;

use crate::traits::MediaSession;

const MAX_COVER_BYTES: u64 = 20_000_000;
/// Offset between Windows FILETIME epoch (1601-01-01) and Unix epoch (1970-01-01) in 100ns ticks.
const FILETIME_UNIX_EPOCH_DIFF: i64 = 116_444_736_000_000_000;

pub struct SmtcMediaSession {
    manager: SessionManager,
    com_initialized: bool,
    com_thread: std::thread::ThreadId,
    clock_key: Option<(String, String, String)>,
    clock_pos_secs: f64,
    clock_at: Option<Instant>,
}

// Created and polled on its dedicated worker thread after MTA initialization.
unsafe impl Send for SmtcMediaSession {}

impl SmtcMediaSession {
    pub fn open() -> Result<Self, String> {
        let com_hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let com_initialized = com_hr.is_ok();
        let com_thread = std::thread::current().id();
        let manager = SessionManager::RequestAsync()
            .and_then(|op| op.join())
            .map_err(|err| format!("failed to open SMTC SessionManager: {err}"))?;
        Ok(Self {
            manager,
            com_initialized,
            com_thread,
            clock_key: None,
            clock_pos_secs: 0.0,
            clock_at: None,
        })
    }

    fn pick_session(&self, blocked_sources: &[String]) -> Option<SmtcSession> {
        let sessions = self.manager.GetSessions().ok()?;
        let current_id = self
            .manager
            .GetCurrentSession()
            .ok()
            .and_then(|s| s.SourceAppUserModelId().ok())
            .map(|id| id.to_string_lossy())
            .unwrap_or_default();

        let mut candidates: Vec<(bool, bool, SmtcSession)> = Vec::new();
        for session in sessions {
            let app_id = session
                .SourceAppUserModelId()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default();
            if blocked_sources
                .iter()
                .any(|blocked| blocked.eq_ignore_ascii_case(&app_id))
            {
                continue;
            }
            let playing = session
                .GetPlaybackInfo()
                .and_then(|info| info.PlaybackStatus())
                .map(|status| status == PlaybackStatus::Playing)
                .unwrap_or(false);
            let is_current = !current_id.is_empty() && app_id == current_id;
            candidates.push((!playing, !is_current, session));
        }

        candidates.sort_by_key(|(not_playing, not_current, _)| (*not_playing, *not_current));
        candidates.into_iter().next().map(|(_, _, s)| s)
    }

    fn own_clock(&mut self, app_id: &str, title: &str, artist: &str, playing: bool) -> f64 {
        let now = Instant::now();
        let key = (app_id.to_owned(), title.to_owned(), artist.to_owned());
        if self.clock_key.as_ref() != Some(&key) {
            self.clock_key = Some(key);
            self.clock_pos_secs = 0.0;
        } else if playing && let Some(prev) = self.clock_at {
            let dt = now.duration_since(prev).as_secs_f64().min(2.0);
            self.clock_pos_secs += dt;
        }
        self.clock_at = Some(now);
        self.clock_pos_secs
    }
}

impl Drop for SmtcMediaSession {
    fn drop(&mut self) {
        // Only uninitialize COM on the same thread that initialized it.
        if self.com_initialized && std::thread::current().id() == self.com_thread {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

impl MediaSession for SmtcMediaSession {
    fn now_playing(&mut self, blocked_sources: &[String]) -> Option<NowPlaying> {
        let session = self.pick_session(blocked_sources)?;
        let props = session
            .TryGetMediaPropertiesAsync()
            .and_then(|op| op.join())
            .ok()?;
        let title = props.Title().ok()?.to_string_lossy();
        if title.is_empty() {
            return None;
        }
        let raw_artist = props
            .Artist()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let album = props
            .AlbumTitle()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let app_id = session
            .SourceAppUserModelId()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();

        let info = session.GetPlaybackInfo().ok();
        let playing = info
            .as_ref()
            .and_then(|i| i.PlaybackStatus().ok())
            .map(|s| s == PlaybackStatus::Playing)
            .unwrap_or(false);
        let speed = info
            .as_ref()
            .and_then(|i| i.PlaybackRate().ok())
            .and_then(|r| r.Value().ok())
            .map(|v| sanitize_speed(v as f32))
            .unwrap_or(1.0);

        let timeline = session.GetTimelineProperties().ok();
        let (mut position_secs, duration_secs) = if let Some(tl) = &timeline {
            let pos = tl
                .Position()
                .map(|t| t.duration as f64 / 10_000_000.0)
                .unwrap_or(0.0);
            let start = tl
                .StartTime()
                .map(|t| t.duration as f64 / 10_000_000.0)
                .unwrap_or(0.0);
            let end = tl
                .EndTime()
                .map(|t| t.duration as f64 / 10_000_000.0)
                .unwrap_or(0.0);
            (pos, (end - start).max(0.0))
        } else {
            (0.0, 0.0)
        };

        if playing
            && let Some(tl) = &timeline
            && let Ok(updated) = tl.LastUpdatedTime()
        {
            let updated_unix_secs = updated
                .universal_time
                .saturating_sub(FILETIME_UNIX_EPOCH_DIFF)
                as f64
                / 10_000_000.0;
            let now_unix_secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            let elapsed = now_unix_secs - updated_unix_secs;
            if elapsed > 0.0 && elapsed < 3600.0 {
                position_secs += elapsed * speed as f64;
            }
        }

        if position_secs <= 0.0 {
            position_secs = self.own_clock(&app_id, &title, &raw_artist, playing);
        } else {
            self.clock_key = None;
            self.clock_pos_secs = 0.0;
            self.clock_at = None;
        }

        Some(NowPlaying {
            title,
            artist: clean_artist(&raw_artist),
            album,
            duration_secs,
            position_secs,
            playing,
            app_id,
            site: String::new(),
            speed,
        })
    }

    fn cover_bytes(&mut self, blocked_sources: &[String]) -> Option<Vec<u8>> {
        let session = self.pick_session(blocked_sources)?;
        let props = session
            .TryGetMediaPropertiesAsync()
            .and_then(|op| op.join())
            .ok()?;
        let thumbnail = props.Thumbnail().ok()?;
        let stream = thumbnail.OpenReadAsync().and_then(|op| op.join()).ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > MAX_COVER_BYTES {
            return None;
        }
        let buffer = Buffer::Create(size as u32).ok()?;
        let filled = stream
            .ReadAsync(&buffer, size as u32, InputStreamOptions::ReadAhead)
            .and_then(|op| op.join())
            .ok()?;
        let len = filled.Length().ok()?;
        if len == 0 {
            return None;
        }
        let reader = DataReader::FromBuffer(&filled).ok()?;
        let mut bytes = vec![0u8; len as usize];
        reader.ReadBytes(&mut bytes).ok()?;
        Some(bytes)
    }

    fn sources(&mut self) -> Vec<String> {
        let Ok(sessions) = self.manager.GetSessions() else {
            return Vec::new();
        };
        let mut unique = BTreeSet::new();
        for session in sessions {
            if let Ok(id) = session.SourceAppUserModelId() {
                let s = id.to_string_lossy();
                if !s.is_empty() {
                    unique.insert(s);
                }
            }
        }
        unique.into_iter().collect()
    }

    fn browser_titles(&mut self) -> Vec<String> {
        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            unsafe {
                if !IsWindowVisible(hwnd).as_bool() {
                    return BOOL(1);
                }
                let len = GetWindowTextLengthW(hwnd);
                if len <= 0 {
                    return BOOL(1);
                }
                let mut buf = vec![0u16; len as usize + 1];
                let copied = GetWindowTextW(hwnd, &mut buf);
                if copied > 0 {
                    let title = String::from_utf16_lossy(&buf[..copied as usize]);
                    let trimmed = title.trim();
                    if !trimmed.is_empty() {
                        let out = &mut *(lparam.0 as *mut Vec<String>);
                        out.push(trimmed.to_owned());
                    }
                }
                BOOL(1)
            }
        }

        let mut titles: Vec<String> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(enum_proc), LPARAM(&mut titles as *mut _ as isize));
        }
        titles
    }
}
