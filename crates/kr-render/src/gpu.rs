//! Hardware-accelerated transparent `wgpu` surface renderer with `glyphon`
//! text shaping, under-ruby Japanese romaji, and WGSL shadow/glow/outline compositing.

use glyphon::{
    Attrs, Buffer, Cache, Color, Family, FontSystem, Metrics, Resolution, Shaping, Style,
    SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport, Weight,
};
use kr_core::config::{Config, Position};
use kr_core::lyrics::model::RomajiSpan;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};

use crate::notch::NotchPipeline;
use crate::text_fx::TextFxPipeline;
use crate::{FrameInput, Renderer};

#[derive(Debug, PartialEq, Eq)]
struct StyleKey {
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
    fn from_config(cfg: &Config, scale: f32, span_count: usize) -> Self {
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

struct RubyPlacement {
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

    fn sync_buffers(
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

fn find_span_anchor(buffer: &Buffer, byte_start: usize, byte_end: usize) -> Option<(f32, f32)> {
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

impl Renderer for WgpuRenderer {
    fn resize(&mut self, width: u32, height: u32, scale_factor: f32) {
        self.scale_factor = scale_factor;
        if width == 0 || height == 0 {
            return;
        }
        if self.config.width == width && self.config.height == height {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.viewport
            .update(&self.queue, Resolution { width, height });
        self.text_fx.resize(&self.device, width, height);
        self.cached_style_key = None;
    }

    fn set_cover(&mut self, bytes: Option<&[u8]>) {
        self.notch
            .set_cover(&self.queue, bytes, self.last_card_blur_radius);
    }

    fn render(&mut self, input: &FrameInput<'_>) -> Result<(), String> {
        self.last_card_blur_radius = input.config.card.blur_radius;
        let output = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("surface acquisition failed validation".to_owned());
            }
        };

        let target_view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("kr-frame-encoder"),
            });

        // Always start from a fully transparent swapchain image.
        {
            let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kr-clear-swapchain"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
        }

        if let Some(line) = input.active_line
            && !line.text.is_empty()
        {
            let cfg = input.config;
            let tr_text = if cfg.translation.enabled {
                line.translation.as_str()
            } else {
                ""
            };
            let motion = input.line_motion;
            let (max_w, main_lh, ruby_extra_h) = self.sync_buffers(
                cfg,
                &line.text,
                tr_text,
                &line.romaji_spans,
                motion.revealed_chars,
                motion.sung_chars,
            );
            let s = cfg.scale * self.scale_factor;
            let screen_w = self.config.width as f32;
            let screen_h = self.config.height as f32;
            let left = match cfg.position {
                Position::Left => 48.0 * s,
                Position::Center => (screen_w - max_w) * 0.5,
                Position::Right => (screen_w - max_w - 48.0 * s).max(16.0),
            };
            let main_lines = self.main_buffer.layout_runs().count().max(1) as f32;
            let top = (screen_h * 0.72 - (main_lines * main_lh + ruby_extra_h) * 0.5).max(40.0)
                + motion.offset_y_px;

            let bounds = TextBounds {
                left: 0,
                top: 0,
                right: self.config.width as i32,
                bottom: self.config.height as i32,
            };
            let fade = motion.opacity.clamp(0.0, 1.0);
            let ruby_col = cfg.romaji.color;
            let ruby_base_a = cfg.romaji.opacity.clamp(0.0, 1.0);
            let ruby_alpha = (if cfg.romaji.shadow {
                ruby_base_a
            } else {
                ruby_base_a * fade
            } * 255.0)
                .round() as u8;
            let ruby_color = Color::rgba(ruby_col.r, ruby_col.g, ruby_col.b, ruby_alpha);

            // Main lyric line alone enters main_mask so glow/outline never bleed onto ruby or translation.
            let main_areas = vec![TextArea {
                buffer: &self.main_buffer,
                left,
                top,
                scale: 1.0,
                bounds,
                default_color: Color::rgba(255, 255, 255, 255),
                custom_glyphs: &[],
            }];
            let mut sub_shadow_areas = Vec::new();
            let mut sub_direct_areas = Vec::new();

            if !tr_text.is_empty() {
                let tr_col = cfg.translation.color;
                let tr_base_a = cfg.translation.opacity.clamp(0.0, 1.0);
                let tr_alpha = (if cfg.translation.shadow {
                    tr_base_a
                } else {
                    tr_base_a * fade
                } * 255.0)
                    .round() as u8;
                let tr_top =
                    top + main_lines * main_lh + ruby_extra_h + cfg.translation.gap as f32 * s;
                let area = TextArea {
                    buffer: &self.tr_buffer,
                    left,
                    top: tr_top,
                    scale: 1.0,
                    bounds,
                    default_color: Color::rgba(tr_col.r, tr_col.g, tr_col.b, tr_alpha),
                    custom_glyphs: &[],
                };
                if cfg.translation.shadow {
                    sub_shadow_areas.push(area);
                } else {
                    sub_direct_areas.push(area);
                }
            }

            if cfg.romaji.enabled {
                for item in &self.ruby_items {
                    let area = TextArea {
                        buffer: &item.buffer,
                        left: (left + item.rel_x).max(0.0),
                        top: top + item.rel_y,
                        scale: 1.0,
                        bounds,
                        default_color: ruby_color,
                        custom_glyphs: &[],
                    };
                    if cfg.romaji.shadow {
                        sub_shadow_areas.push(area);
                    } else {
                        sub_direct_areas.push(area);
                    }
                }
            }

            if let Err(err) = self.text_renderer.prepare(
                &self.device,
                &self.queue,
                &mut self.font_system,
                &mut self.atlas,
                &self.viewport,
                main_areas,
                &mut self.swash_cache,
            ) {
                return Err(format!("glyphon prepare failed: {err:?}"));
            }

            {
                let mut mask_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("kr-main-mask-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: self.text_fx.main_mask_view(),
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                    multiview_mask: None,
                });
                self.text_renderer
                    .render(&self.atlas, &self.viewport, &mut mask_pass)
                    .map_err(|err| format!("glyphon render failed: {err:?}"))?;
            }

            let has_sub_shadow = !sub_shadow_areas.is_empty();
            if has_sub_shadow {
                if let Err(err) = self.sub_shadow_renderer.prepare(
                    &self.device,
                    &self.queue,
                    &mut self.font_system,
                    &mut self.atlas,
                    &self.viewport,
                    sub_shadow_areas,
                    &mut self.swash_cache,
                ) {
                    return Err(format!("glyphon sub prepare failed: {err:?}"));
                }
                let mut sub_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("kr-sub-mask-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: self.text_fx.sub_mask_view(),
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                    multiview_mask: None,
                });
                self.sub_shadow_renderer
                    .render(&self.atlas, &self.viewport, &mut sub_pass)
                    .map_err(|err| format!("glyphon sub render failed: {err:?}"))?;
            }

            let glow_rgb = self.notch.accent_rgb();
            self.text_fx.encode_composite(
                &self.queue,
                &mut encoder,
                &target_view,
                cfg,
                self.scale_factor,
                glow_rgb,
                has_sub_shadow,
                fade,
            );

            if !sub_direct_areas.is_empty() {
                if let Err(err) = self.sub_direct_renderer.prepare(
                    &self.device,
                    &self.queue,
                    &mut self.font_system,
                    &mut self.atlas,
                    &self.viewport,
                    sub_direct_areas,
                    &mut self.swash_cache,
                ) {
                    return Err(format!("glyphon direct sub prepare failed: {err:?}"));
                }
                let mut direct_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("kr-sub-direct-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                    multiview_mask: None,
                });
                self.sub_direct_renderer
                    .render(&self.atlas, &self.viewport, &mut direct_pass)
                    .map_err(|err| format!("glyphon direct sub render failed: {err:?}"))?;
            }

            self.atlas.trim();
        }

