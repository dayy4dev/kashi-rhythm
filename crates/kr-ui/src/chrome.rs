use std::time::{Duration, Instant};

use crate::theme::{
    SIDEBAR_WIDTH, accent, accent_btn, accent_button, bg_base, bold_text, border_focus,
    border_subtle, card_row, danger_ghost_button_sm, danger_text, draw_app_icon, draw_nav_icon,
    ghost_button, group_card, group_card_pad, hairline, is_dark, nav_active_bg, nav_hover,
    section_label, section_label_with, status_err_dot, status_ok_dot, status_warn_dot,
    surface_sidebar, text_muted, text_primary, text_secondary,
};
use crate::{ConfirmAction, SettingsApp, Tab};

impl SettingsApp {
    pub(crate) fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("kr_sidebar")
            .exact_size(SIDEBAR_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(surface_sidebar())
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ui, |ui| {
                let panel_rect = ui.max_rect();
                let side_right = panel_rect.right() - 0.5;
                ui.painter().line_segment(
                    [
                        egui::pos2(side_right, panel_rect.top()),
                        egui::pos2(side_right, panel_rect.bottom()),
                    ],
                    egui::Stroke::new(1.0, border_subtle()),
                );
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 12,
                        right: 12,
                        top: 14,
                        bottom: 12,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let brand_resp = ui.horizontal(|ui| {
                            ui.add_space(4.0);
                            draw_app_icon(ui, 28.0);
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.label(bold_text("Kashi Rhythm", 13.5, text_primary()));
                                ui.label(
                                    egui::RichText::new("Settings")
                                        .size(11.0)
                                        .color(text_muted()),
                                );
                            });
                        });
                        let drag = ui.interact(
                            brand_resp.response.rect,
                            egui::Id::unique("kr_sidebar_drag"),
                            egui::Sense::drag(),
                        );
                        if drag.drag_started_by(egui::PointerButton::Primary) {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }

                        ui.add_space(12.0);

                        let card_h_id = egui::Id::unique("kr_np_card_height");
                        let prev_h = ui
                            .ctx()
                            .data(|d| d.get_temp::<f32>(card_h_id))
                            .unwrap_or(114.0);
                        let nav_max_h = (ui.available_height() - prev_h - 10.0).max(120.0);

