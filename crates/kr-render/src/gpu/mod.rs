mod render;

use glyphon::{
    Attrs, Buffer, Cache, Color, Family, FontSystem, Metrics, Resolution, Shaping, Style,
    SwashCache, TextAtlas, TextRenderer, Viewport, Weight,
};
use kr_core::config::{Config, Position};
use kr_core::lyrics::model::RomajiSpan;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};

use crate::notch::NotchPipeline;
use crate::text_fx::TextFxPipeline;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct StyleKey {
    scale_x100: u32,
    position: u8,
    tr_enabled: bool,
    tr_italic: bool,
    tr_scale_x100: u32,
    romaji_enabled: bool,
    romaji_italic: bool,
    romaji_scale_x100: u32,
    romaji_gap: i32,
    font: String,
    romaji_span_count: usize,
}

impl StyleKey {
    pub(super) fn from_config(cfg: &Config, scale: f32, span_count: usize) -> Self {
        Self {
            scale_x100: (scale * 100.0).round() as u32,
            position: match cfg.position {
                Position::Left => 0,
                Position::Center => 1,
                Position::Right => 2,
            },
            tr_enabled: cfg.translation.enabled,
            tr_italic: cfg.translation.italic,
            tr_scale_x100: (cfg.translation.scale * 100.0).round() as u32,
            romaji_enabled: cfg.romaji.enabled,
            romaji_italic: cfg.romaji.italic,
            romaji_scale_x100: (cfg.romaji.scale * 100.0).round() as u32,
            romaji_gap: cfg.romaji.gap,
            font: cfg.font.clone(),
            romaji_span_count: span_count,
        }
    }
}

pub(super) struct RubyPlacement {
    buffer: Buffer,
    rel_x: f32,
    rel_y: f32,
}

pub struct WgpuRenderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    scale_factor: f32,
    alpha_mode: wgpu::CompositeAlphaMode,
    backend_name: String,
    frame_count: u64,
    font_system: FontSystem,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
    sub_shadow_renderer: TextRenderer,
    sub_direct_renderer: TextRenderer,
    notch_text_renderer: TextRenderer,
    text_fx: TextFxPipeline,
    notch: NotchPipeline,
    main_buffer: Buffer,
    tr_buffer: Buffer,
    notch_title_buf: Buffer,
    notch_artist_buf: Buffer,
    notch_elapsed_buf: Buffer,
    notch_total_buf: Buffer,
    ruby_items: Vec<RubyPlacement>,
    cached_main: String,
    cached_tr: String,
    cached_style_key: Option<StyleKey>,
    cached_has_ruby: bool,
    cached_sung_chars: Option<usize>,
    cached_revealed_chars: Option<usize>,
    cached_notch_meta: (String, String, u32),
    cached_notch_times: (i64, i64, u32),
    last_card_blur_radius: i32,
}

