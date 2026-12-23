//! Linux backend stub (planned: MPRIS via D-Bus, PipeWire/PulseAudio, X11/XWayland, Hyprland).

use crate::noop::NoopPlatform;
use crate::traits::{
    BeatListener, ForegroundMonitor, HotkeyManager, InstanceLock, MediaSession, OverlayWindow,
    Platform, SoftwareLayer,
};

#[derive(Debug, Default)]
pub struct LinuxPlatform {
    fallback: NoopPlatform,
}

impl Platform for LinuxPlatform {
    fn name(&self) -> &'static str {
        "linux-stub"
    }

    fn try_single_instance(&self, name: &str) -> Option<Box<dyn InstanceLock>> {
        self.fallback.try_single_instance(name)
    }

    fn create_overlay(&self, title: &str) -> Result<Box<dyn OverlayWindow>, String> {
        self.fallback.create_overlay(title)
    }

    fn create_software_layer(&self, title: &str) -> Result<Box<dyn SoftwareLayer>, String> {
        self.fallback.create_software_layer(title)
    }

    fn create_media_session(&self) -> Result<Box<dyn MediaSession>, String> {
        self.fallback.create_media_session()
    }

    fn create_foreground_monitor(&self) -> Box<dyn ForegroundMonitor> {
        self.fallback.create_foreground_monitor()
    }

    fn create_hotkey_manager(&self) -> Box<dyn HotkeyManager> {
        self.fallback.create_hotkey_manager()
    }

    fn create_beat_listener(&self) -> Result<Box<dyn BeatListener>, String> {
        self.fallback.create_beat_listener()
    }
}