                        egui::ScrollArea::vertical()
                            .id_salt("kr_nav_scroll")
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                            )
                            .max_height(nav_max_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let groups: &[(&str, &[Tab])] = &[
                                    (
                                        "Appearance",
                                        &[Tab::General, Tab::TextFx, Tab::Language, Tab::CoverCard],
                                    ),
                                    (
                                        "Playback",
                                        &[Tab::ScreenSaver, Tab::Sources, Tab::Integrations],
                                    ),
                                    ("System", &[Tab::Zones, Tab::CyberLogs]),
                                ];
                                for &(group_name, group_tabs) in groups {
                                    ui.horizontal(|ui| {
                                        ui.add_space(10.0);
                                        ui.label(bold_text(group_name, 11.0, text_muted()));
                                    });
                                    ui.add_space(3.0);
                                    for &tab in group_tabs {
                                        let active = self.tab == tab;
                                        let label = self.tab_title(tab);
                                        let desired = egui::vec2(ui.available_width(), 32.0);
                                        let (rect, resp) =
                                            ui.allocate_exact_size(desired, egui::Sense::click());
                                        let activated = resp.clicked()
                                            || (resp.has_focus()
                                                && ui.input(|i| {
                                                    i.key_pressed(egui::Key::Enter)
                                                        || i.key_pressed(egui::Key::Space)
                                                }));
                                        let p = ui.painter();
                                        if active {
                                            p.rect_filled(rect, 9.0, nav_active_bg());
                                        } else if resp.hovered() {
                                            p.rect_filled(rect, 9.0, nav_hover());
                                        }
                                        if crate::theme::show_focus_ring(&resp) {
                                            p.rect_stroke(
                                                rect,
                                                9.0,
                                                egui::Stroke::new(1.5, border_focus()),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                        let icon_rect = egui::Rect::from_center_size(
                                            egui::pos2(rect.left() + 19.0, rect.center().y),
                                            egui::vec2(24.0, 24.0),
                                        );
                                        let (icon_bg, icon_fg) = if active {
                                            let a = if is_dark() { accent() } else { accent_btn() };
                                            let bg = egui::Color32::from_rgba_unmultiplied(
                                                a.r(),
                                                a.g(),
                                                a.b(),
                                                if is_dark() { 42 } else { 30 },
                                            );
                                            (bg, a)
                                        } else if resp.hovered() {
                                            (nav_active_bg(), text_primary())
                                        } else {
                                            (egui::Color32::TRANSPARENT, text_muted())
                                        };
                                        p.rect_filled(icon_rect, 7.0, icon_bg);
                                        draw_nav_icon(
                                            p,
                                            icon_rect.center(),
                                            tab.icon_idx(),
                                            icon_fg,
                                        );

                                        let fg = if active || resp.hovered() {
                                            text_primary()
                                        } else {
                                            text_secondary()
                                        };
                                        let font = if active {
                                            egui::FontId::new(
                                                13.0,
                                                egui::FontFamily::Name("bold".into()),
                                            )
                                        } else {
                                            egui::FontId::proportional(13.0)
                                        };
                                        p.text(
                                            egui::pos2(rect.left() + 39.0, rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            label,
                                            font,
                                            fg,
                                        );
                                        let _ =
                                            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                        if activated {
                                            self.tab = tab;
                                        }
                                        ui.add_space(2.0);
                                    }
                                    ui.add_space(8.0);
                                }
                            });

                        ui.add_space(10.0);
                        let (np_fb, measured_h) = self.now_playing.show(ui, &self.data_dir);
                        if let Some((msg, err)) = np_fb {
                            self.status = msg;
                            self.status_error = err;
                        }
                        let clamped_h = measured_h.clamp(80.0, 160.0);
                        if (clamped_h - prev_h).abs() > 0.5 {
                            ui.ctx().data_mut(|d| d.insert_temp(card_h_id, clamped_h));
                            ui.ctx().request_repaint();
                        }
                    });
            });
    }

    pub(crate) fn render_footer(&mut self, ui: &mut egui::Ui, tr: crate::i18n::Strings) {
        egui::Panel::bottom("kr_footer")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(bg_base()))
            .show(ui, |ui| {
                hairline(ui);
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(28, 12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let dot_color = if self.status_error {
                                status_err_dot()
                            } else if self.dirty_since.is_some() {
                                status_warn_dot()
                            } else {
                                status_ok_dot()
                            };
                            let (dot_rect, _) =
                                ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 3.2, dot_color);
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(self.status.as_str())
                                        .color(if self.status_error {
                                            danger_text()
                                        } else {
                                            text_muted()
                                        })
                                        .size(12.0),
                                )
                                .truncate(),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    if accent_button(ui, tr.save_apply).clicked() {
                                        self.save_now();
                                    }
                                    if ghost_button(ui, tr.reset_defaults).clicked() {
                                        self.confirm_action = Some(ConfirmAction::ResetDefaults);
                                    }
                                },
                            );
                        });
                    });
            });
    }

    pub(crate) fn render_cyber_logs_tab(&mut self, ui: &mut egui::Ui, tr: crate::i18n::Strings) {
        let mut changed = false;
        let mut feedback = None;
        section_label(ui, "Updates", None);
        group_card(ui, |ui| {
            let res = self.updates.show(ui, &mut self.cfg.auto_update_check);
            changed = res.0;
            feedback = res.1;
        });
        if changed {
            self.mark_dirty();
        }
        if let Some((msg, err)) = feedback {
            self.status = msg;
            self.status_error = err;
        }
        #[cfg(windows)]
        {
            ui.add_space(18.0);
            section_label(ui, "Startup", None);
            group_card(ui, |ui| {
                let mut enabled = kr_platform::windows::overlay::is_auto_start_enabled();
                if crate::theme::card_toggle_row(
                    ui,
                    &mut enabled,
                    "Run on Startup",
                    Some("Launch Kashi Rhythm automatically when you sign in to Windows."),
                ) {
                    match kr_platform::windows::overlay::set_auto_start_enabled(enabled) {
                        Ok(()) => {
                            self.cfg.auto_start = enabled;
                            self.mark_dirty();
                            self.status = if enabled {
                                "Run on Startup enabled".to_owned()
                            } else {
                                "Run on Startup disabled".to_owned()
                            };
                            self.status_error = false;
                        }
                        Err(err) => {
                            self.status = err;
                            self.status_error = true;
                        }
                    }
                }
            });
        }
        ui.add_space(18.0);
        let mut log_refresh = false;
        let mut log_copy = false;
        let mut log_clear = false;
        section_label_with(ui, tr.logs_title, |ui| {
            if crate::theme::danger_ghost_button_sm(ui, "Clear Log").clicked() {
                log_clear = true;
            }
            if crate::theme::ghost_button_sm(ui, "Copy Log Path").clicked() {
                log_copy = true;
            }
            if crate::theme::ghost_button_sm(ui, "Refresh").clicked() {
                log_refresh = true;
            }
        });
        if log_refresh {
            self.logs_panel.refresh_logs(&self.data_dir);
        }
        if log_copy {
            let p = kr_core::logs::log_path(&self.data_dir);
            ui.ctx().copy_text(p.display().to_string());
            self.status = "Log path copied".to_owned();
            self.status_error = false;
        }
        if log_clear {
            self.confirm_action = Some(ConfirmAction::ClearLogs);
        }
        group_card_pad(ui, |ui| {
            self.logs_panel.show_body(ui, &self.data_dir);
        });
        ui.add_space(18.0);
        let cache_dir = self.data_dir.join("cache");
        let cache_id = egui::Id::unique("kr_cache_stats");
        let (cached_count, cached_bytes) = ui
            .ctx()
            .data(|d| d.get_temp::<(Instant, usize, u64)>(cache_id))
            .filter(|(at, _, _)| at.elapsed() < Duration::from_secs(3))
            .map(|(_, c, b)| (c, b))
            .unwrap_or_else(|| {
                let (c, b) = kr_core::lyrics::cache::cache_stats(&cache_dir);
                ui.ctx()
                    .data_mut(|d| d.insert_temp(cache_id, (Instant::now(), c, b)));
                (c, b)
            });
        section_label(ui, "Lyrics Cache", None);
        let size_kb = cached_bytes as f64 / 1024.0;
        let summary = if cached_count == 0 {
            "Tracks are fetched fresh next time they play. Cache is empty.".to_owned()
        } else {
            format!(
                "Tracks are fetched fresh next time they play. {cached_count} cached track(s) ({size_kb:.1} KB)"
            )
        };
        group_card(ui, |ui| {
            card_row(
                ui,
                "Delete all cached lyrics and translations",
                Some(&summary),
                |ui| {
                    if ui
                        .add_enabled_ui(cached_count > 0, |ui| {
                            danger_ghost_button_sm(ui, "Clear Lyrics Cache")
                        })
                        .inner
                        .clicked()
                    {
                        self.confirm_action = Some(ConfirmAction::ClearLyricsCache);
                    }
                },
            );
        });
        ui.add_space(18.0);
        self.uninstall.show_card(ui);
    }
}