impl WgpuRenderer {
    /// Creates a transparent `wgpu` surface attached to the provided native handles.
    ///
    /// # Safety
    /// The window referenced by `window_handle` and `display_handle` must stay
    /// alive for at least as long as the returned `WgpuRenderer`.
    pub unsafe fn new(
        window_handle: RawWindowHandle,
        display_handle: RawDisplayHandle,
        width: u32,
        height: u32,
        scale_factor: f32,
    ) -> Result<Self, String> {
        let backends = if cfg!(windows) {
            wgpu::Backends::DX12
        } else {
            wgpu::Backends::VULKAN
        };

        #[cfg(windows)]
        let backend_options = wgpu::BackendOptions {
            dx12: wgpu::Dx12BackendOptions {
                presentation_system: wgpu::Dx12SwapchainKind::DxgiFromVisual,
                ..Default::default()
            },
            ..Default::default()
        };

        #[cfg(not(windows))]
        let backend_options = wgpu::BackendOptions::default();

        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = backends;
        desc.backend_options = backend_options;
        let instance = wgpu::Instance::new(desc);

        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(display_handle),
            raw_window_handle: window_handle,
        };
        let surface = unsafe {
            instance
                .create_surface_unsafe(target)
                .map_err(|err| format!("create_surface_unsafe failed: {err}"))?
        };

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
            apply_limit_buckets: false,
        }))
        .map_err(|err| format!("request_adapter failed: {err}"))?;

        let adapter_info = adapter.get_info();
        let backend_name = format!("{:?} ({})", adapter_info.backend, adapter_info.name);

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("kr-device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|err| format!("request_device failed: {err}"))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| {
                matches!(
                    f,
                    wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb
                )
            })
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| "surface reported no compatible texture formats".to_owned())?;

        let alpha_mode = caps
            .alpha_modes
            .iter()
            .copied()
            .find(|m| *m == wgpu::CompositeAlphaMode::PreMultiplied)
            .or_else(|| {
                caps.alpha_modes
                    .iter()
                    .copied()
                    .find(|m| *m == wgpu::CompositeAlphaMode::PostMultiplied)
            })
            .or_else(|| caps.alpha_modes.first().copied())
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);

        let w = width.max(1);
        let h = height.max(1);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::default(),
            width: w,
            height: h,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 1,
            alpha_mode,
            view_formats: Vec::new(),
        };
        surface.configure(&device, &config);

        let mut font_system = FontSystem::new();
        let swash_cache = SwashCache::new();
        let cache = Cache::new(&device);
        let mut viewport = Viewport::new(&device, &cache);
        viewport.update(
            &queue,
            Resolution {
                width: w,
                height: h,
            },
        );
        let mut atlas = TextAtlas::new(&device, &queue, &cache, format);
        let text_renderer =
            TextRenderer::new(&mut atlas, &device, wgpu::MultisampleState::default(), None);
        let sub_shadow_renderer =
            TextRenderer::new(&mut atlas, &device, wgpu::MultisampleState::default(), None);
        let sub_direct_renderer =
            TextRenderer::new(&mut atlas, &device, wgpu::MultisampleState::default(), None);
        let notch_text_renderer =
            TextRenderer::new(&mut atlas, &device, wgpu::MultisampleState::default(), None);
        let text_fx = TextFxPipeline::new(&device, format, w, h);
        let notch = NotchPipeline::new(&device, &queue, format);

        let main_buffer = Buffer::new(&mut font_system, Metrics::new(42.0, 50.0));
        let tr_buffer = Buffer::new(&mut font_system, Metrics::new(22.0, 28.0));
        let notch_title_buf = Buffer::new(&mut font_system, Metrics::new(16.0, 20.0));
        let notch_artist_buf = Buffer::new(&mut font_system, Metrics::new(13.0, 17.0));
        let notch_elapsed_buf = Buffer::new(&mut font_system, Metrics::new(11.5, 14.0));
        let notch_total_buf = Buffer::new(&mut font_system, Metrics::new(11.5, 14.0));

        Ok(Self {
            surface,
            device,
            queue,
            config,
            scale_factor,
            alpha_mode,
            backend_name,
            frame_count: 0,
            font_system,
            swash_cache,
            viewport,
            atlas,
            text_renderer,
            sub_shadow_renderer,
            sub_direct_renderer,
            notch_text_renderer,
            text_fx,
            notch,
            main_buffer,
            tr_buffer,
            notch_title_buf,
            notch_artist_buf,
            notch_elapsed_buf,
            notch_total_buf,
            ruby_items: Vec::new(),
            cached_main: String::new(),
            cached_tr: String::new(),
            cached_style_key: None,
            cached_has_ruby: false,
            cached_sung_chars: None,
            cached_revealed_chars: None,
            cached_notch_meta: (String::new(), String::new(), 0),
            cached_notch_times: (-1, -1, 0),
            last_card_blur_radius: 18,
        })
    }

    pub fn backend_name(&self) -> &str {
        &self.backend_name
    }

    pub fn alpha_mode(&self) -> wgpu::CompositeAlphaMode {
        self.alpha_mode
    }

    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    pub(super) fn sync_buffers(
        &mut self,
        cfg: &Config,
        main_text: &str,
        tr_text: &str,
        romaji_spans: &[RomajiSpan],
        revealed_chars: Option<usize>,
        sung_chars: Option<usize>,
    ) -> (f32, f32, f32) {
        let s = cfg.scale * self.scale_factor;
        let main_px = (44.0 * s).max(16.0);
        let main_lh = main_px * 1.18;
        let tr_px = (main_px * cfg.translation.scale).max(12.0);
        let tr_lh = tr_px * 1.25;
        let ruby_px = (main_px * cfg.romaji.scale).max(9.0);
        let ruby_lh = ruby_px * 1.2;
        let max_w = (self.config.width as f32 * 0.78).max(200.0);

        let visible_text = match revealed_chars {
            Some(n) => prefix_chars(main_text, n),
            None => main_text,
        };
        let visible_bytes = visible_text.len();

        let span_count = if cfg.romaji.enabled {
            romaji_spans.len()
        } else {
            0
        };
        let style_key = StyleKey::from_config(cfg, s, span_count);
        let needs_reshape = self.cached_main != main_text
            || self.cached_tr != tr_text
            || self.cached_style_key.as_ref() != Some(&style_key)
            || self.cached_revealed_chars != revealed_chars
            || self.cached_sung_chars != sung_chars;

        if needs_reshape {
            let align = match cfg.position {
                Position::Left => Some(glyphon::cosmic_text::Align::Left),
                Position::Center => Some(glyphon::cosmic_text::Align::Center),
                Position::Right => Some(glyphon::cosmic_text::Align::Right),
            };
            let family = if cfg.font.is_empty() {
                Family::SansSerif
            } else {
                Family::Name(&cfg.font)
            };

            self.main_buffer.set_metrics(Metrics::new(main_px, main_lh));
            self.main_buffer.set_size(Some(max_w), None);
            let main_attrs = Attrs::new().family(family).weight(Weight::BOLD);
            if let Some(sung_n) = sung_chars {
                let split_byte = prefix_chars(visible_text, sung_n).len();
                let (sung_part, unsung_part) = visible_text.split_at(split_byte);
                let sung_attrs = main_attrs.clone().color(Color::rgba(255, 255, 255, 255));
                let unsung_attrs = main_attrs.clone().color(Color::rgba(255, 255, 255, 115));
                let mut rich = Vec::with_capacity(2);
                if !sung_part.is_empty() {
                    rich.push((sung_part, sung_attrs));
                }
                if !unsung_part.is_empty() {
                    rich.push((unsung_part, unsung_attrs));
                }
                self.main_buffer
                    .set_rich_text(rich, &main_attrs, Shaping::Advanced, align);
            } else {
                self.main_buffer
                    .set_text(visible_text, &main_attrs, Shaping::Advanced, align);
            }
            self.main_buffer
                .shape_until_scroll(&mut self.font_system, false);

            self.tr_buffer.set_metrics(Metrics::new(tr_px, tr_lh));
            self.tr_buffer.set_size(Some(max_w), None);
            let tr_attrs = Attrs::new()
                .family(family)
                .style(if cfg.translation.italic {
                    Style::Italic
                } else {
                    Style::Normal
                });
            self.tr_buffer
                .set_text(tr_text, &tr_attrs, Shaping::Advanced, align);
            self.tr_buffer
                .shape_until_scroll(&mut self.font_system, false);

            self.ruby_items.clear();
            self.cached_has_ruby = false;
            if cfg.romaji.enabled && !romaji_spans.is_empty() {
                let ruby_attrs = Attrs::new().family(family).style(if cfg.romaji.italic {
                    Style::Italic
                } else {
                    Style::Normal
                });
                let gap = cfg.romaji.gap as f32 * s;
                for span in romaji_spans {
                    if span.reading.is_empty() || span.byte_end > visible_bytes {
                        continue;
                    }
                    let Some((center_x, line_top)) =
                        find_span_anchor(&self.main_buffer, span.byte_start, span.byte_end)
                    else {
                        continue;
                    };
                    let mut buf =
                        Buffer::new(&mut self.font_system, Metrics::new(ruby_px, ruby_lh));
                    buf.set_size(None, None);
                    buf.set_text(&span.reading, &ruby_attrs, Shaping::Advanced, None);
                    buf.shape_until_scroll(&mut self.font_system, false);
                    let rw = buf.layout_runs().map(|r| r.line_w).fold(0.0_f32, f32::max);
                    self.ruby_items.push(RubyPlacement {
                        buffer: buf,
                        rel_x: center_x - rw * 0.5,
                        rel_y: line_top + main_lh + gap,
                    });
                }
                self.cached_has_ruby = !self.ruby_items.is_empty();
            }

            self.cached_main = main_text.to_owned();
            self.cached_tr = tr_text.to_owned();
            self.cached_style_key = Some(style_key);
            self.cached_revealed_chars = revealed_chars;
            self.cached_sung_chars = sung_chars;
        }

        let ruby_extra_h = if self.cached_has_ruby {
            ruby_lh + (cfg.romaji.gap as f32 * s).max(0.0)
        } else {
            0.0
        };
        (max_w, main_lh, ruby_extra_h)
    }
}

pub(super) fn find_span_anchor(
    buffer: &Buffer,
    byte_start: usize,
    byte_end: usize,
) -> Option<(f32, f32)> {
    let mut best_line_top = 0.0_f32;
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;

    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            if glyph.start < byte_end && glyph.end > byte_start {
                if !min_x.is_finite() {
                    best_line_top = run.line_top;
                }
                min_x = min_x.min(glyph.x);
                max_x = max_x.max(glyph.x + glyph.w);
            }
        }
        if min_x.is_finite() {
            break;
        }
    }

    min_x
        .is_finite()
        .then_some(((min_x + max_x) * 0.5, best_line_top))
}

pub(super) fn prefix_chars(text: &str, count: usize) -> &str {
    match text.char_indices().nth(count) {
        Some((byte_idx, _)) => &text[..byte_idx],
        None => text,
    }
}

pub(super) fn fmt_time(total_secs: i64) -> String {
    let clamped = total_secs.max(0);
    let mins = clamped / 60;
    let secs = clamped % 60;
    format!("{mins}:{secs:02}")
}
