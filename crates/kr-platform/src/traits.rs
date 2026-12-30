//! Cross-platform OS service traits.

use std::collections::BTreeMap;
use std::path::PathBuf;

use kr_core::playback::NowPlaying;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub key: String,
    pub label: String,
    pub rect: WindowRect,
    pub scale_factor: f32,
    pub primary: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForegroundApp {
    pub exe_name: String,
    pub exe_path: Option<PathBuf>,
    pub title: String,
    pub fullscreen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub id: String,
    pub shortcut: String,
}

pub fn default_hotkeys() -> Vec<HotkeyBinding> {
    vec![
        HotkeyBinding {
            id: "toggle".to_owned(),
            shortcut: "Ctrl+Alt+L".to_owned(),
        },
        HotkeyBinding {
            id: "mode".to_owned(),
            shortcut: "Ctrl+Alt+D".to_owned(),
        },
        HotkeyBinding {
            id: "color".to_owned(),
            shortcut: "Ctrl+Alt+T".to_owned(),
        },
        HotkeyBinding {
            id: "style".to_owned(),
            shortcut: "Ctrl+Alt+S".to_owned(),
        },
        HotkeyBinding {
            id: "earlier".to_owned(),
            shortcut: "Ctrl+Alt+Up".to_owned(),
        },
        HotkeyBinding {
            id: "later".to_owned(),
            shortcut: "Ctrl+Alt+Down".to_owned(),
        },
        HotkeyBinding {
            id: "zones".to_owned(),
            shortcut: "Ctrl+Alt+Z".to_owned(),
        },
        HotkeyBinding {
            id: "capture".to_owned(),
            shortcut: "Ctrl+Alt+E".to_owned(),
        },
        HotkeyBinding {
            id: "screensaver".to_owned(),
            shortcut: "Ctrl+Alt+K".to_owned(),
        },
        HotkeyBinding {
            id: "refetch".to_owned(),
            shortcut: "Ctrl+Alt+R".to_owned(),
        },
    ]
}

