use std::time::{Duration, Instant};

use kr_core::config::ColorMode;
use kr_core::ipc::{TrackSyncInfo, read_track_sync};

use crate::SettingsApp;
use crate::tabs::visual_tiles::load_ss_cover_wash;
use crate::theme::{
    CARD_RADIUS, accent, accent_2, bold_text, border_hover, card_row, card_row_sep, card_row_stack,
    card_slider_row_f32, card_slider_row_i32, card_toggle_header, color_row, ghost_button_sm,
    group_card, mix_color, segmented_bar, segmented_bar_sm,
};

fn cached_track_sync(
    ctx: &egui::Context,
    data_dir: &std::path::Path,
    title: &str,
    artist: &str,
    cover_rev: u64,
) -> Option<TrackSyncInfo> {
    if title.trim().is_empty() {
        return None;
    }
    let cache_id = egui::Id::unique("kr_fx_track_sync");
    let cached = ctx
        .data(|d| d.get_temp::<(u64, Instant, Option<TrackSyncInfo>)>(cache_id))
        .filter(|(rev, at, info)| {
            *rev == cover_rev && (info.is_some() || at.elapsed() < Duration::from_secs(2))
        });
    if let Some((_, _, info)) = cached {
        return info;
    }
    let info = read_track_sync(data_dir).filter(|info| {
        info.title.trim().eq_ignore_ascii_case(title.trim())
            && info.artist.trim().eq_ignore_ascii_case(artist.trim())
            && !info.lines.is_empty()
    });
    ctx.data_mut(|d| d.insert_temp(cache_id, (cover_rev, Instant::now(), info.clone())));
    info
}

fn surrounding_lyrics(
    info: &TrackSyncInfo,
    pos_secs: f64,
) -> (Option<String>, String, Option<String>) {
    let mut active = 0usize;
    for (i, (t, _)) in info.lines.iter().enumerate() {
        if *t <= pos_secs + 0.1 {
            active = i;
        } else {
            break;
        }
    }
    let past = active
        .checked_sub(1)
        .and_then(|i| info.lines.get(i))
        .map(|(_, s)| s.clone());
    let now = info.lines[active].1.clone();
    let next = info.lines.get(active + 1).map(|(_, s)| s.clone());
    (past, now, next)
}

