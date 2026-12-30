use std::path::PathBuf;

use kr_core::backup::{BackupBundle, DEFAULT_BACKUP_FILE};

use crate::SettingsApp;
use crate::theme::{
    CONTROL_RADIUS, accent_button, accent_button_sm, apply_visuals, bold_text, border_subtle,
    card_row_custom_left, card_row_sep, card_row_stack, danger_ghost_button,
    danger_ghost_button_sm, danger_text, ghost_button, ghost_button_sm, group_card, note_bg,
    status_badge, text_muted, text_primary,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum PresetDialog {
    #[default]
    None,
    SaveAs {
        name: String,
        error: Option<String>,
        switch_after: Option<String>,
    },
    ConfirmOverwrite {
        name: String,
        switch_after: Option<String>,
    },
    ConfirmDelete {
        name: String,
    },
    Rename {
        old: String,
        new_name: String,
        error: Option<String>,
    },
    ConfirmSwitch {
        target: String,
    },
    ConfirmSwitchCustom {
        target: String,
    },
    ExportBackup {
        path: String,
        error: Option<String>,
    },
    ImportBackup {
        path: String,
        error: Option<String>,
    },
}

fn inline_prompt_frame(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(12.0);
    egui::Frame::new()
        .fill(note_bg())
        .stroke(egui::Stroke::new(1.0, border_subtle()))
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 10.0);
                add_contents(ui);
            });
        });
}

impl SettingsApp {
    pub(crate) fn active_preset_dirty(&self) -> bool {
        self.active_preset
            .as_deref()
            .is_some_and(|name| !self.presets.matches_config(name, &self.cfg))
    }

    fn apply_preset(&mut self, name: &str, ctx: &egui::Context) {
        let Some(mut loaded) = self.presets.get_config(name) else {
            return;
        };
        let dark_changed = loaded.settings_dark != self.cfg.settings_dark;
        loaded.translation.llm_endpoint = self.cfg.translation.llm_endpoint.clone();
        loaded.translation.llm_mode = self.cfg.translation.llm_mode;
        loaded.translation.llm_model = self.cfg.translation.llm_model.clone();
        loaded.translation.llm_key_rev = self.cfg.translation.llm_key_rev;
        loaded.translation.llm_saved_models = self.cfg.translation.llm_saved_models.clone();
        self.cfg = loaded;
        self.discord_icon_draft = self.cfg.discord.small_image_url.clone();
        self.tr_llm_ui.sync_from_settings(&self.cfg.translation);
        if dark_changed {
            apply_visuals(ctx, self.cfg.settings_dark);
        }
        self.active_preset = Some(name.to_owned());
        self.save_now();
        self.status = format!("Applied preset \"{name}\"");
        self.status_error = false;
    }

    fn save_preset_as(&mut self, name: &str, status_verb: &str) -> bool {
        if let Err(err) = self.presets.save_preset(name, &self.cfg) {
            self.status = err;
            self.status_error = true;
            return false;
        }
        if let Err(err) = self.presets.save_atomic(&self.presets_path) {
            self.status = format!("Preset save failed: {err}");
            self.status_error = true;
            return false;
        }
        self.active_preset = Some(name.to_owned());
        self.status = format!("{status_verb} preset \"{name}\"");
        self.status_error = false;
        true
    }

