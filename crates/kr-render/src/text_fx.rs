//! Offscreen Dual Kawase pyramid blur and text effects compositor.
//!
//! Main lyric text and secondary text (romaji/translation) use separate masks
//! so glow and outline apply only to the main line while shadows remain smooth
//! and configurable across both layers.

use kr_core::config::{ColorMode, Config, RgbColor};

const BLUR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

#[repr(C)]
#[derive(Clone, Copy)]
struct KawaseUniform {
    half_pixel: [f32; 2],
    offset: f32,
    _pad: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FxUniform {
    texel_size: [f32; 2],
    shadow_offset_uv: [f32; 2],
    shadow_color: [f32; 4],
    glow_color: [f32; 4],
    outline_color: [f32; 4],
    outline_radius_px: f32,
    shadow_sharp: f32,
    shadow_blur_norm: f32,
    global_opacity: f32,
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

fn color_linear_rgba(color: RgbColor, alpha: f32) -> [f32; 4] {
    [
        srgb_to_linear(color.r as f32 / 255.0),
        srgb_to_linear(color.g as f32 / 255.0),
        srgb_to_linear(color.b as f32 / 255.0),
        alpha.clamp(0.0, 1.0),
    ]
}

struct BlurPassResource {
    dst: wgpu::TextureView,
    bg: wgpu::BindGroup,
    buf: wgpu::Buffer,
}

struct PyramidTargets {
    main_mask: wgpu::TextureView,
    main_d1: wgpu::TextureView, // 1/2
    main_d2: wgpu::TextureView, // 1/4
    main_d3: wgpu::TextureView, // 1/8
    main_d4: wgpu::TextureView, // 1/16
    main_u3: wgpu::TextureView, // 1/8
    main_u2: wgpu::TextureView, // 1/4
    main_u1: wgpu::TextureView, // 1/2
    sub_mask: wgpu::TextureView,
    sub_d1: wgpu::TextureView, // 1/2
    sub_d2: wgpu::TextureView, // 1/4
    sub_u1: wgpu::TextureView, // 1/2
}

struct MainPasses {
    down_alpha: BlurPassResource,
    down_2: BlurPassResource,
    down_3: BlurPassResource,
    down_4: BlurPassResource,
    up_3: BlurPassResource,
    up_2: BlurPassResource,
    up_1: BlurPassResource,
    fx_bg: wgpu::BindGroup,
}

struct SubPasses {
    down_alpha: BlurPassResource,
    down_2: BlurPassResource,
    up_1: BlurPassResource,
    fx_bg: wgpu::BindGroup,
}

pub struct TextFxPipeline {
    mask_format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    sampler: wgpu::Sampler,
    kawase_bgl: wgpu::BindGroupLayout,
    fx_bgl: wgpu::BindGroupLayout,
    down_alpha_pipeline: wgpu::RenderPipeline,
    down_pipeline: wgpu::RenderPipeline,
    up_pipeline: wgpu::RenderPipeline,
    fx_pipeline: wgpu::RenderPipeline,
    main_fx_buf: wgpu::Buffer,
    sub_fx_buf: wgpu::Buffer,
    targets: PyramidTargets,
    main_passes: MainPasses,
    sub_passes: SubPasses,
}

impl TextFxPipeline {
    pub fn new(
        device: &wgpu::Device,
        mask_format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kr-fx-linear-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let kawase_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kr-kawase-blur"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/kawase_blur.wgsl").into()),
        });
        let fx_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kr-text-fx"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/text_fx.wgsl").into()),
        });

        let kawase_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kr-kawase-bgl"),
            entries: &[
                tex_entry(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                uniform_entry(2),
            ],
        });

        let fx_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kr-fx-bgl"),
            entries: &[
                tex_entry(0),
                tex_entry(1),
                tex_entry(2),
                tex_entry(3),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                uniform_entry(5),
            ],
        });

        let kawase_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kr-kawase-layout"),
            bind_group_layouts: &[Some(&kawase_bgl)],
            immediate_size: 0,
        });
        let down_alpha_pipeline = make_fullscreen_pipeline(
            device,
            "kr-kawase-down-alpha",
            &kawase_layout,
            &kawase_shader,
            "fs_down_alpha",
            BLUR_FORMAT,
            None,
        );
        let down_pipeline = make_fullscreen_pipeline(
            device,
            "kr-kawase-down",
            &kawase_layout,
            &kawase_shader,
            "fs_down",
            BLUR_FORMAT,
            None,
        );
        let up_pipeline = make_fullscreen_pipeline(
            device,
            "kr-kawase-up",
            &kawase_layout,
            &kawase_shader,
            "fs_up",
            BLUR_FORMAT,
            None,
        );

        let fx_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kr-fx-layout"),
            bind_group_layouts: &[Some(&fx_bgl)],
            immediate_size: 0,
        });
        let fx_pipeline = make_fullscreen_pipeline(
            device,
            "kr-fx-pipeline",
            &fx_layout,
            &fx_shader,
            "fs_main",
            mask_format,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );

        let main_fx_buf = uniform_buf(device, "kr-main-fx-u", std::mem::size_of::<FxUniform>());
        let sub_fx_buf = uniform_buf(device, "kr-sub-fx-u", std::mem::size_of::<FxUniform>());

        let w = width.max(1);
        let h = height.max(1);
        let targets = create_targets(device, mask_format, w, h);
        let (main_passes, sub_passes) = build_passes(
            device,
            &kawase_bgl,
            &fx_bgl,
            &sampler,
            &targets,
            &main_fx_buf,
            &sub_fx_buf,
        );

        Self {
            mask_format,
            width: w,
            height: h,
            sampler,
            kawase_bgl,
            fx_bgl,
            down_alpha_pipeline,
            down_pipeline,
            up_pipeline,
            fx_pipeline,
            main_fx_buf,
            sub_fx_buf,
            targets,
            main_passes,
            sub_passes,
        }
    }

    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if w == self.width && h == self.height {
            return;
        }
        self.width = w;
        self.height = h;
        self.targets = create_targets(device, self.mask_format, w, h);
        let (main_passes, sub_passes) = build_passes(
            device,
            &self.kawase_bgl,
            &self.fx_bgl,
            &self.sampler,
            &self.targets,
            &self.main_fx_buf,
            &self.sub_fx_buf,
        );
        self.main_passes = main_passes;
        self.sub_passes = sub_passes;
    }

    pub fn main_mask_view(&self) -> &wgpu::TextureView {
        &self.targets.main_mask
    }

    pub fn sub_mask_view(&self) -> &wgpu::TextureView {
        &self.targets.sub_mask
    }

    #[allow(clippy::too_many_arguments)]
    pub fn encode_composite(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        cfg: &Config,
        scale_factor: f32,
        glow_rgb_srgb: [f32; 3],
        has_sub_shadow: bool,
        global_opacity: f32,
    ) {
        let w = self.width as f32;
        let h = self.height as f32;
        let s = cfg.scale * scale_factor;

        let shadow_on = cfg.shadow.enabled && cfg.shadow.opacity > 0.01;
        let shadow_sharp = cfg.shadow.blur <= 0.05;
        let shadow_blur_norm = (cfg.shadow.blur / 2.0).clamp(0.0, 1.0);
        let glow_on = cfg.glow.enabled && cfg.glow.intensity > 0.01;

        let need_main_pyramid = glow_on || (shadow_on && !shadow_sharp);
        if need_main_pyramid {
            let (w1, h1) = dim_div(self.width, self.height, 2);
            let (w2, h2) = dim_div(self.width, self.height, 4);
            let (w3, h3) = dim_div(self.width, self.height, 8);
            let (w4, h4) = dim_div(self.width, self.height, 16);

            let mp = &self.main_passes;
            write_kawase(queue, &mp.down_alpha.buf, w, h, 1.0);
            run_pass(encoder, &self.down_alpha_pipeline, &mp.down_alpha);

            write_kawase(queue, &mp.down_2.buf, w1, h1, 1.0);
            run_pass(encoder, &self.down_pipeline, &mp.down_2);

            if glow_on || shadow_blur_norm > 0.45 {
                write_kawase(queue, &mp.down_3.buf, w2, h2, 1.0);
                run_pass(encoder, &self.down_pipeline, &mp.down_3);

                write_kawase(queue, &mp.down_4.buf, w3, h3, 1.0);
                run_pass(encoder, &self.down_pipeline, &mp.down_4);

                write_kawase(queue, &mp.up_3.buf, w4, h4, 1.0);
                run_pass(encoder, &self.up_pipeline, &mp.up_3);

                write_kawase(queue, &mp.up_2.buf, w3, h3, 1.0);
                run_pass(encoder, &self.up_pipeline, &mp.up_2);

                write_kawase(queue, &mp.up_1.buf, w2, h2, 1.0);
                run_pass(encoder, &self.up_pipeline, &mp.up_1);
            }
        }

        let g_lin = if cfg.color == ColorMode::White {
            [1.0, 1.0, 1.0]
        } else {
            [
                srgb_to_linear(glow_rgb_srgb[0]),
                srgb_to_linear(glow_rgb_srgb[1]),
                srgb_to_linear(glow_rgb_srgb[2]),
            ]
        };
        let shadow_col = color_linear_rgba(
            cfg.shadow.color,
            if shadow_on { cfg.shadow.opacity } else { 0.0 },
        );
        let shadow_off = [
            cfg.shadow.offset_x as f32 * s / w,
            cfg.shadow.offset_y as f32 * s / h,
        ];

        let main_u = FxUniform {
            texel_size: [1.0 / w, 1.0 / h],
            shadow_offset_uv: shadow_off,
            shadow_color: shadow_col,
            glow_color: [
                g_lin[0],
                g_lin[1],
                g_lin[2],
                if glow_on {
                    (cfg.glow.intensity * 0.58).clamp(0.0, 1.0)
                } else {
                    0.0
                },
            ],
            outline_color: color_linear_rgba(
                cfg.outline.color,
                if cfg.outline.enabled { 1.0 } else { 0.0 },
            ),
            outline_radius_px: cfg.outline.width * s,
            shadow_sharp: if shadow_sharp { 1.0 } else { 0.0 },
            shadow_blur_norm,
            global_opacity: global_opacity.clamp(0.0, 1.0),
        };
        queue.write_buffer(&self.main_fx_buf, 0, struct_bytes(&main_u));
        draw_composite(
            encoder,
            "kr-main-fx-composite",
            &self.fx_pipeline,
            &self.main_passes.fx_bg,
            target_view,
        );

        if has_sub_shadow {
            if shadow_on && !shadow_sharp {
                let (w1, h1) = dim_div(self.width, self.height, 2);
                let (w2, h2) = dim_div(self.width, self.height, 4);
                let sp = &self.sub_passes;
                write_kawase(queue, &sp.down_alpha.buf, w, h, 0.85);
                run_pass(encoder, &self.down_alpha_pipeline, &sp.down_alpha);

                write_kawase(queue, &sp.down_2.buf, w1, h1, 0.85);
                run_pass(encoder, &self.down_pipeline, &sp.down_2);

                write_kawase(queue, &sp.up_1.buf, w2, h2, 0.9);
                run_pass(encoder, &self.up_pipeline, &sp.up_1);
            }

            let sub_u = FxUniform {
                texel_size: [1.0 / w, 1.0 / h],
                shadow_offset_uv: shadow_off,
                shadow_color: shadow_col,
                glow_color: [0.0; 4],
                outline_color: [0.0; 4],
                outline_radius_px: 0.0,
                shadow_sharp: if shadow_sharp { 1.0 } else { 0.0 },
                shadow_blur_norm: (shadow_blur_norm * 0.7).clamp(0.0, 1.0),
                global_opacity: global_opacity.clamp(0.0, 1.0),
            };
            queue.write_buffer(&self.sub_fx_buf, 0, struct_bytes(&sub_u));
            draw_composite(
                encoder,
                "kr-sub-fx-composite",
                &self.fx_pipeline,
                &self.sub_passes.fx_bg,
                target_view,
            );
        }
    }
}

