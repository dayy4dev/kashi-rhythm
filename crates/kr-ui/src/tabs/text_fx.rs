use kr_core::config::ColorMode;

use crate::SettingsApp;
use crate::tabs::visual_tiles::load_ss_cover_wash;
use crate::theme::{
    CARD_RADIUS, accent, accent_2, border_hover, card_row, card_row_sep, card_row_stack,
    card_slider_row_f32, card_slider_row_i32, card_toggle_header, color_row, ghost_button_sm,
    group_card, mix_color, segmented_bar, text_primary,
};

impl SettingsApp {
    pub fn render_text_fx(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;

        let title = self
            .now_playing
            .title
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Kashi Rhythm");
        let meta_label = match self
            .now_playing
            .artist
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            Some(a) if self.now_playing.title.is_some() => format!("{a} - {title}"),
            _ => "Live text FX preview".to_owned(),
        };
        let fx_tex = self.text_fx_preview.render(
            ui.ctx(),
            &self.cfg,
            title,
            self.now_playing.cover_bytes.as_deref(),
            self.now_playing.cover_rev,
        );
        let cover_wash = load_ss_cover_wash(
            ui.ctx(),
            self.now_playing.cover_bytes.as_deref(),
            self.now_playing.cover_rev,
        );

        let avail = ui.available_width();
        let split = avail >= 660.0;
        let gap = 18.0;