    pub(crate) fn render_presets_card(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr();
        let preset_names = self.presets.names();
        let has_active = self
            .active_preset
            .as_deref()
            .is_some_and(|name| self.presets.presets.contains_key(name));
        let is_dirty = has_active && self.active_preset_dirty();

        group_card(ui, |ui| {
            card_row_custom_left(
                ui,
                |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(bold_text(tr.presets, 13.5, text_primary()));
                        if is_dirty {
                            status_badge(ui, "Modified");
                        }
                    });
                    ui.label(
                        egui::RichText::new(
                            "Switch between saved configurations or update the active one.",
                        )
                        .size(11.5)
                        .color(text_muted()),
                    );
                },
                |ui| {
                    let default_backup = self
                        .data_dir
                        .join(DEFAULT_BACKUP_FILE)
                        .display()
                        .to_string();
                    let selected_label = match self.active_preset.as_deref() {
                        Some(name) if is_dirty => format!("{name} *"),
                        Some(name) => name.to_owned(),
                        None => "Custom".to_owned(),
                    };
                    egui::ComboBox::from_id_salt("presets_combo")
                        .selected_text(selected_label)
                        .width(142.0)
                        .show_ui(ui, |ui| {
                            if preset_names.is_empty() {
                                ui.label(
                                    egui::RichText::new(
                                        "No saved presets yet. Click Save As... to create one.",
                                    )
                                    .color(text_muted())
                                    .italics(),
                                );
                            } else {
                                for name in &preset_names {
                                    let selected =
                                        self.active_preset.as_deref() == Some(name.as_str());
                                    if ui.selectable_label(selected, name).clicked() && !selected {
                                        if is_dirty {
                                            self.preset_dialog = PresetDialog::ConfirmSwitch {
                                                target: name.clone(),
                                            };
                                        } else if !has_active {
                                            self.preset_dialog =
                                                PresetDialog::ConfirmSwitchCustom {
                                                    target: name.clone(),
                                                };
                                        } else {
                                            self.apply_preset(name, ui.ctx());
                                        }
                                    }
                                }
                            }
                        });
                    if ghost_button_sm(ui, "Save As...").clicked() {
                        self.preset_dialog = PresetDialog::SaveAs {
                            name: String::new(),
                            error: None,
                            switch_after: None,
                        };
                    }
                    if ghost_button_sm(ui, "Export").clicked() {
                        self.preset_dialog = PresetDialog::ExportBackup {
                            path: default_backup.clone(),
                            error: None,
                        };
                    }
                    if ghost_button_sm(ui, "Import").clicked() {
                        self.preset_dialog = PresetDialog::ImportBackup {
                            path: default_backup,
                            error: None,
                        };
                    }
                },
            );