fn dim_div(w: u32, h: u32, div: u32) -> (f32, f32) {
    ((w / div).max(1) as f32, (h / div).max(1) as f32)
}

fn write_kawase(queue: &wgpu::Queue, buf: &wgpu::Buffer, src_w: f32, src_h: f32, offset: f32) {
    queue.write_buffer(
        buf,
        0,
        struct_bytes(&KawaseUniform {
            half_pixel: [1.0 / src_w, 1.0 / src_h],
            offset,
            _pad: 0.0,
        }),
    );
}

fn run_pass(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    pass_res: &BlurPassResource,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("kr-kawase-pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &pass_res.dst,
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
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &pass_res.bg, &[]);
    pass.draw(0..3, 0..1);
}

fn draw_composite(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    pipeline: &wgpu::RenderPipeline,
    bg: &wgpu::BindGroup,
    target_view: &wgpu::TextureView,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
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
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bg, &[]);
    pass.draw(0..3, 0..1);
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

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn uniform_buf(device: &wgpu::Device, label: &str, size: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn make_fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fs_entry: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs_entry),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn create_target(
    device: &wgpu::Device,
    label: &str,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_targets(
    device: &wgpu::Device,
    mask_format: wgpu::TextureFormat,
    w: u32,
    h: u32,
) -> PyramidTargets {
    let mk_blur =
        |label: &str, div: u32| create_target(device, label, BLUR_FORMAT, w / div, h / div);
    PyramidTargets {
        main_mask: create_target(device, "kr-main-mask", mask_format, w, h),
        main_d1: mk_blur("kr-main-d1", 2),
        main_d2: mk_blur("kr-main-d2", 4),
        main_d3: mk_blur("kr-main-d3", 8),
        main_d4: mk_blur("kr-main-d4", 16),
        main_u3: mk_blur("kr-main-u3", 8),
        main_u2: mk_blur("kr-main-u2", 4),
        main_u1: mk_blur("kr-main-u1", 2),
        sub_mask: create_target(device, "kr-sub-mask", mask_format, w, h),
        sub_d1: mk_blur("kr-sub-d1", 2),
        sub_d2: mk_blur("kr-sub-d2", 4),
        sub_u1: mk_blur("kr-sub-u1", 2),
    }
}

fn make_blur_pass(
    device: &wgpu::Device,
    label: &str,
    bgl: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    src: &wgpu::TextureView,
    dst: &wgpu::TextureView,
) -> BlurPassResource {
    let buf = uniform_buf(device, label, std::mem::size_of::<KawaseUniform>());
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout: bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(src),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: buf.as_entire_binding(),
            },
        ],
    });
    BlurPassResource {
        dst: dst.clone(),
        bg,
        buf,
    }
}

