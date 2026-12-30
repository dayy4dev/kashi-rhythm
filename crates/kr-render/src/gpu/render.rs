use glyphon::{Attrs, Color, Family, Metrics, Resolution, Shaping, TextArea, TextBounds, Weight};
use kr_core::config::{ColorMode, Position};

use super::{WgpuRenderer, fmt_time};
use crate::{FrameInput, Renderer};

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

            let main_rgb = if cfg.color == ColorMode::Custom {
                cfg.text_color
            } else {
                kr_core::config::RgbColor::WHITE
            };
            // Main lyric line alone enters main_mask so glow/outline never bleed onto ruby or translation.
            let main_areas = vec![TextArea {
                buffer: &self.main_buffer,
                left,
                top,
                scale: 1.0,
                bounds,
                default_color: Color::rgba(main_rgb.r, main_rgb.g, main_rgb.b, 255),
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

            let glow_rgb = if cfg.color == ColorMode::Custom {
                [
                    cfg.text_color.r as f32 / 255.0,
                    cfg.text_color.g as f32 / 255.0,
                    cfg.text_color.b as f32 / 255.0,
                ]
            } else {
                self.notch.accent_rgb()
            };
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
        }

        if let Some(ref notch_in) = input.notch
            && input.config.card.enabled
        {
            let cfg = input.config;
            let s = cfg.card.scale * self.scale_factor;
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
            }
        }

        self.atlas.trim();
        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(output);
        self.frame_count += 1;
        Ok(())
    }
}
