use kr_core::updater::{CURRENT_VERSION, ReleaseInfo};

use super::markdown::render_markdown_notes;
use crate::theme::{accent_button_sm, bold_text, ghost_button_sm};

pub(super) enum UpdatePromptAction {
    None,
    Update,
    Changelog,
    Later,
}

pub(super) fn render_update_prompt_modal(
    ui: &mut egui::Ui,
    info: &ReleaseInfo,
    installing: bool,
) -> UpdatePromptAction {
    let mut action = UpdatePromptAction::None;
    let screen = ui.ctx().content_rect();
    egui::Area::new(egui::Id::unique("kr_update_prompt_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ui.ctx(), |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(
                rect,
                0.0,
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 125),
            );
            if resp.clicked() {
                action = UpdatePromptAction::Later;
            }
        });

    let modal_w = (screen.width() - 64.0).clamp(380.0, 440.0);
    egui::Area::new(egui::Id::unique("kr_update_prompt_dialog"))
        .order(egui::Order::Tooltip)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(crate::theme::surface_card())
                .stroke(egui::Stroke::new(1.0, crate::theme::border_hover()))
                .corner_radius(12.0)
                .inner_margin(egui::Margin::symmetric(22, 18))
                .show(ui, |ui| {
                    ui.set_width(modal_w);
                    ui.set_max_width(modal_w);
                    ui.label(bold_text(
                        format!("Update available ({})", info.tag),
                        15.5,
                        crate::theme::text_primary(),
                    ));
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "A new version of Kashi Rhythm is ready to install (v{CURRENT_VERSION} -> {}).",
                            info.tag
                        ))
                        .size(12.5)
                        .color(crate::theme::text_secondary()),
                    );
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if info.asset_url.is_some()
                            && ui
                                .add_enabled_ui(!installing, |ui| {
                                    accent_button_sm(
                                        ui,
                                        if installing {
                                            "Downloading..."
                                        } else {
                                            "Update & Restart"
                                        },
                                    )
                                })
                                .inner
                                .clicked()
                        {
                            action = UpdatePromptAction::Update;
                        }
                        if ghost_button_sm(ui, "View Changelog").clicked() {
                            action = UpdatePromptAction::Changelog;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ghost_button_sm(ui, "Maybe Later").clicked() {
                                action = UpdatePromptAction::Later;
                            }
                        });
                    });
                });
        });
    action
}

pub(super) fn render_changelog_modal(ui: &mut egui::Ui, tag: &str, notes: &str, open: &mut bool) {
    let screen = ui.ctx().content_rect();
    egui::Area::new(egui::Id::unique("kr_changelog_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ui.ctx(), |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(
                rect,
                0.0,
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 125),
            );
            if resp.clicked() {
                *open = false;
            }
        });

    let modal_w = (screen.width() - 64.0).clamp(360.0, 560.0);
    let max_body_h = (screen.height() - 180.0).clamp(180.0, 420.0);

    egui::Area::new(egui::Id::unique("kr_changelog_dialog"))
        .order(egui::Order::Tooltip)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(crate::theme::surface_card())
                .stroke(egui::Stroke::new(1.0, crate::theme::border_hover()))
                .corner_radius(12.0)
                .inner_margin(egui::Margin::symmetric(22, 18))
                .show(ui, |ui| {
                    ui.set_width(modal_w);
                    ui.set_max_width(modal_w);
                    ui.allocate_ui_with_layout(
                        egui::vec2(modal_w, 26.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.label(bold_text(
                                format!("Changelog ({tag})"),
                                15.5,
                                crate::theme::text_primary(),
                            ));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ghost_button_sm(ui, "Close").clicked() {
                                        *open = false;
                                    }
                                },
                            );
                        },
                    );
                    ui.add_space(10.0);
                    egui::ScrollArea::vertical()
                        .max_height(max_body_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_max_width(modal_w - 8.0);
                            render_markdown_notes(ui, notes);
                        });
                });
        });
}
