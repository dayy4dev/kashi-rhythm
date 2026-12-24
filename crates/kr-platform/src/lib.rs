//! Cross-platform OS abstraction boundary for Kashi Rhythm.
//!
//! Windows (`windows-rs`) is the primary backend implemented in Phases 1 and 6.
//! The `linux` module holds the planned MPRIS / PipeWire / X11 / Hyprland boundary.

pub mod noop;
pub mod traits;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(windows)]
pub mod windows;

pub use traits::{
    BeatListener, DiscordIpcTransport, ForegroundApp, ForegroundMonitor, HotkeyBinding,
    HotkeyManager, InstanceLock, MediaSession, MonitorInfo, OverlayWindow, Platform, PlatformEvent,
    PlayerCapabilities, PlayerControl, ScreensaverAction, ScreensaverWindow, SoftwareLayer,
    TrayAction, WindowRect,
};

/// Selects the active platform backend for the current OS.
pub fn current_platform() -> Box<dyn Platform> {
    #[cfg(windows)]
    {
        Box::new(windows::WindowsPlatform)
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxPlatform::default())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Box::new(noop::NoopPlatform)
    }
}
