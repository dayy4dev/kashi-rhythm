use crate::SettingsApp;
use crate::theme::{
    CARD_RADIUS, StageGradKind, border_hover, card_row_sep, card_slider_row_f32,
    card_slider_row_i32, card_toggle_header, card_toggle_row, group_card, paint_stage_gradient,
    section_label,
};

impl SettingsApp {
    pub fn render_cover_card(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let mut changed = false;
        let mut preview_clicked = false;

        let title = self
            .now_playing
            .title
            .as_deref()
            .unwrap_or("Nothing playing");
        let artist = self
            .now_playing
            .artist
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("Play music to preview real track");

        // Render the exact real Dynamic Island Notch via `kr_render::SoftwareRenderer`.
        let notch_frame = self.notch_preview.render(
            ui.ctx(),
            &self.cfg,
            title,
            artist,
            self.now_playing.cover_bytes.as_deref(),
            self.now_playing.cover_rev,
            self.now_playing.position_secs,
            self.now_playing.duration_secs.max(1.0),
            self.now_playing.playing,
        );
        if self.now_playing.playing {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(80));
        }

        let stage_h_id = egui::Id::unique("kr_notch_stage_h");
        let prev_stage_h = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(stage_h_id))
            .unwrap_or(196.0);
        egui::Frame::new()
            .corner_radius(CARD_RADIUS)
            .inner_margin(egui::Margin {
                left: 20,
                right: 20,
                top: 0,
                bottom: 14,
            })
            .show(ui, |ui| {
                let inner_w = ui.available_width();
                ui.set_width(inner_w);
                ui.set_min_height(182.0);
                let full_rect = egui::Rect::from_min_size(
                    ui.cursor().min - egui::vec2(20.0, 0.0),
                    egui::vec2(inner_w + 40.0, prev_stage_h),
                );
                paint_stage_gradient(ui, full_rect, CARD_RADIUS, StageGradKind::Notch);
                ui.vertical_centered(|ui| {
                    if let Some((tex, size)) = notch_frame {
                        let scale = (ui.available_width() / size.x).min(1.0);
                        ui.add(egui::Image::new((tex.id(), size * scale)));
                    }
                });
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::BOTTOM), |ui| {
                    let btn = egui::Button::new(
                        egui::RichText::new("Preview Notch on Screen")
                            .size(11.5)
                            .color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 24))
                    .stroke(egui::Stroke::new(
                        1.0,
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 52),
                    ))
                    .corner_radius(7.0)
                    .min_size(egui::vec2(0.0, 27.0));
                    if ui
                        .add(btn)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        preview_clicked = true;
                    }
                });
                ui.painter().rect_stroke(
                    full_rect,
                    CARD_RADIUS,
                    egui::Stroke::new(1.0, border_hover()),
                    egui::StrokeKind::Inside,
                );
                let actual_h = ui.min_rect().height() + 14.0;
                if (actual_h - prev_stage_h).abs() > 1.0 {
                    ui.ctx().data_mut(|d| d.insert_temp(stage_h_id, actual_h));
                    ui.ctx().request_repaint();
                }
            });

        ui.add_space(18.0);
        section_label(ui, "Dynamic Island Notch", None);
        group_card(ui, |ui| {
            let (tog, rst) = card_toggle_header(
                ui,
                "Enable Dynamic Island notch",
                None,
                &mut self.cfg.card.enabled,
                tr.reset,
            );
            changed |= tog;
            if rst {
                self.confirm_action = Some(crate::ConfirmAction::ResetCoverCard);
            }
            card_row_sep(ui);

            ui.add_enabled_ui(self.cfg.card.enabled, |ui| {
                changed |= card_toggle_row(
                    ui,
                    &mut self.cfg.card.blur,
                    "Frosted blur",
                    Some("Blur album artwork behind the notch card."),
                );
                card_row_sep(ui);
                changed |= card_toggle_row(
                    ui,
                    &mut self.cfg.card.always_show,
                    "Always show while music is active",
                    Some("Keep the notch card pinned instead of auto-hiding."),
                );
                card_row_sep(ui);
                changed |= card_slider_row_f32(
                    ui,
                    "Notch scale",
                    None,
                    &mut self.cfg.card.scale,
                    0.6..=1.6,
                    Some(0.05),
                    |v| format!("{v:.2}x"),
                );
                card_row_sep(ui);
                ui.add_enabled_ui(self.cfg.card.blur, |ui| {
                    changed |= card_slider_row_i32(
                        ui,
                        "Blur radius",
                        None,
                        &mut self.cfg.card.blur_radius,
                        0..=32,
                        |v| format!("{v} px"),
                    );
                });
                card_row_sep(ui);
                let mut op_pct = self.cfg.card.opacity * 100.0;
                if card_slider_row_f32(
                    ui,
                    "Card opacity",
                    None,
                    &mut op_pct,
                    35.0..=100.0,
                    None,
                    |v| format!("{v:.0}%"),
                ) {
                    self.cfg.card.opacity = op_pct / 100.0;
                    changed = true;
                }
                card_row_sep(ui);
                let mut fr_pct = self.cfg.card.frost * 100.0;
                if card_slider_row_f32(
                    ui,
                    "Frost sheen",
                    None,
                    &mut fr_pct,
                    0.0..=40.0,
                    None,
                    |v| format!("{v:.0}%"),
                ) {
                    self.cfg.card.frost = fr_pct / 100.0;
                    changed = true;
                }
                card_row_sep(ui);
                ui.add_enabled_ui(!self.cfg.card.always_show, |ui| {
                    changed |= card_slider_row_f32(
                        ui,
                        "Display duration",
                        None,
                        &mut self.cfg.card.duration,
                        2.0..=15.0,
                        Some(0.5),
                        |v| format!("{v:.1} s"),
                    );
                });
            });
        });

        if changed {
            self.mark_dirty();
        }
        if preview_clicked {
            self.trigger_preview();
        }
    }
}
