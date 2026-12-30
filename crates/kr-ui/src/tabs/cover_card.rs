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

        // Render the exact real Notch via `kr_render::SoftwareRenderer`.
        let notch_frame = self
            .notch_preview
            .get_or_insert_with(crate::preview::LiveNotchPreview::new)
            .render(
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

        let avail_w = ui.available_width();
        let notch_draw = notch_frame.as_ref().map(|(tex, size)| {
            let scale = ((avail_w - 40.0).max(120.0) / size.x).min(1.0);
            (tex.id(), *size * scale)
        });
        let notch_h = notch_draw.map_or(0.0, |(_, s)| s.y);
        let stage_h = (notch_h + 58.0).max(196.0);
        let (stage_rect, _) =
            ui.allocate_exact_size(egui::vec2(avail_w, stage_h), egui::Sense::hover());
        paint_stage_gradient(ui, stage_rect, CARD_RADIUS, StageGradKind::Notch);
        if let Some((tex_id, draw_size)) = notch_draw {
            let notch_rect = egui::Rect::from_min_size(
                egui::pos2(stage_rect.center().x - draw_size.x * 0.5, stage_rect.top()),
                draw_size,
            );
            egui::Image::from_texture((tex_id, draw_size)).paint_at(ui, notch_rect);
        }

        let btn_area = stage_rect.shrink(14.0);
        let mut btn_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(btn_area)
                .layout(egui::Layout::right_to_left(egui::Align::BOTTOM)),
        );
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
        if btn_ui
            .add(btn)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            preview_clicked = true;
        }
        ui.painter().rect_stroke(
            stage_rect,
            CARD_RADIUS,
            egui::Stroke::new(1.0, border_hover()),
            egui::StrokeKind::Inside,
        );

        ui.add_space(18.0);
        section_label(ui, tr.cover_card_title, None);
        group_card(ui, |ui| {
            let (tog, rst) = card_toggle_header(
                ui,
                "Enable notch",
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
                    "card_scale",
                    "Notch scale",
                    None,
                    &mut self.cfg.card.scale,
                    0.6..=1.6,
                    Some(0.05),
                    0.6,
                    |v| format!("{v:.2}x"),
                );
                card_row_sep(ui);
                ui.add_enabled_ui(self.cfg.card.blur, |ui| {
                    changed |= card_slider_row_i32(
                        ui,
                        "card_blur_radius",
                        "Blur radius",
                        None,
                        &mut self.cfg.card.blur_radius,
                        0..=32,
                        18,
                        |v| format!("{v} px"),
                    );
                });
                card_row_sep(ui);
                let mut op_pct = self.cfg.card.opacity * 100.0;
                if card_slider_row_f32(
                    ui,
                    "card_opacity",
                    "Notch opacity",
                    None,
                    &mut op_pct,
                    35.0..=100.0,
                    None,
                    78.0,
                    |v| format!("{v:.0}%"),
                ) {
                    self.cfg.card.opacity = op_pct / 100.0;
                    changed = true;
                }
                card_row_sep(ui);
                let mut fr_pct = self.cfg.card.frost * 100.0;
                if card_slider_row_f32(
                    ui,
                    "card_frost",
                    "Frost sheen",
                    None,
                    &mut fr_pct,
                    0.0..=40.0,
                    None,
                    10.0,
                    |v| format!("{v:.0}%"),
                ) {
                    self.cfg.card.frost = fr_pct / 100.0;
                    changed = true;
                }
                card_row_sep(ui);
                ui.add_enabled_ui(!self.cfg.card.always_show, |ui| {
                    changed |= card_slider_row_f32(
                        ui,
                        "card_duration",
                        "Display duration",
                        None,
                        &mut self.cfg.card.duration,
                        2.0..=15.0,
                        Some(0.5),
                        5.0,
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