        if let Some(ref notch_in) = input.notch
            && input.config.card.enabled
        {
            let cfg = input.config;
            let s = cfg.scale * self.scale_factor;
            let s_key = (s * 100.0).round() as u32;
            let layout = self.notch.encode(
                &self.queue,
                &mut encoder,
                &target_view,
                self.config.width,
                self.config.height,
                self.scale_factor,
                cfg,
                notch_in.frame,
                input.position_secs,
                input.duration_secs,
                input.playing,
                input.beat_pulse,
                notch_in.now_secs,
            );

            let content_alpha =
                (notch_in.frame.content_opacity * notch_in.frame.opacity).clamp(0.0, 1.0);
            if content_alpha > 0.02 {
                let meta_key = (notch_in.title.to_owned(), notch_in.artist.to_owned(), s_key);
                if self.cached_notch_meta != meta_key {
                    let title_px = (16.0 * s).max(11.0);
                    let artist_px = (13.0 * s).max(10.0);
                    let ui_family = Family::Name("Segoe UI Variable Display");
                    let title_attrs = Attrs::new().family(ui_family).weight(Weight::SEMIBOLD);
                    let artist_attrs = Attrs::new().family(ui_family).weight(Weight::NORMAL);

                    self.notch_title_buf
                        .set_metrics(Metrics::new(title_px, title_px * 1.25));
                    self.notch_title_buf.set_size(Some(layout.text_w), None);
                    self.notch_title_buf.set_text(
                        notch_in.title,
                        &title_attrs,
                        Shaping::Advanced,
                        None,
                    );
                    self.notch_title_buf
                        .shape_until_scroll(&mut self.font_system, false);

                    self.notch_artist_buf
                        .set_metrics(Metrics::new(artist_px, artist_px * 1.25));
                    self.notch_artist_buf.set_size(Some(layout.text_w), None);
                    self.notch_artist_buf.set_text(
                        notch_in.artist,
                        &artist_attrs,
                        Shaping::Advanced,
                        None,
                    );
                    self.notch_artist_buf
                        .shape_until_scroll(&mut self.font_system, false);

                    self.cached_notch_meta = meta_key;
                }

                let clamped_pos = if input.duration_secs > 0.0 {
                    input.position_secs.clamp(0.0, input.duration_secs)
                } else {
                    input.position_secs.max(0.0)
                };
                let pos_i = clamped_pos.floor() as i64;
                let dur_i = if input.duration_secs > 0.0 {
                    input.duration_secs.floor() as i64
                } else {
                    -1
                };
                if self.cached_notch_times != (pos_i, dur_i, s_key) {
                    let time_px = (11.5 * s).max(9.0);
                    let time_attrs = Attrs::new()
                        .family(Family::Name("Segoe UI Variable Text"))
                        .weight(Weight::MEDIUM);
                    let elapsed_s = fmt_time(pos_i);
                    let total_s = if dur_i >= 0 {
                        fmt_time(dur_i)
                    } else {
                        "--:--".to_owned()
                    };

                    self.notch_elapsed_buf
                        .set_metrics(Metrics::new(time_px, time_px * 1.25));
                    self.notch_elapsed_buf.set_size(None, None);
                    self.notch_elapsed_buf
                        .set_text(&elapsed_s, &time_attrs, Shaping::Basic, None);
                    self.notch_elapsed_buf
                        .shape_until_scroll(&mut self.font_system, false);

                    self.notch_total_buf
                        .set_metrics(Metrics::new(time_px, time_px * 1.25));
                    self.notch_total_buf.set_size(None, None);
                    self.notch_total_buf
                        .set_text(&total_s, &time_attrs, Shaping::Basic, None);
                    self.notch_total_buf
                        .shape_until_scroll(&mut self.font_system, false);

                    self.cached_notch_times = (pos_i, dur_i, s_key);
                }

                let total_w = self
                    .notch_total_buf
                    .layout_runs()
                    .map(|r| r.line_w)
                    .fold(0.0_f32, f32::max);
                let clip = TextBounds {
                    left: notch_in.frame.x.floor() as i32,
                    top: 0,
                    right: (notch_in.frame.x + notch_in.frame.width).ceil() as i32,
                    bottom: notch_in.frame.height.ceil() as i32,
                };
                let text_clip = TextBounds {
                    left: layout.text_x.floor().max(clip.left as f32) as i32,
                    top: clip.top,
                    right: ((layout.text_x + layout.text_w).ceil() as i32).min(clip.right),
                    bottom: clip.bottom,
                };
                let a_title = (245.0 * content_alpha).round() as u8;
                let a_artist = (255.0 * content_alpha).round() as u8;
                let a_time = (255.0 * content_alpha).round() as u8;

                let notch_areas = vec![
                    TextArea {
                        buffer: &self.notch_title_buf,
                        left: layout.text_x,
                        top: layout.title_y,
                        scale: 1.0,
                        bounds: text_clip,
                        default_color: Color::rgba(255, 255, 255, a_title),
                        custom_glyphs: &[],
                    },
                    TextArea {
                        buffer: &self.notch_artist_buf,
                        left: layout.text_x,
                        top: layout.artist_y,
                        scale: 1.0,
                        bounds: text_clip,
                        default_color: Color::rgba(152, 152, 157, a_artist),
                        custom_glyphs: &[],
                    },
                    TextArea {
                        buffer: &self.notch_elapsed_buf,
                        left: layout.elapsed_x,
                        top: layout.time_y,
                        scale: 1.0,
                        bounds: clip,
                        default_color: Color::rgba(142, 142, 147, a_time),
                        custom_glyphs: &[],
                    },
                    TextArea {
                        buffer: &self.notch_total_buf,
                        left: layout.total_right_x - total_w,
                        top: layout.time_y,
                        scale: 1.0,
                        bounds: clip,
                        default_color: Color::rgba(142, 142, 147, a_time),
                        custom_glyphs: &[],
                    },
                ];

                if let Err(err) = self.notch_text_renderer.prepare(
                    &self.device,
                    &self.queue,
                    &mut self.font_system,
                    &mut self.atlas,
                    &self.viewport,
                    notch_areas,
                    &mut self.swash_cache,
                ) {
                    return Err(format!("glyphon notch prepare failed: {err:?}"));
                }
                let mut notch_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("kr-notch-text-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                    multiview_mask: None,
                });
                self.notch_text_renderer
                    .render(&self.atlas, &self.viewport, &mut notch_pass)
                    .map_err(|err| format!("glyphon notch render failed: {err:?}"))?;
                self.atlas.trim();
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(output);
        self.frame_count += 1;
        Ok(())
    }
}

fn prefix_chars(text: &str, count: usize) -> &str {
    match text.char_indices().nth(count) {
        Some((byte_idx, _)) => &text[..byte_idx],
        None => text,
    }
}

fn fmt_time(total_secs: i64) -> String {
    let clamped = total_secs.max(0);
    let mins = clamped / 60;
    let secs = clamped % 60;
    format!("{mins}:{secs:02}")
}