#[allow(clippy::too_many_arguments)]
fn make_fx_bg(
    device: &wgpu::Device,
    label: &str,
    bgl: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    mask: &wgpu::TextureView,
    tight: &wgpu::TextureView,
    mid: &wgpu::TextureView,
    wide: &wgpu::TextureView,
    fx_buf: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout: bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(mask),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(tight),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(mid),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(wide),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: fx_buf.as_entire_binding(),
            },
        ],
    })
}

fn build_passes(
    device: &wgpu::Device,
    kawase_bgl: &wgpu::BindGroupLayout,
    fx_bgl: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    t: &PyramidTargets,
    main_fx_buf: &wgpu::Buffer,
    sub_fx_buf: &wgpu::Buffer,
) -> (MainPasses, SubPasses) {
    let main_passes = MainPasses {
        down_alpha: make_blur_pass(
            device,
            "kr-m-da",
            kawase_bgl,
            sampler,
            &t.main_mask,
            &t.main_d1,
        ),
        down_2: make_blur_pass(
            device, "kr-m-d2", kawase_bgl, sampler, &t.main_d1, &t.main_d2,
        ),
        down_3: make_blur_pass(
            device, "kr-m-d3", kawase_bgl, sampler, &t.main_d2, &t.main_d3,
        ),
        down_4: make_blur_pass(
            device, "kr-m-d4", kawase_bgl, sampler, &t.main_d3, &t.main_d4,
        ),
        up_3: make_blur_pass(
            device, "kr-m-u3", kawase_bgl, sampler, &t.main_d4, &t.main_u3,
        ),
        up_2: make_blur_pass(
            device, "kr-m-u2", kawase_bgl, sampler, &t.main_u3, &t.main_u2,
        ),
        up_1: make_blur_pass(
            device, "kr-m-u1", kawase_bgl, sampler, &t.main_u2, &t.main_u1,
        ),
        fx_bg: make_fx_bg(
            device,
            "kr-main-fx-bg",
            fx_bgl,
            sampler,
            &t.main_mask,
            &t.main_d1,
            &t.main_d2,
            &t.main_u1,
            main_fx_buf,
        ),
    };
    let sub_passes = SubPasses {
        down_alpha: make_blur_pass(
            device,
            "kr-s-da",
            kawase_bgl,
            sampler,
            &t.sub_mask,
            &t.sub_d1,
        ),
        down_2: make_blur_pass(device, "kr-s-d2", kawase_bgl, sampler, &t.sub_d1, &t.sub_d2),
        up_1: make_blur_pass(device, "kr-s-u1", kawase_bgl, sampler, &t.sub_d2, &t.sub_u1),
        fx_bg: make_fx_bg(
            device,
            "kr-sub-fx-bg",
            fx_bgl,
            sampler,
            &t.sub_mask,
            &t.sub_d1,
            &t.sub_d2,
            &t.sub_u1,
            sub_fx_buf,
        ),
    };
    (main_passes, sub_passes)
}
