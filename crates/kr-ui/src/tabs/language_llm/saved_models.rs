use kr_core::config::{LlmApiMode, LlmSavedModel, TranslationSettings};
use kr_core::lyrics::providers::normalize_llm_endpoint;

use crate::theme::{
    CONTROL_RADIUS, accent_button_sm, bg_base, border_subtle, danger_ghost_button_sm, danger_text,
    form_row, ghost_button_sm, status_badge, text_muted, text_primary,
};

use super::{ModelsStatus, TestStatus, TranslationLlmUiState, find_preset};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) enum SavedModelDialog {
    #[default]
    None,
    SaveAs {
        name: String,
        error: Option<String>,
    },
    Rename {
        index: usize,
        new_name: String,
        error: Option<String>,
    },
    ConfirmDelete {
        index: usize,
    },
}

fn prompt_frame(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    egui::Frame::new()
        .fill(bg_base())
        .stroke(egui::Stroke::new(1.0, border_subtle()))
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                add_contents(ui);
            });
        });
}

impl TranslationLlmUiState {
    pub(super) fn open_save_model_dialog(&mut self) {
        self.model_menu_open = false;
        self.saved_dialog = SavedModelDialog::SaveAs {
            name: self.model_draft.trim().to_owned(),
            error: None,
        };
    }

    pub(super) fn saved_model_dirty(&self, settings: &TranslationSettings) -> bool {
        let Some(idx) = self.active_saved_idx else {
            return false;
        };
        let Some(saved) = settings.llm_saved_models.get(idx) else {
            return false;
        };
        let ep_now = normalize_llm_endpoint(&self.endpoint_draft)
            .unwrap_or_else(|_| self.endpoint_draft.trim().to_owned());
        saved.endpoint != ep_now
            || saved.model != self.model_draft.trim()
            || LlmApiMode::from_code(&saved.mode) != self.mode_draft
    }