pub fn resolve_hotkeys(overrides: &BTreeMap<String, String>) -> Vec<HotkeyBinding> {
    default_hotkeys()
        .into_iter()
        .map(|mut binding| {
            if let Some(custom) = overrides.get(&binding.id) {
                let trimmed = custom.trim();
                if !trimmed.is_empty() {
                    binding.shortcut = trimmed.to_owned();
                }
            }
            binding
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    ToggleOverlay,
    ToggleSyncPause,
    CopyLyricLine,
    ToggleScreensaver,
    ToggleAutoStart,
    OpenSettings,
    OpenUpdate,
    PreviewNotch,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreensaverAction {
    ToggleFullscreen,
    ExitFullscreen,
    CycleBgMode,
    ToggleClock,
    ToggleTrackInfo,
    ToggleBeatPulse,
    InputExit,
    Close,
    Closed,
    Resized { width: u32, height: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlatformEvent {
    Resized {
        width: u32,
        height: u32,
        scale_factor: f32,
    },
    RedrawRequested,
    ForegroundChanged,
    HotkeyPressed(String),
    Tray(TrayAction),
    Screensaver(ScreensaverAction),
    Quit,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerCapabilities {
    pub app_id: String,
    pub playing: bool,
    pub play_pause: bool,
    pub next: bool,
    pub previous: bool,
    pub seek: bool,
    pub volume: Option<f32>,
}

pub trait PlayerControl: Send {
    fn capabilities(&mut self, app_id: &str) -> Option<PlayerCapabilities>;
    fn play_pause(&mut self, app_id: &str) -> bool;
    fn next(&mut self, app_id: &str) -> bool;
    fn previous(&mut self, app_id: &str) -> bool;
    fn seek(&mut self, app_id: &str, delta_secs: f64) -> bool;
    fn get_volume(&mut self, app_id: &str) -> Option<f32>;
    fn set_volume(&mut self, app_id: &str, value: f32) -> Option<f32>;
}

pub trait InstanceLock: Send {}

pub trait MediaSession: Send {
    fn now_playing(&mut self, blocked_sources: &[String]) -> Option<NowPlaying>;
    fn cover_bytes(&mut self, blocked_sources: &[String]) -> Option<Vec<u8>>;
    fn sources(&mut self) -> Vec<String>;
    fn browser_titles(&mut self) -> Vec<String> {
        Vec::new()
    }
}

pub trait OverlayWindow {
    fn set_click_through(&mut self, enabled: bool);
    fn set_visible(&mut self, visible: bool);
    fn raise_topmost(&mut self);
    fn set_bounds(&mut self, rect: WindowRect);
    fn size(&self) -> (u32, u32);
    fn scale_factor(&self) -> f32;
    fn raw_window_handle(&self) -> RawWindowHandle;
    fn raw_display_handle(&self) -> RawDisplayHandle;
    /// Waits for OS events up to `timeout_ms` (`None` blocks until an event arrives)
    /// and drains all queued events without busy-spinning.
    fn wait_events(&mut self, timeout_ms: Option<u32>) -> Vec<PlatformEvent>;
    fn attach_tray(&mut self, tooltip: &str) -> Result<(), String>;
    fn set_tray_visible_label(&mut self, overlay_visible: bool);
    fn set_tray_screensaver_open(&mut self, _open: bool) {}
    fn set_tray_track(&mut self, _title: &str, _artist: &str) {}
    fn set_tray_sync_paused(&mut self, _paused: bool) {}
    fn set_tray_update(&mut self, _tag: Option<&str>) {}
    fn set_tray_dark(&mut self, _dark: bool) {}
    fn set_tray_app_icon(&mut self, _width: u32, _height: u32, _rgba: Vec<u8>) {}
    fn set_tray_cover(&mut self, _cover: Option<(u32, u32, Vec<u8>)>) {}
    fn set_tray_accent(&mut self, _accent: [u8; 3], _accent_btn: [u8; 3], _accent_2: [u8; 3]) {}
    fn set_tray_playback(&mut self, _progress_frac: f32, _playing: bool) {}
    fn copy_to_clipboard(&self, _text: &str) -> bool {
        false
    }
    fn request_quit(&mut self);
}

pub trait ScreensaverWindow {
    fn set_visible(&mut self, visible: bool);
    fn is_visible(&self) -> bool;
    fn is_fullscreen(&self) -> bool;
    fn set_fullscreen(&mut self, fullscreen: bool);
    fn set_bounds(&mut self, _rect: WindowRect) {}
    fn set_hide_cursor(&mut self, hide: bool);
    fn set_exit_on_input(&mut self, enabled: bool);
    fn set_clock_checked(&mut self, checked: bool);
    fn set_track_checked(&mut self, checked: bool);
    fn set_beat_pulse_checked(&mut self, _checked: bool) {}
    fn is_maximized(&self) -> bool {
        false
    }
    fn hovered_chrome_button(&self) -> u8 {
        0
    }
    fn size(&self) -> (u32, u32);
    fn scale_factor(&self) -> f32;
    fn present_opaque_bgra(&mut self, width: u32, height: u32, bgra: &[u8]);
}

pub trait HotkeyManager: Send {
    fn bind(&mut self, bindings: &[HotkeyBinding]) -> Vec<String>;
    fn poll_pressed(&mut self) -> Option<String>;
}

pub trait ForegroundMonitor: Send {
    fn current(&mut self) -> ForegroundApp;
    fn exclusive_fullscreen(&mut self) -> bool;
}

pub trait BeatListener: Send {
    fn poll_beat(&mut self) -> Option<f32>;
    fn set_active(&mut self, _active: bool) {}
}

pub trait DiscordIpcTransport: Send {
    fn write_all(&mut self, bytes: &[u8]) -> Result<(), String>;
    fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), String>;
}

/// Lightweight bitmap-backed overlay layer presented via per-pixel alpha
/// (e.g. Win32 `UpdateLayeredWindow`) without a GPU swapchain.
pub trait SoftwareLayer {
    fn present_bgra(
        &mut self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        bgra_premul: &[u8],
        global_alpha: u8,
    );
    fn move_alpha(&mut self, x: i32, y: i32, global_alpha: u8);
    fn hide(&mut self);
    fn raise_topmost(&mut self);
}

pub trait Platform {
    fn name(&self) -> &'static str;
    fn try_single_instance(&self, name: &str) -> Option<Box<dyn InstanceLock>>;
    fn create_overlay(&self, title: &str) -> Result<Box<dyn OverlayWindow>, String>;
    fn create_event_host(&self, title: &str) -> Result<Box<dyn OverlayWindow>, String> {
        self.create_overlay(title)
    }
    fn create_software_layer(&self, title: &str) -> Result<Box<dyn SoftwareLayer>, String>;
    fn create_screensaver_window(
        &self,
        _title: &str,
    ) -> Result<Box<dyn ScreensaverWindow>, String> {
        Err("Screen saver window not supported on this platform".to_owned())
    }
    fn system_idle_secs(&self) -> u64 {
        0
    }
    fn local_time_hh_mm(&self) -> Option<String> {
        None
    }
    fn system_prefers_dark(&self) -> Option<bool> {
        None
    }
    fn create_media_session(&self) -> Result<Box<dyn MediaSession>, String>;
    fn create_foreground_monitor(&self) -> Box<dyn ForegroundMonitor>;
    fn create_hotkey_manager(&self) -> Box<dyn HotkeyManager>;
    fn create_beat_listener(&self) -> Result<Box<dyn BeatListener>, String>;
    fn open_discord_ipc(&self) -> Result<Box<dyn DiscordIpcTransport>, String> {
        Err("Discord IPC not supported on this platform".to_owned())
    }
    fn create_player_control(&self) -> Result<Box<dyn PlayerControl>, String> {
        Err("Player control not supported on this platform".to_owned())
    }
    fn monitors(&self) -> Vec<MonitorInfo> {
        Vec::new()
    }
    fn list_fonts(&self) -> Vec<String> {
        Vec::new()
    }
    fn running_apps(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn capture_screen(&self, _rect: WindowRect) -> Result<(u32, u32, Vec<u8>), String> {
        Err("Screen capture not supported on this platform".to_owned())
    }
    fn process_memory_mb(&self) -> Option<f64> {
        None
    }
    fn trim_memory(&self) {}
    fn get_secret(&self, _name: &str) -> Option<String> {
        None
    }
    fn set_secret(&self, _name: &str, _value: &str) -> Result<(), String> {
        Err("Secure credential storage is not supported on this platform".to_owned())
    }
    fn delete_secret(&self, _name: &str) -> Result<(), String> {
        Ok(())
    }
}
