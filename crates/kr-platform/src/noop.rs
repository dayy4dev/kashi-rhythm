//! No-op platform backend used for unit tests and unsupported targets.

use kr_core::playback::NowPlaying;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle, WindowsDisplayHandle};

use crate::traits::{
    BeatListener, ForegroundApp, ForegroundMonitor, HotkeyBinding, HotkeyManager, InstanceLock,
    MediaSession, OverlayWindow, Platform, PlatformEvent, SoftwareLayer, WindowRect,
};

#[derive(Debug, Default)]
pub struct NoopPlatform;

impl Platform for NoopPlatform {
    fn name(&self) -> &'static str {
        "noop"
    }

    fn try_single_instance(&self, _name: &str) -> Option<Box<dyn InstanceLock>> {
        Some(Box::new(NoopLock))
    }

    fn create_overlay(&self, _title: &str) -> Result<Box<dyn OverlayWindow>, String> {
        Ok(Box::new(NoopOverlayWindow))
    }

    fn create_software_layer(&self, _title: &str) -> Result<Box<dyn SoftwareLayer>, String> {
        Ok(Box::new(NoopSoftwareLayer))
    }

    fn create_media_session(&self) -> Result<Box<dyn MediaSession>, String> {
        Ok(Box::new(NoopMediaSession))
    }

    fn create_foreground_monitor(&self) -> Box<dyn ForegroundMonitor> {
        Box::new(NoopForegroundMonitor)
    }

    fn create_hotkey_manager(&self) -> Box<dyn HotkeyManager> {
        Box::new(NoopHotkeyManager)
    }

    fn create_beat_listener(&self) -> Result<Box<dyn BeatListener>, String> {
        Ok(Box::new(NoopBeatListener))
    }
}

struct NoopLock;
impl InstanceLock for NoopLock {}

struct NoopSoftwareLayer;

impl SoftwareLayer for NoopSoftwareLayer {
    fn present_bgra(
        &mut self,
        _x: i32,
        _y: i32,
        _width: u32,
        _height: u32,
        _bgra_premul: &[u8],
        _global_alpha: u8,
    ) {
    }
    fn move_alpha(&mut self, _x: i32, _y: i32, _global_alpha: u8) {}
    fn hide(&mut self) {}
    fn raise_topmost(&mut self) {}
}

struct NoopOverlayWindow;

impl OverlayWindow for NoopOverlayWindow {
    fn set_click_through(&mut self, _enabled: bool) {}
    fn set_visible(&mut self, _visible: bool) {}
    fn raise_topmost(&mut self) {}
    fn set_bounds(&mut self, _rect: WindowRect) {}
    fn size(&self) -> (u32, u32) {
        (1280, 720)
    }
    fn scale_factor(&self) -> f32 {
        1.0
    }
    fn raw_window_handle(&self) -> RawWindowHandle {
        panic!("noop overlay has no native window handle")
    }
    fn raw_display_handle(&self) -> RawDisplayHandle {
        RawDisplayHandle::Windows(WindowsDisplayHandle::new())
    }
    fn wait_events(&mut self, _timeout_ms: Option<u32>) -> Vec<PlatformEvent> {
        vec![PlatformEvent::Quit]
    }
    fn attach_tray(&mut self, _tooltip: &str) -> Result<(), String> {
        Ok(())
    }
    fn set_tray_visible_label(&mut self, _overlay_visible: bool) {}
    fn request_quit(&mut self) {}
}

struct NoopMediaSession;

impl MediaSession for NoopMediaSession {
    fn now_playing(&mut self, _blocked_sources: &[String]) -> Option<NowPlaying> {
        None
    }

    fn cover_bytes(&mut self, _blocked_sources: &[String]) -> Option<Vec<u8>> {
        None
    }

    fn sources(&mut self) -> Vec<String> {
        Vec::new()
    }
}

struct NoopForegroundMonitor;

impl ForegroundMonitor for NoopForegroundMonitor {
    fn current(&mut self) -> ForegroundApp {
        ForegroundApp::default()
    }

    fn exclusive_fullscreen(&mut self) -> bool {
        false
    }
}

struct NoopHotkeyManager;

impl HotkeyManager for NoopHotkeyManager {
    fn bind(&mut self, _bindings: &[HotkeyBinding]) -> Vec<String> {
        Vec::new()
    }

    fn poll_pressed(&mut self) -> Option<String> {
        None
    }
}

struct NoopBeatListener;

impl BeatListener for NoopBeatListener {
    fn poll_beat(&mut self) -> Option<f32> {
        None
    }
}