        let render_left = |ui: &mut egui::Ui, app: &mut SettingsApp, changed: &mut bool| {
            let bg_mode = app.fx_stage_bg;
            let (stage_fill, meta_col) = match bg_mode {
                1 => (
                    egui::Color32::from_rgb(0x48, 0x4D, 0x57),
                    egui::Color32::from_rgb(0xE8, 0xEB, 0xF0),
                ),
                2 => (
                    egui::Color32::from_rgb(0x10, 0x10, 0x14),
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 200),
                ),
                3 => (
                    mix_color(egui::Color32::from_rgb(0xF2, 0xF2, 0xF7), accent(), 0.08),
                    egui::Color32::from_rgb(0x2B, 0x2B, 0x33),
                ),
                _ => (
                    mix_color(egui::Color32::from_rgb(0x0C, 0x0C, 0x10), accent_2(), 0.55),
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 215),
                ),
            };
            let frame_resp = egui::Frame::new()
                .fill(stage_fill)
                .stroke(egui::Stroke::new(1.0, border_hover()))
                .corner_radius(CARD_RADIUS)
                .inner_margin(egui::Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(170.0);
                    let full_rect = ui.max_rect().expand(18.0);
                    if bg_mode == 0
                        && let Some(tex) = &cover_wash
                    {
                        let clip = ui.painter().with_clip_rect(full_rect);
                        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                        clip.image(tex.id(), full_rect, uv, egui::Color32::WHITE);
                        ui.painter().rect_stroke(
                            full_rect.expand(1.5),
                            CARD_RADIUS + 1.0,
                            egui::Stroke::new(3.0, crate::theme::bg_base()),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().rect_stroke(
                            full_rect,
                            CARD_RADIUS,
                            egui::Stroke::new(1.0, border_hover()),
                            egui::StrokeKind::Inside,
                        );
                    }
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&meta_label).size(11.5).color(meta_col),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            segmented_bar(
                                ui,
                                &mut app.fx_stage_bg,
                                &[
                                    (0u8, "Album"),
                                    (1u8, "Stage"),
                                    (2u8, "Dark"),
                                    (3u8, "Light"),
                                ],
                            );
                        });
                    });
                    ui.add_space(26.0);
                    ui.vertical_centered(|ui| {
                        if let Some((tex, size)) = &fx_tex {
                            let scale = (ui.available_width() / size.x).min(1.0);
                            ui.add(egui::Image::new((tex.id(), *size * scale)));
                        }
                    });
                    ui.add_space(22.0);
                });
            let _ = frame_resp;

            ui.add_space(14.0);
            group_card(ui, |ui| {
                card_row(ui, "Text color mode", None, |ui| {
                    if ghost_button_sm(ui, tr.reset).clicked() {
                        app.confirm_action = Some(crate::ConfirmAction::ResetTextColor);
                    }
                });
                card_row_sep(ui);
                card_row_stack(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        *changed |= segmented_bar(
                            ui,
                            &mut app.cfg.color,
                            &[
                                (ColorMode::Album, "Album colors"),
                                (ColorMode::White, "White"),
                                (ColorMode::Custom, "Custom"),
                            ],
                        );
                        if app.cfg.color == ColorMode::Custom {
                            *changed |= color_row(ui, &mut app.cfg.text_color);
                        }
                    });
                });
            });
            let _ = text_primary();
        };

        let render_right = |ui: &mut egui::Ui, app: &mut SettingsApp, changed: &mut bool| {
            group_card(ui, |ui| {
                let (tog, rst) = card_toggle_header(
                    ui,
                    tr.shadow_title,
                    None,
                    &mut app.cfg.shadow.enabled,
                    tr.reset,
                );
                *changed |= tog;
                if rst {
                    app.confirm_action = Some(crate::ConfirmAction::ResetShadow);
                }
                card_row_sep(ui);
                ui.add_enabled_ui(app.cfg.shadow.enabled, |ui| {
                    let mut pct = app.cfg.shadow.opacity * 100.0;
                    if card_slider_row_f32(ui, "Opacity", None, &mut pct, 0.0..=100.0, None, |v| {
                        format!("{v:.0}%")
                    }) {
                        app.cfg.shadow.opacity = pct / 100.0;
                        *changed = true;
                    }
                    card_row_sep(ui);
                    *changed |= card_slider_row_f32(
                        ui,
                        "Blur",
                        None,
                        &mut app.cfg.shadow.blur,
                        0.0..=2.0,
                        None,
                        |v| format!("{v:.2}"),
                    );
                    card_row_sep(ui);
                    *changed |= card_slider_row_i32(
                        ui,
                        "Offset X",
                        None,
                        &mut app.cfg.shadow.offset_x,
                        -16..=16,
                        |v| format!("{v} px"),
                    );
                    card_row_sep(ui);
                    *changed |= card_slider_row_i32(
                        ui,
                        "Offset Y",
                        None,
                        &mut app.cfg.shadow.offset_y,
                        -16..=16,
                        |v| format!("{v} px"),
                    );
                    card_row_sep(ui);
                    card_row(ui, "Color", None, |ui| {
                        *changed |= color_row(ui, &mut app.cfg.shadow.color);
                    });
                });
            });

            ui.add_space(14.0);
            group_card(ui, |ui| {
                let (tog, rst) = card_toggle_header(
                    ui,
                    tr.glow_title,
                    None,
                    &mut app.cfg.glow.enabled,
                    tr.reset,
                );
                *changed |= tog;
                if rst {
                    app.confirm_action = Some(crate::ConfirmAction::ResetGlow);
                }
                card_row_sep(ui);
                ui.add_enabled_ui(app.cfg.glow.enabled, |ui| {
                    let mut pct = app.cfg.glow.intensity * 100.0;
                    if card_slider_row_f32(
                        ui,
                        "Intensity",
                        None,
                        &mut pct,
                        0.0..=200.0,
                        None,
                        |v| format!("{v:.0}%"),
                    ) {
                        app.cfg.glow.intensity = pct / 100.0;
                        *changed = true;
                    }
                });
            });

            ui.add_space(14.0);
            group_card(ui, |ui| {
                let (tog, rst) = card_toggle_header(
                    ui,
                    tr.outline_title,
                    None,
                    &mut app.cfg.outline.enabled,
                    tr.reset,
                );
                *changed |= tog;
                if rst {
                    app.confirm_action = Some(crate::ConfirmAction::ResetOutline);
                }
                card_row_sep(ui);
                ui.add_enabled_ui(app.cfg.outline.enabled, |ui| {
                    *changed |= card_slider_row_f32(
                        ui,
                        "Width",
                        None,
                        &mut app.cfg.outline.width,
                        0.5..=4.0,
                        None,
                        |v| format!("{v:.2} px"),
                    );
                    card_row_sep(ui);
                    card_row(ui, "Color", None, |ui| {
                        *changed |= color_row(ui, &mut app.cfg.outline.color);
                    });
                });
            });

            ui.add_space(14.0);
            group_card(ui, |ui| {
                let (tog, rst) = card_toggle_header(
                    ui,
                    "Text Depth (3D)",
                    None,
                    &mut app.cfg.depth.enabled,
                    tr.reset,
                );
                *changed |= tog;
                if rst {
                    app.confirm_action = Some(crate::ConfirmAction::ResetDepth);
                }
                card_row_sep(ui);
                ui.add_enabled_ui(app.cfg.depth.enabled, |ui| {
                    *changed |= card_slider_row_i32(
                        ui,
                        "Layers",
                        None,
                        &mut app.cfg.depth.layers,
                        1..=8,
                        |v| format!("{v} px"),
                    );
                    card_row_sep(ui);
                    *changed |= card_slider_row_i32(
                        ui,
                        "Step X",
                        None,
                        &mut app.cfg.depth.offset_x,
                        -4..=4,
                        |v| format!("{v} px"),
                    );
                    card_row_sep(ui);
                    *changed |= card_slider_row_i32(
                        ui,
                        "Step Y",
                        None,
                        &mut app.cfg.depth.offset_y,
                        -4..=4,
                        |v| format!("{v} px"),
                    );
                    card_row_sep(ui);
                    card_row(ui, "Color", None, |ui| {
                        *changed |= color_row(ui, &mut app.cfg.depth.color);
                    });
                });
            });
        };

        if split {
            let left_w = ((avail - gap) * 0.455).floor();
            let right_w = avail - gap - left_w;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(left_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_width(left_w);
                        render_left(ui, self, &mut changed);
                    },
                );
                ui.add_space(gap);
                ui.allocate_ui_with_layout(
                    egui::vec2(right_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_width(right_w);
                        render_right(ui, self, &mut changed);
                    },
                );
            });
        } else {
            render_left(ui, self, &mut changed);
            ui.add_space(14.0);
            render_right(ui, self, &mut changed);
        }

        if changed {
            self.mark_dirty();
        }
    }
}
