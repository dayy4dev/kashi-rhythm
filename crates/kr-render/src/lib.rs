//! Rendering contracts plus optional `software` (`tiny-skia` + `cosmic-text`)
//! and `gpu-wgpu` (`wgpu` DX12 / Vulkan + `glyphon`) backends.

pub mod colors;
pub mod cover;
pub mod fonts;
#[cfg(feature = "software")]
pub mod stage_render;

#[cfg(feature = "gpu-wgpu")]
pub mod gpu;
#[cfg(feature = "gpu-wgpu")]
pub mod notch;
#[cfg(feature = "software")]
pub mod software;
#[cfg(feature = "gpu-wgpu")]
pub mod text_fx;

use kr_core::animation::LineMotion;
use kr_core::config::Config;
use kr_core::lyrics::model::Line;
use kr_core::notch::NotchFrame;

/// Active Dynamic Island notch cover card state for the current frame.
#[derive(Debug, Clone)]
pub struct NotchInput<'a> {
    pub frame: NotchFrame,
    pub title: &'a str,
    pub artist: &'a str,
    pub now_secs: f32,
}

/// Tight premultiplied BGRA bitmap slice positioned in screen coordinates.
#[derive(Debug, Clone)]
pub struct LayerFrame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub bgra_premul: Vec<u8>,
    pub global_alpha: u8,
}

/// Data snapshot passed into the renderer only when a frame needs redrawing.
#[derive(Debug, Clone)]
pub struct FrameInput<'a> {
    pub config: &'a Config,
    pub active_line: Option<&'a Line>,
    pub line_motion: LineMotion,
    pub notch: Option<NotchInput<'a>>,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub playing: bool,
    pub beat_pulse: f32,
}

/// GPU renderer interface decoupled from the OS windowing backend.
pub trait Renderer {
    fn resize(&mut self, width: u32, height: u32, scale_factor: f32);
    fn set_cover(&mut self, _bytes: Option<&[u8]>) {}
    fn render(&mut self, input: &FrameInput<'_>) -> Result<(), String>;
}

#[cfg(feature = "gpu-wgpu")]
pub use gpu::WgpuRenderer;
#[cfg(feature = "software")]
pub use software::SoftwareRenderer;