            let has_dialog = !matches!(self.preset_dialog, PresetDialog::None);
            if has_active || has_dialog {
                card_row_sep(ui);
                card_row_stack(ui, |ui| {
                    if has_active {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                            if ui
                                .add_enabled_ui(is_dirty, |ui| accent_button_sm(ui, "Update"))
                                .inner
                                .clicked()
                                && let Some(active) = self.active_preset.clone()
                            {
                                self.save_preset_as(&active, "Updated");
                            }
                            if ui
                                .add_enabled_ui(is_dirty, |ui| ghost_button_sm(ui, "Revert"))
                                .inner
                                .clicked()
                                && let Some(active) = self.active_preset.clone()
                            {
                                self.apply_preset(&active, ui.ctx());
                                self.status = format!("Reverted to preset \"{active}\"");
                            }
                            if ghost_button_sm(ui, "Rename").clicked()
                                && let Some(active) = self.active_preset.clone()
                            {
                                self.preset_dialog = PresetDialog::Rename {
                                    old: active.clone(),
                                    new_name: active,
                                    error: None,
                                };
                            }
                            if danger_ghost_button_sm(ui, "Delete").clicked()
                                && let Some(active) = self.active_preset.clone()
                            {
                                self.preset_dialog = PresetDialog::ConfirmDelete { name: active };
                            }
                        });
                    }
                    self.render_preset_dialog(ui);
                });
            }
        });
    }

    fn render_preset_dialog(&mut self, ui: &mut egui::Ui) {
        let mut next_dialog: Option<PresetDialog> = None;

        match self.preset_dialog.clone() {
            PresetDialog::None => {}
            PresetDialog::SaveAs {
                mut name,
                error,
                switch_after,
            } => {
                inline_prompt_frame(ui, |ui| {
                    let heading = if let Some(ref target) = switch_after {
                        format!("Save current settings before switching to \"{target}\":")
                    } else {
                        "Save current configuration as a new preset:".to_owned()
                    };
                    ui.label(
                        egui::RichText::new(heading)
                            .size(12.5)
                            .color(text_primary()),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut name)
                                .desired_width(220.0)
                                .hint_text("New preset name"),
                        );
                        let submit_key =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let save_clicked = accent_button(ui, "Save").clicked() || submit_key;
                        if save_clicked {
                            let trimmed = name.trim().to_owned();
                            if trimmed.is_empty() {
                                next_dialog = Some(PresetDialog::SaveAs {
                                    name,
                                    error: Some("Preset name cannot be empty".to_owned()),
                                    switch_after,
                                });
                            } else if self.presets.presets.contains_key(&trimmed) {
                                next_dialog = Some(PresetDialog::ConfirmOverwrite {
                                    name: trimmed,
                                    switch_after,
                                });
                            } else if self.save_preset_as(&trimmed, "Saved") {
                                if let Some(target) = switch_after {
                                    self.apply_preset(&target, ui.ctx());
                                }
                                next_dialog = Some(PresetDialog::None);
                            }
                        } else if ghost_button(ui, "Cancel").clicked() {
                            next_dialog = Some(PresetDialog::None);
                        } else {
                            next_dialog = Some(PresetDialog::SaveAs {
                                name,
                                error,
                                switch_after,
                            });
                        }
                    });
                    if let Some(PresetDialog::SaveAs {
                        error: Some(ref msg),
                        ..
                    }) = next_dialog
                    {
                        ui.label(egui::RichText::new(msg).size(12.0).color(danger_text()));
                    }
                });
            }
            PresetDialog::ConfirmOverwrite { name, switch_after } => {
                inline_prompt_frame(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Preset \"{name}\" already exists. Overwrite it?"
                        ))
                        .size(12.5)
                        .color(text_primary()),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        if accent_button(ui, "Overwrite").clicked() {
                            if self.save_preset_as(&name, "Overwrote") {
                                if let Some(target) = switch_after {
                                    self.apply_preset(&target, ui.ctx());
                                }
                                next_dialog = Some(PresetDialog::None);
                            }
                        } else if ghost_button(ui, "Cancel").clicked() {
                            next_dialog = Some(PresetDialog::None);
                        }
                    });
                });
            }
            PresetDialog::ConfirmDelete { name } => {
                inline_prompt_frame(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!("Delete preset \"{name}\"?"))
                            .size(12.5)
                            .color(text_primary()),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        if danger_ghost_button(ui, "Delete").clicked() {
                            if self.presets.delete(&name) {
                                if let Err(err) = self.presets.save_atomic(&self.presets_path) {
                                    self.status = format!("Preset delete failed: {err}");
                                    self.status_error = true;
                                } else {
                                    if self.active_preset.as_deref() == Some(name.as_str()) {
                                        self.active_preset = None;
                                    }
                                    self.status = format!("Deleted preset \"{name}\"");
                                    self.status_error = false;
                                }
                            }
                            next_dialog = Some(PresetDialog::None);
                        } else if ghost_button(ui, "Cancel").clicked() {
                            next_dialog = Some(PresetDialog::None);
                        }
                    });
                });
            }
            PresetDialog::Rename {
                old,
                mut new_name,
                error,
            } => {
                inline_prompt_frame(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!("Rename preset \"{old}\":"))
                            .size(12.5)
                            .color(text_primary()),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut new_name)
                                .desired_width(220.0)
                                .hint_text("New name"),
                        );
                        let submit_key =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let confirm = accent_button(ui, "Rename").clicked() || submit_key;
                        if confirm {
                            match self.presets.rename(&old, &new_name) {
                                Ok(renamed) => {
                                    if let Err(err) = self.presets.save_atomic(&self.presets_path) {
                                        self.status = format!("Preset rename failed: {err}");
                                        self.status_error = true;
                                    } else {
                                        if self.active_preset.as_deref() == Some(old.as_str()) {
                                            self.active_preset = Some(renamed.clone());
                                        }
                                        self.status =
                                            format!("Renamed preset \"{old}\" to \"{renamed}\"");
                                        self.status_error = false;
                                    }
                                    next_dialog = Some(PresetDialog::None);
                                }
                                Err(msg) => {
                                    next_dialog = Some(PresetDialog::Rename {
                                        old,
                                        new_name,
                                        error: Some(msg),
                                    });
                                }
                            }
                        } else if ghost_button(ui, "Cancel").clicked() {
                            next_dialog = Some(PresetDialog::None);
                        } else {
                            next_dialog = Some(PresetDialog::Rename {
                                old,
                                new_name,
                                error,
                            });
                        }
                    });
                    if let Some(PresetDialog::Rename {
                        error: Some(ref msg),
                        ..
                    }) = next_dialog
                    {
                        ui.label(egui::RichText::new(msg).size(12.0).color(danger_text()));
                    }
                });
            }
            PresetDialog::ConfirmSwitch { target } => {
                let current = self
                    .active_preset
                    .clone()
                    .unwrap_or_else(|| "current preset".to_owned());
                inline_prompt_frame(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Save changes to \"{current}\" before switching to \"{target}\"?"
                        ))
                        .size(12.5)
                        .color(text_primary()),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        if accent_button(ui, "Save & Switch").clicked() {
                            let saved_ok = if let Some(active) = self.active_preset.clone() {
                                self.save_preset_as(&active, "Updated")
                            } else {
                                true
                            };
                            if saved_ok {
                                self.apply_preset(&target, ui.ctx());
                                next_dialog = Some(PresetDialog::None);
                            }
                        } else if ghost_button(ui, "Discard & Switch").clicked() {
                            self.apply_preset(&target, ui.ctx());
                            next_dialog = Some(PresetDialog::None);
                        } else if ghost_button(ui, "Cancel").clicked() {
                            next_dialog = Some(PresetDialog::None);
                        }
                    });
                });
            }
            PresetDialog::ConfirmSwitchCustom { target } => {
                inline_prompt_frame(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Your current custom settings are not saved as a preset. Save them before switching to \"{target}\"?"
                        ))
                        .size(12.5)
                        .color(text_primary()),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        if accent_button(ui, "Save As & Switch").clicked() {
                            next_dialog = Some(PresetDialog::SaveAs {
                                name: String::new(),
                                error: None,
                                switch_after: Some(target),
                            });
                        } else if ghost_button(ui, "Discard & Switch").clicked() {
                            self.apply_preset(&target, ui.ctx());
                            next_dialog = Some(PresetDialog::None);
                        } else if ghost_button(ui, "Cancel").clicked() {
                            next_dialog = Some(PresetDialog::None);
                        }
                    });
                });
            }
            PresetDialog::ExportBackup { mut path, error } => {
                inline_prompt_frame(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Export config and all presets to a JSON file:")
                            .size(12.5)
                            .color(text_primary()),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut path)
                            .desired_width(ui.available_width())
                            .margin(egui::Margin::symmetric(8, 5))
                            .hint_text("Path to backup JSON file"),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    let cur_error = if resp.changed() { None } else { error };
                    if let Some(ref err) = cur_error {
                        ui.label(egui::RichText::new(err).size(11.5).color(danger_text()));
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        if accent_button(ui, "Save Backup").clicked() || enter {
                            let target = PathBuf::from(path.trim());
                            if path.trim().is_empty() {
                                next_dialog = Some(PresetDialog::ExportBackup {
                                    path,
                                    error: Some("Backup path cannot be empty.".to_owned()),
                                });
                            } else {
                                match BackupBundle::save_to_path(&target, &self.cfg, &self.presets)
                                {
                                    Ok(()) => {
                                        self.status = format!("Exported backup to {}", path.trim());
                                        self.status_error = false;
                                        next_dialog = Some(PresetDialog::None);
                                    }
                                    Err(err) => {
                                        next_dialog = Some(PresetDialog::ExportBackup {
                                            path,
                                            error: Some(err),
                                        });
                                    }
                                }
                            }
                        } else if ghost_button(ui, "Cancel").clicked() || esc {
                            next_dialog = Some(PresetDialog::None);
                        } else {
                            next_dialog = Some(PresetDialog::ExportBackup {
                                path,
                                error: cur_error,
                            });
                        }
                    });
                });
            }
            PresetDialog::ImportBackup { mut path, error } => {
                inline_prompt_frame(ui, |ui| {
                    ui.label(
                        egui::RichText::new(
                            "Import config and presets from a JSON backup (replaces current settings):",
                        )
                        .size(12.5)
                        .color(text_primary()),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut path)
                            .desired_width(ui.available_width())
                            .margin(egui::Margin::symmetric(8, 5))
                            .hint_text("Path to backup JSON file"),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    let cur_error = if resp.changed() { None } else { error };
                    if let Some(ref err) = cur_error {
                        ui.label(egui::RichText::new(err).size(11.5).color(danger_text()));
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        if accent_button(ui, "Restore Backup").clicked() || enter {
                            let source = PathBuf::from(path.trim());
                            if path.trim().is_empty() {
                                next_dialog = Some(PresetDialog::ImportBackup {
                                    path,
                                    error: Some("Backup path cannot be empty.".to_owned()),
                                });
                            } else {
                                match BackupBundle::load_from_path(&source) {
                                    Ok((new_cfg, new_presets)) => {
                                        let preset_count = new_presets.presets.len();
                                        if let Err(err) =
                                            new_presets.save_atomic(&self.presets_path)
                                        {
                                            next_dialog = Some(PresetDialog::ImportBackup {
                                                path,
                                                error: Some(format!(
                                                    "Failed to save imported presets: {err}"
                                                )),
                                            });
                                        } else {
                                            self.presets = new_presets;
                                            let mut restored = new_cfg;
                                            restored.translation.llm_key_rev =
                                                self.cfg.translation.llm_key_rev;
                                            self.cfg = restored;
                                            self.discord_icon_draft =
                                                self.cfg.discord.small_image_url.clone();
                                            self.tr_llm_ui
                                                .sync_from_settings(&self.cfg.translation);
                                            apply_visuals(ui.ctx(), self.cfg.settings_dark);
                                            self.active_preset =
                                                self.presets.find_matching(&self.cfg);
                                            self.save_now();
                                            self.status =
                                                format!("Restored backup ({preset_count} presets)");
                                            self.status_error = false;
                                            next_dialog = Some(PresetDialog::None);
                                        }
                                    }
                                    Err(err) => {
                                        next_dialog = Some(PresetDialog::ImportBackup {
                                            path,
                                            error: Some(err),
                                        });
                                    }
                                }
                            }
                        } else if ghost_button(ui, "Cancel").clicked() || esc {
                            next_dialog = Some(PresetDialog::None);
                        } else {
                            next_dialog = Some(PresetDialog::ImportBackup {
                                path,
                                error: cur_error,
                            });
                        }
                    });
                });
            }
        }

        if let Some(dialog) = next_dialog {
            self.preset_dialog = dialog;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_dialog_defaults_to_none() {
        assert!(matches!(PresetDialog::default(), PresetDialog::None));
    }

    #[test]
    fn preset_store_rename_and_match_behavior() {
        let mut store = kr_core::presets::PresetStore::default();
        let cfg = kr_core::config::Config::default();
        store.save_preset("Default", &cfg).expect("save preset");
        assert_eq!(store.find_matching(&cfg).as_deref(), Some("Default"));
        assert!(store.rename("Default", "Clean").is_ok());
        assert_eq!(store.find_matching(&cfg).as_deref(), Some("Clean"));
    }
}