    pub(super) fn render_saved_models(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut TranslationSettings,
    ) -> bool {
        let mut changed = false;
        if let Some(idx) = self.active_saved_idx
            && idx >= settings.llm_saved_models.len()
        {
            self.active_saved_idx = None;
        }
        let active_idx = self.active_saved_idx;
        let has_active = active_idx.is_some();
        let is_dirty = self.saved_model_dirty(settings);
        let normalized_ep = normalize_llm_endpoint(&self.endpoint_draft).ok();
        let can_save_current = !self.model_draft.trim().is_empty() && normalized_ep.is_some();

        form_row(ui, "Saved models", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                let selected_label = match active_idx.and_then(|i| settings.llm_saved_models.get(i))
                {
                    Some(m) if is_dirty => format!("{} *", m.display_name()),
                    Some(m) => m.display_name().to_owned(),
                    None if settings.llm_saved_models.is_empty() => "None saved".to_owned(),
                    None => "Custom".to_owned(),
                };
                let mut picked_idx: Option<usize> = None;
                let combo_w = ui.available_width().clamp(120.0, 190.0);
                egui::ComboBox::from_id_salt("llm_saved_models_combo")
                    .selected_text(selected_label)
                    .width(combo_w)
                    .show_ui(ui, |ui| {
                        if settings.llm_saved_models.is_empty() {
                            ui.label(
                                egui::RichText::new(
                                    "No saved models yet. Click Save As... to add one.",
                                )
                                .color(text_muted())
                                .italics(),
                            );
                        } else {
                            for (idx, saved) in settings.llm_saved_models.iter().enumerate() {
                                let selected = active_idx == Some(idx);
                                if ui
                                    .selectable_label(selected, saved.display_name())
                                    .clicked()
                                {
                                    picked_idx = Some(idx);
                                }
                            }
                        }
                    });
                if let Some(idx) = picked_idx
                    && let Some(saved) = settings.llm_saved_models.get(idx).cloned()
                {
                    let ep = normalize_llm_endpoint(&saved.endpoint)
                        .unwrap_or_else(|_| saved.endpoint.trim().to_owned());
                    let mode = LlmApiMode::from_code(&saved.mode);
                    let model = saved.model.trim().to_owned();
                    self.endpoint_draft = ep.clone();
                    self.mode_draft = mode;
                    self.model_draft = model.clone();
                    self.custom_mode = find_preset(&ep).is_none();
                    self.active_saved_idx = Some(idx);
                    self.model_menu_open = false;
                    self.fetched_models.clear();
                    self.models_status = ModelsStatus::Idle;
                    self.test_status = TestStatus::Idle;
                    if normalize_llm_endpoint(&ep).is_ok() && !model.is_empty() {
                        settings.llm_endpoint = ep;
                        settings.llm_mode = mode;
                        settings.llm_model = model;
                        changed = true;
                    }
                }

                if ui
                    .add_enabled_ui(is_dirty && can_save_current, |ui| {
                        accent_button_sm(ui, "Update")
                    })
                    .inner
                    .clicked()
                    && let Some(idx) = active_idx
                    && let Some(ep) = normalized_ep.clone()
                    && let Some(entry) = settings.llm_saved_models.get_mut(idx)
                {
                    entry.endpoint = ep;
                    entry.mode = self.mode_draft.as_str().to_owned();
                    entry.model = self.model_draft.trim().to_owned();
                    changed = true;
                }

                if ui
                    .add_enabled_ui(can_save_current, |ui| ghost_button_sm(ui, "Save As..."))
                    .inner
                    .clicked()
                {
                    self.open_save_model_dialog();
                }

                if ui
                    .add_enabled_ui(has_active, |ui| ghost_button_sm(ui, "Rename"))
                    .inner
                    .clicked()
                    && let Some(idx) = active_idx
                    && let Some(entry) = settings.llm_saved_models.get(idx)
                {
                    self.saved_dialog = SavedModelDialog::Rename {
                        index: idx,
                        new_name: entry.display_name().to_owned(),
                        error: None,
                    };
                }

                if ui
                    .add_enabled_ui(has_active, |ui| danger_ghost_button_sm(ui, "Delete"))
                    .inner
                    .clicked()
                    && let Some(idx) = active_idx
                {
                    self.saved_dialog = SavedModelDialog::ConfirmDelete { index: idx };
                }

                if is_dirty {
                    status_badge(ui, "Modified");
                }
            });
        });

        changed |= self.render_saved_model_dialog(ui, settings);
        changed
    }

    fn render_saved_model_dialog(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut TranslationSettings,
    ) -> bool {
        let mut changed = false;
        let mut next_dialog: Option<SavedModelDialog> = None;

        match self.saved_dialog.clone() {
            SavedModelDialog::None => {}
            SavedModelDialog::SaveAs { mut name, error } => {
                prompt_frame(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Save current model as:")
                            .size(12.0)
                            .color(text_primary()),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut name)
                            .desired_width(ui.available_width().min(320.0))
                            .margin(egui::Margin::symmetric(8, 5))
                            .hint_text("e.g. OpenCode Fast"),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    let cur_error = if resp.changed() { None } else { error };
                    if let Some(ref err) = cur_error {
                        ui.label(egui::RichText::new(err).size(11.5).color(danger_text()));
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if accent_button_sm(ui, "Save").clicked() || enter {
                            let trimmed = name.trim();
                            let model_trimmed = self.model_draft.trim();
                            let ep_opt = normalize_llm_endpoint(&self.endpoint_draft).ok();
                            if trimmed.is_empty() {
                                next_dialog = Some(SavedModelDialog::SaveAs {
                                    name,
                                    error: Some("Name cannot be empty.".to_owned()),
                                });
                            } else if model_trimmed.is_empty() || ep_opt.is_none() {
                                next_dialog = Some(SavedModelDialog::SaveAs {
                                    name,
                                    error: Some("Set a valid endpoint and model first.".to_owned()),
                                });
                            } else if settings
                                .llm_saved_models
                                .iter()
                                .any(|m| m.display_name().eq_ignore_ascii_case(trimmed))
                            {
                                next_dialog = Some(SavedModelDialog::SaveAs {
                                    name,
                                    error: Some("A saved model with this name exists.".to_owned()),
                                });
                            } else if let Some(ep) = ep_opt {
                                settings.llm_saved_models.push(LlmSavedModel {
                                    name: trimmed.to_owned(),
                                    model: model_trimmed.to_owned(),
                                    endpoint: ep,
                                    mode: self.mode_draft.as_str().to_owned(),
                                });
                                self.active_saved_idx = Some(settings.llm_saved_models.len() - 1);
                                changed = true;
                                next_dialog = Some(SavedModelDialog::None);
                            }
                        } else if ghost_button_sm(ui, "Cancel").clicked() || esc {
                            next_dialog = Some(SavedModelDialog::None);
                        } else {
                            next_dialog = Some(SavedModelDialog::SaveAs {
                                name,
                                error: cur_error,
                            });
                        }
                    });
                });
            }
            SavedModelDialog::Rename {
                index,
                mut new_name,
                error,
            } => {
                prompt_frame(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Rename saved model:")
                            .size(12.0)
                            .color(text_primary()),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut new_name)
                            .desired_width(ui.available_width().min(320.0))
                            .margin(egui::Margin::symmetric(8, 5)),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    let cur_error = if resp.changed() { None } else { error };
                    if let Some(ref err) = cur_error {
                        ui.label(egui::RichText::new(err).size(11.5).color(danger_text()));
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if accent_button_sm(ui, "Rename").clicked() || enter {
                            let trimmed = new_name.trim();
                            if trimmed.is_empty() {
                                next_dialog = Some(SavedModelDialog::Rename {
                                    index,
                                    new_name,
                                    error: Some("Name cannot be empty.".to_owned()),
                                });
                            } else if settings.llm_saved_models.iter().enumerate().any(|(i, m)| {
                                i != index && m.display_name().eq_ignore_ascii_case(trimmed)
                            }) {
                                next_dialog = Some(SavedModelDialog::Rename {
                                    index,
                                    new_name,
                                    error: Some("A saved model with this name exists.".to_owned()),
                                });
                            } else if let Some(entry) = settings.llm_saved_models.get_mut(index) {
                                entry.name = trimmed.to_owned();
                                changed = true;
                                next_dialog = Some(SavedModelDialog::None);
                            } else {
                                next_dialog = Some(SavedModelDialog::None);
                            }
                        } else if ghost_button_sm(ui, "Cancel").clicked() || esc {
                            next_dialog = Some(SavedModelDialog::None);
                        } else {
                            next_dialog = Some(SavedModelDialog::Rename {
                                index,
                                new_name,
                                error: cur_error,
                            });
                        }
                    });
                });
            }
            SavedModelDialog::ConfirmDelete { index } => {
                let target_name = settings
                    .llm_saved_models
                    .get(index)
                    .map(|m| m.display_name().to_owned())
                    .unwrap_or_default();
                prompt_frame(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!("Delete saved model \"{target_name}\"?"))
                            .size(12.0)
                            .color(text_primary()),
                    );
                    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if danger_ghost_button_sm(ui, "Delete").clicked() {
                            if index < settings.llm_saved_models.len() {
                                settings.llm_saved_models.remove(index);
                                self.active_saved_idx = None;
                                changed = true;
                            }
                            next_dialog = Some(SavedModelDialog::None);
                        } else if ghost_button_sm(ui, "Cancel").clicked() || esc {
                            next_dialog = Some(SavedModelDialog::None);
                        }
                    });
                });
            }
        }

        if let Some(dialog) = next_dialog {
            self.saved_dialog = dialog;
        }
        changed
    }
}
