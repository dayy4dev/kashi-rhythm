//! GPU pipeline for the MacBook-style Dynamic Island notch cover card.

use kr_core::config::Config;
use kr_core::notch::{NotchFrame, waveform_levels};

use crate::cover::{ART_SIZE, DecodedCover, FROST_SIZE};

#[repr(C)]
#[derive(Clone, Copy)]
struct NotchUniform {
    screen_info: [f32; 4],
    card_rect: [f32; 4],
    target_rect: [f32; 4],
    params0: [f32; 4],
    params1: [f32; 4],
    params2: [f32; 4],
    params3: [f32; 4],
    accent_color: [f32; 4],
    wave0: [f32; 4],
    wave1: [f32; 4],
}

fn struct_bytes<T: Copy>(value: &T) -> &[u8] {
    unsafe {
        std::slice::from_raw_parts((value as *const T).cast::<u8>(), std::mem::size_of::<T>())
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Precomputed layout geometry shared between the WGSL shader and `glyphon` notch text.
#[derive(Debug, Clone, Copy)]
pub struct NotchLayout {
    pub target_left: f32,
    pub target_width: f32,
    pub target_height: f32,
    pub pad_x: f32,
    pub cov_size: f32,
    pub text_x: f32,
    pub text_w: f32,
    pub title_y: f32,
    pub artist_y: f32,
    pub prog_y: f32,
    pub bar_left: f32,
    pub bar_right: f32,
    pub bar_h: f32,
    pub elapsed_x: f32,
    pub total_right_x: f32,
    pub time_y: f32,
}

impl NotchLayout {
    pub fn compute(screen_w: f32, scale: f32) -> Self {
        let target_width = (350.0 * scale).min((screen_w - 40.0 * scale).max(220.0 * scale));
        let target_height = 108.0 * scale;
        let target_left = (screen_w - target_width) * 0.5;
        let pad_x = 18.0 * scale;
        let cov_size = 52.0 * scale;
        let cov_top = 14.0 * scale;
        let cov_right = target_left + pad_x + cov_size;
        let wave_w = 24.0 * scale;
        let wave_right = target_left + target_width - pad_x;
        let text_x = cov_right + 13.0 * scale;
        let text_right = wave_right - wave_w - 10.0 * scale;
        let text_w = (text_right - text_x).max(40.0);
        let prog_y = target_height - 20.0 * scale;
        let time_slot = 36.0 * scale;
        let bar_left = target_left + pad_x + time_slot + 8.0 * scale;
        let bar_right = target_left + target_width - pad_x - time_slot - 8.0 * scale;
        let bar_h = (5.5 * scale).max(4.0);
        let time_px = (11.5 * scale).max(9.0);
        Self {
            target_left,
            target_width,
            target_height,
            pad_x,
            cov_size,
            text_x,
            text_w,
            title_y: cov_top + 6.0 * scale,
            artist_y: cov_top + 28.0 * scale,
            prog_y,
            bar_left,
            bar_right,
            bar_h,
            elapsed_x: target_left + pad_x,
            total_right_x: target_left + target_width - pad_x,
            time_y: prog_y - time_px * 0.62,
        }
    }
}

pub struct NotchPipeline {
    pipeline: wgpu::RenderPipeline,
    bg: wgpu::BindGroup,
    uniform_buf: wgpu::Buffer,
    cover_tex: wgpu::Texture,
    frosted_tex: wgpu::Texture,
    decoded_cover: Option<DecodedCover>,
    cached_blur_radius: i32,
    has_cover: bool,
    accent_rgb: [f32; 3],
}

impl NotchPipeline {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kr-notch-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let cover_tex = create_rgba_tex(device, "kr-notch-cover", ART_SIZE);
        let frosted_tex = create_rgba_tex(device, "kr-notch-frosted", FROST_SIZE);
        clear_rgba_tex(queue, &cover_tex, ART_SIZE);
        clear_rgba_tex(queue, &frosted_tex, FROST_SIZE);

        let cover_view = cover_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let frosted_view = frosted_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kr-notch-uniform"),
            size: std::mem::size_of::<NotchUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kr-notch-bgl"),
            entries: &[
                tex_entry(0),
                tex_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kr-notch-bg"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&cover_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&frosted_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: uniform_buf.as_entire_binding(),
                },
            ],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kr-notch-card"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/notch_card.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kr-notch-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kr-notch-pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            bg,
            uniform_buf,
            cover_tex,
            frosted_tex,
            decoded_cover: None,
            cached_blur_radius: -1,
            has_cover: false,
            accent_rgb: [0.45, 0.72, 1.0],
        }
    }

    pub fn set_cover(&mut self, queue: &wgpu::Queue, bytes: Option<&[u8]>, blur_radius: i32) {
        let Some(raw) = bytes else {
            self.decoded_cover = None;
            self.has_cover = false;
            self.cached_blur_radius = -1;
            self.accent_rgb = [0.45, 0.72, 1.0];
            return;
        };
        let Some(decoded) = DecodedCover::decode(raw) else {
            self.decoded_cover = None;
            self.has_cover = false;
            self.cached_blur_radius = -1;
            self.accent_rgb = [0.45, 0.72, 1.0];
            return;
        };
        upload_rgba(queue, &self.cover_tex, ART_SIZE, &decoded.art_rgba);
        let frosted = decoded.frosted_rgba(blur_radius);
        upload_rgba(queue, &self.frosted_tex, FROST_SIZE, &frosted);
        self.accent_rgb = decoded.accent_rgb;
        self.cached_blur_radius = blur_radius;
        self.has_cover = true;
        self.decoded_cover = Some(decoded);
    }

    pub fn accent_rgb(&self) -> [f32; 3] {
        self.accent_rgb
    }

    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        screen_w: u32,
        screen_h: u32,
        scale_factor: f32,
        cfg: &Config,
        frame: NotchFrame,
        position_secs: f64,
        duration_secs: f64,
        playing: bool,
        beat_pulse: f32,
        now_secs: f32,
    ) -> NotchLayout {
        if self.has_cover && self.cached_blur_radius != cfg.card.blur_radius {
            if let Some(ref decoded) = self.decoded_cover {
                let frosted = decoded.frosted_rgba(cfg.card.blur_radius);
                upload_rgba(queue, &self.frosted_tex, FROST_SIZE, &frosted);
            }
            self.cached_blur_radius = cfg.card.blur_radius;
        }

        let s = cfg.scale * scale_factor;
        let layout = NotchLayout::compute(screen_w as f32, s);
        let frac = if duration_secs > 0.0 {
            (position_secs / duration_secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let levels = waveform_levels(now_secs, playing, beat_pulse);

        let u = NotchUniform {
            screen_info: [screen_w as f32, screen_h as f32, 0.0, 0.0],
            card_rect: [frame.x, 0.0, frame.width, frame.height],
            target_rect: [
                layout.target_left,
                0.0,
                layout.target_width,
                layout.target_height,
            ],
            params0: [
                frame.radius,
                frame.ear,
                frame.opacity * cfg.card.opacity.clamp(0.35, 1.0),
                frame.content_opacity,
            ],
            params1: [
                s,
                if cfg.card.blur { 1.0 } else { 0.0 },
                cfg.card.frost.clamp(0.0, 0.4),
                if self.has_cover { 1.0 } else { 0.0 },
            ],
            params2: [
                frac,
                if playing { 1.0 } else { 0.0 },
                layout.bar_left,
                layout.bar_right,
            ],
            params3: [layout.prog_y, layout.bar_h, layout.pad_x, layout.cov_size],
            accent_color: [
                srgb_to_linear(self.accent_rgb[0]),
                srgb_to_linear(self.accent_rgb[1]),
                srgb_to_linear(self.accent_rgb[2]),
                1.0,
            ],
            wave0: [levels[0], levels[1], levels[2], levels[3]],
            wave1: [levels[4], 0.0, 0.0, 0.0],
        };
        queue.write_buffer(&self.uniform_buf, 0, struct_bytes(&u));

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kr-notch-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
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
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bg, &[]);
        pass.draw(0..3, 0..1);
        layout
    }
}

fn tex_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn create_rgba_tex(device: &wgpu::Device, label: &str, size: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn clear_rgba_tex(queue: &wgpu::Queue, tex: &wgpu::Texture, size: u32) {
    let zeros = vec![0u8; (size * size * 4) as usize];
    upload_rgba(queue, tex, size, &zeros);
}

fn upload_rgba(queue: &wgpu::Queue, tex: &wgpu::Texture, size: u32, data: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size * 4),
            rows_per_image: Some(size),
        },
        wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
    );
}
