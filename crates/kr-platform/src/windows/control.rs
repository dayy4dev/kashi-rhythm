use std::time::{SystemTime, UNIX_EPOCH};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as SmtcSession,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use crate::traits::{PlayerCapabilities, PlayerControl};
use crate::windows::volume;

const TICKS_PER_SEC: f64 = 10_000_000.0;
const FILETIME_UNIX_EPOCH_DIFF: i64 = 116_444_736_000_000_000;

pub struct SmtcPlayerControl {
    manager: SessionManager,
    com_initialized: bool,
    com_thread: std::thread::ThreadId,
}

unsafe impl Send for SmtcPlayerControl {}

impl SmtcPlayerControl {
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
        })
    }

    fn session(&self, app_id: &str) -> Option<SmtcSession> {
        if !app_id.is_empty()
            && let Ok(sessions) = self.manager.GetSessions()
        {
            for session in sessions {
                let id = session
                    .SourceAppUserModelId()
                    .map(|s| s.to_string_lossy())
                    .unwrap_or_default();
                if id.eq_ignore_ascii_case(app_id) {
                    return Some(session);
                }
            }
        }
        self.manager.GetCurrentSession().ok()
    }
}

impl Drop for SmtcPlayerControl {
    fn drop(&mut self) {
        if self.com_initialized && std::thread::current().id() == self.com_thread {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

impl PlayerControl for SmtcPlayerControl {
    fn capabilities(&mut self, app_id: &str) -> Option<PlayerCapabilities> {
        let session = self.session(app_id)?;
        let info = session.GetPlaybackInfo().ok()?;
        let controls = info.Controls().ok()?;
        let resolved_app = session
            .SourceAppUserModelId()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let playing = info
            .PlaybackStatus()
            .map(|s| s == PlaybackStatus::Playing)
            .unwrap_or(false);
        let play_pause = controls.IsPlayPauseToggleEnabled().unwrap_or(false)
            || controls.IsPlayEnabled().unwrap_or(false)
            || controls.IsPauseEnabled().unwrap_or(false);
        let next = controls.IsNextEnabled().unwrap_or(false);
        let previous = controls.IsPreviousEnabled().unwrap_or(false);
        let seek = controls.IsPlaybackPositionEnabled().unwrap_or(false);
        let vol = volume::get_volume(if resolved_app.is_empty() {
            app_id
        } else {
            &resolved_app
        });
        Some(PlayerCapabilities {
            app_id: resolved_app,
            playing,
            play_pause,
            next,
            previous,
            seek,
            volume: vol,
        })
    }

    fn play_pause(&mut self, app_id: &str) -> bool {
        let Some(session) = self.session(app_id) else {
            return false;
        };
        session
            .TryTogglePlayPauseAsync()
            .and_then(|op| op.join())
            .unwrap_or(false)
    }

    fn next(&mut self, app_id: &str) -> bool {
        let Some(session) = self.session(app_id) else {
            return false;
        };
        session
            .TrySkipNextAsync()
            .and_then(|op| op.join())
            .unwrap_or(false)
    }

    fn previous(&mut self, app_id: &str) -> bool {
        let Some(session) = self.session(app_id) else {
            return false;
        };
        session
            .TrySkipPreviousAsync()
            .and_then(|op| op.join())
            .unwrap_or(false)
    }

    fn seek(&mut self, app_id: &str, delta_secs: f64) -> bool {
        let Some(session) = self.session(app_id) else {
            return false;
        };
        let Ok(timeline) = session.GetTimelineProperties() else {
            return false;
        };
        let mut pos = timeline
            .Position()
            .map(|t| t.duration as f64 / TICKS_PER_SEC)
            .unwrap_or(0.0);
        let (playing, speed) = session
            .GetPlaybackInfo()
            .ok()
            .map(|info| {
                let p = info
                    .PlaybackStatus()
                    .map(|s| s == PlaybackStatus::Playing)
                    .unwrap_or(false);
                let spd = info
                    .PlaybackRate()
                    .ok()
                    .and_then(|r| r.Value().ok())
                    .filter(|&v| v.is_finite() && v > 0.0)
                    .unwrap_or(1.0);
                (p, spd)
            })
            .unwrap_or((false, 1.0));
        if playing && let Ok(updated) = timeline.LastUpdatedTime() {
            let updated_unix =
                (updated.universal_time - FILETIME_UNIX_EPOCH_DIFF) as f64 / TICKS_PER_SEC;
            let now_unix = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            let elapsed = now_unix - updated_unix;
            if elapsed > 0.0 && elapsed < 3600.0 {
                pos += elapsed * speed;
            }
        }
        let start = timeline
            .StartTime()
            .map(|t| t.duration as f64 / TICKS_PER_SEC)
            .unwrap_or(0.0);
        let end = timeline
            .EndTime()
            .map(|t| t.duration as f64 / TICKS_PER_SEC)
            .unwrap_or(0.0);
        let mut target = (pos + delta_secs).max(start);
        if end > start {
            target = target.min((end - 0.5).max(start));
        }
        session
            .TryChangePlaybackPositionAsync((target * TICKS_PER_SEC) as i64)
            .and_then(|op| op.join())
            .unwrap_or(false)
    }

    fn get_volume(&mut self, app_id: &str) -> Option<f32> {
        volume::get_volume(app_id)
    }

    fn set_volume(&mut self, app_id: &str, value: f32) -> Option<f32> {
        volume::set_volume(app_id, value)
    }
}