impl SettingsApp {
    pub fn render_text_fx(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;

        let raw_title = self
            .now_playing
            .title
            .as_deref()
            .filter(|s| !s.trim().is_empty());
        let raw_artist = self
            .now_playing
            .artist
            .as_deref()
            .filter(|s| !s.trim().is_empty());
        let title = raw_title.unwrap_or("Kashi Rhythm");
        let meta_label = match (raw_artist, raw_title) {
            (Some(a), Some(t)) => format!("{a} - {t}"),
            _ => "Live text FX preview".to_owned(),
        };

        let sync = raw_title.and_then(|t| {
            cached_track_sync(
                ui.ctx(),
                &self.data_dir,
                t,
                raw_artist.unwrap_or(""),
                self.now_playing.cover_rev,
            )
        });
        let (past_line, sample_line, next_line) = if let Some(ref info) = sync {
            surrounding_lyrics(info, self.now_playing.live_position_secs())
        } else {
            (None, title.to_owned(), None)
        };

        let fx_tex = self.text_fx_preview.render(
            ui.ctx(),
            &self.cfg,
            &sample_line,
            self.now_playing.cover_bytes.as_deref(),
            self.now_playing.cover_rev,
        );
        let cover_wash = load_ss_cover_wash(
            ui.ctx(),
            self.now_playing.cover_bytes.as_deref(),
            self.now_playing.cover_rev,
        );

        let avail = ui.available_width();
        let body_h = ui.available_height().max(220.0);
        let split = avail >= 660.0;
        let gap = 18.0;

        let render_left = |ui: &mut egui::Ui, app: &mut SettingsApp, changed: &mut bool| {
            let bg_mode = app.fx_stage_bg;
            let (stage_fill, meta_col, context_col) = match bg_mode {
                1 => (
                    egui::Color32::from_rgb(0x48, 0x4D, 0x57),
                    egui::Color32::from_rgb(0xE8, 0xEB, 0xF0),
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 132),
                ),
                2 => (
                    egui::Color32::from_rgb(0x10, 0x10, 0x14),
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 205),
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 118),
                ),
                3 => (
                    mix_color(egui::Color32::from_rgb(0xF2, 0xF2, 0xF7), accent(), 0.08),
                    egui::Color32::from_rgb(0x2B, 0x2B, 0x33),
                    egui::Color32::from_rgba_unmultiplied(17, 17, 20, 118),
                ),
                _ => (
                    mix_color(egui::Color32::from_rgb(0x0C, 0x0C, 0x10), accent_2(), 0.58),
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 215),
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 136),
                ),
            };
            egui::Frame::new()
                .fill(stage_fill)
                .stroke(egui::Stroke::new(1.0, border_hover()))
                .corner_radius(CARD_RADIUS)
                .inner_margin(egui::Margin::same(18))
                .show(ui, |ui| {
                    let inner_w = ui.available_width();
                    ui.set_width(inner_w);
                    ui.set_min_height(178.0);
                    if bg_mode == 0
                        && let Some(tex) = &cover_wash
                    {
                        let hero_h_id = egui::Id::unique("kr_fx_hero_h");
                        let prev_hero_h = ui
                            .ctx()
                            .data(|d| d.get_temp::<f32>(hero_h_id))
                            .unwrap_or(214.0);
                        let outer_min = ui.cursor().min - egui::vec2(18.0, 18.0);
                        let full_rect = egui::Rect::from_min_size(
                            outer_min,
                            egui::vec2(inner_w + 36.0, prev_hero_h),
                        );
                        egui::Image::from_texture((tex.id(), full_rect.size()))
                            .corner_radius(CARD_RADIUS)
                            .paint_at(ui, full_rect);
                        ui.painter().rect_stroke(
                            full_rect,
                            CARD_RADIUS,
                            egui::Stroke::new(1.0, border_hover()),
                            egui::StrokeKind::Inside,
                        );
                    }

                    // Keep track meta left and compact 4-option stage switcher on one right-aligned line.
                    let sw_id = egui::Id::unique("kr_fx_bg_sw_w");
                    let prev_sw_w = ui
                        .ctx()
                        .data(|d| d.get_temp::<f32>(sw_id))
                        .unwrap_or(184.0)
                        .clamp(120.0, inner_w * 0.85);
                    let row_left = ui.cursor().left();
                    let row_right = row_left + inner_w;
                    let top = ui.cursor().top();
                    let row_h = 26.0;
                    let meta_w = (inner_w - prev_sw_w - 8.0).max(40.0);

                    let meta_max = egui::Rect::from_min_size(
                        egui::pos2(row_left, top),
                        egui::vec2(meta_w, row_h),
                    );
                    let mut meta_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(meta_max)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    meta_ui.add(
                        egui::Label::new(
                            egui::RichText::new(&meta_label).size(11.5).color(meta_col),
                        )
                        .truncate(),
                    );

                    let sw_x = (row_right - prev_sw_w).max(row_left + meta_w + 8.0);
                    let sw_max = egui::Rect::from_min_max(
                        egui::pos2(sw_x, top),
                        egui::pos2(row_right, top + row_h),
                    );
                    let mut sw_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(sw_max)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    segmented_bar_sm(
                        &mut sw_ui,
                        &mut app.fx_stage_bg,
                        &[
                            (0u8, "Album"),
                            (1u8, "Stage"),
                            (2u8, "Dark"),
                            (3u8, "Light"),
                        ],
                    );
                    let actual_sw_w = sw_ui.min_rect().width();
                    if (actual_sw_w - prev_sw_w).abs() > 1.0 {
                        ui.ctx().data_mut(|d| d.insert_temp(sw_id, actual_sw_w));
                        ui.ctx().request_repaint();
                    }
                    ui.allocate_space(egui::vec2(inner_w, row_h));

                    ui.add_space(26.0);
                    ui.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        if let Some(ref past) = past_line {
                            ui.add(
                                egui::Label::new(bold_text(
                                    past,
                                    14.0,
                                    context_col.gamma_multiply(0.75),
                                ))
                                .truncate(),
                            );
                        }
                        if let Some((tex, size)) = &fx_tex {
                            let scale = (ui.available_width() / size.x).min(1.0);
                            ui.add(egui::Image::new((tex.id(), *size * scale)));
                        }
                        if let Some(ref next) = next_line {
                            ui.add(egui::Label::new(bold_text(next, 14.0, context_col)).truncate());
                        }
                    });
                    ui.add_space(24.0);
                    let hero_h_id = egui::Id::unique("kr_fx_hero_h");
                    let actual_h = ui.min_rect().height() + 36.0;
                    let prev_h = ui
                        .ctx()
                        .data(|d| d.get_temp::<f32>(hero_h_id))
                        .unwrap_or(0.0);
                    if (actual_h - prev_h).abs() > 1.0 {
                        ui.ctx().data_mut(|d| d.insert_temp(hero_h_id, actual_h));
                        ui.ctx().request_repaint();
                    }
                });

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
            ui.add_space(24.0);
        };

        if split {
            let left_w = ((avail - gap) * 0.455).floor();
            let right_w = avail - gap - left_w;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(left_w, body_h),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_width(left_w);
                        render_left(ui, self, &mut changed);
                    },
                );
                ui.add_space(gap);
                ui.allocate_ui_with_layout(
                    egui::vec2(right_w, body_h),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_width(right_w);
                        ui.set_height(body_h);
                        egui::ScrollArea::vertical()
                            .id_salt("kr_text_fx_right")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width((right_w - 10.0).max(160.0));
                                render_right(ui, self, &mut changed);
                            });
                    },
                );
            });
        } else {
            egui::ScrollArea::vertical()
                .id_salt("kr_text_fx_stack")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    render_left(ui, self, &mut changed);
                    ui.add_space(14.0);
                    render_right(ui, self, &mut changed);
                });
        }

        if changed {
            self.mark_dirty();
        }
    }
}
