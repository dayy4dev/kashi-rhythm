//! Windows backend (`windows-rs`: SMTC, Win32 overlay, hotkeys, tray, foreground hook).

pub mod audio;
pub mod capture;
pub mod control;
pub mod discord_ipc;
pub mod fonts;
pub mod foreground;
pub mod hotkeys;
pub mod instance;
pub mod layered;
pub mod monitors;
pub mod overlay;
pub mod screensaver;
pub mod secrets;
pub mod smtc;
pub mod tray_menu;
pub mod volume;

use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};

use crate::traits::{
    BeatListener, DiscordIpcTransport, ForegroundMonitor, HotkeyManager, InstanceLock,
    MediaSession, MonitorInfo, OverlayWindow, Platform, PlayerControl, ScreensaverWindow,
    SoftwareLayer, WindowRect,
};

#[derive(Debug, Default)]
pub struct WindowsPlatform;

impl Platform for WindowsPlatform {
    fn name(&self) -> &'static str {
        "windows"
    }

    fn try_single_instance(&self, name: &str) -> Option<Box<dyn InstanceLock>> {
        instance::acquire(name)
    }

    fn create_overlay(&self, title: &str) -> Result<Box<dyn OverlayWindow>, String> {
        let win = overlay::Win32OverlayWindow::create(title)?;
        Ok(Box::new(win))
    }

    fn create_event_host(&self, title: &str) -> Result<Box<dyn OverlayWindow>, String> {
        let win = overlay::Win32OverlayWindow::create_host(title)?;
        Ok(Box::new(win))
    }

    fn create_software_layer(&self, title: &str) -> Result<Box<dyn SoftwareLayer>, String> {
        let layer = layered::Win32LayeredWindow::create(title)?;
        Ok(Box::new(layer))
    }

    fn create_screensaver_window(&self, title: &str) -> Result<Box<dyn ScreensaverWindow>, String> {
        let win = screensaver::Win32ScreensaverWindow::create(title)?;
        Ok(Box::new(win))
    }

    fn system_idle_secs(&self) -> u64 {
        screensaver::system_idle_secs()
    }

    fn local_time_hh_mm(&self) -> Option<String> {
        Some(screensaver::local_time_hh_mm())
    }

    fn system_prefers_dark(&self) -> Option<bool> {
        overlay::system_prefers_dark()
    }

    fn create_media_session(&self) -> Result<Box<dyn MediaSession>, String> {
        let session = smtc::SmtcMediaSession::open()?;
        Ok(Box::new(session))
    }

    fn create_foreground_monitor(&self) -> Box<dyn ForegroundMonitor> {
        Box::new(foreground::Win32ForegroundMonitor)
    }

    fn create_hotkey_manager(&self) -> Box<dyn HotkeyManager> {
        Box::new(hotkeys::Win32HotkeyManager::new())
    }

    fn create_beat_listener(&self) -> Result<Box<dyn BeatListener>, String> {
        let listener = audio::WasapiBeatListener::start()?;
        Ok(Box::new(listener))
    }

    fn open_discord_ipc(&self) -> Result<Box<dyn DiscordIpcTransport>, String> {
        let pipe = discord_ipc::Win32DiscordPipe::connect()?;
        Ok(Box::new(pipe))
    }

    fn create_player_control(&self) -> Result<Box<dyn PlayerControl>, String> {
        let control = control::SmtcPlayerControl::open()?;
        Ok(Box::new(control))
    }

    fn monitors(&self) -> Vec<MonitorInfo> {
        monitors::enumerate()
    }

    fn list_fonts(&self) -> Vec<String> {
        fonts::list_installed_fonts()
    }

    fn running_apps(&self) -> Vec<(String, String)> {
        foreground::list_running_apps()
    }

    fn capture_screen(&self, rect: WindowRect) -> Result<(u32, u32, Vec<u8>), String> {
        capture::capture_rect(rect)
    }

    fn process_memory_mb(&self) -> Option<f64> {
        unsafe {
            let mut counters = PROCESS_MEMORY_COUNTERS {
                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                ..Default::default()
            };
            if K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                &mut counters,
                std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            )
            .as_bool()
            {
                Some(counters.WorkingSetSize as f64 / (1024.0 * 1024.0))
            } else {
                None
            }
        }
    }

    fn trim_memory(&self) {
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    fn get_secret(&self, name: &str) -> Option<String> {
        secrets::get_secret(name)
    }

    fn set_secret(&self, name: &str, value: &str) -> Result<(), String> {
        secrets::set_secret(name, value)
    }

    fn delete_secret(&self, name: &str) -> Result<(), String> {
        secrets::delete_secret(name)
    }
}
