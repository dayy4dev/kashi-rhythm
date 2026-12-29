use std::path::{Path, PathBuf};
use std::process::Command;

use crate::theme::{
    accent_button, danger_ghost_button, ghost_button, section_card_with_desc, text_muted,
    text_primary, text_secondary, themed_checkbox,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Default)]
pub(crate) struct UninstallState {
    pub(crate) modal_open: bool,
    pub(crate) remove_data: bool,
}

impl UninstallState {
    pub(crate) fn show_card(&mut self, ui: &mut egui::Ui) {
        section_card_with_desc(
            ui,
            "Uninstall",
            Some(
                "Remove Kashi Rhythm from this computer. You can choose whether to keep your saved settings and presets.",
            ),
            |ui| {
                let installed = find_uninstaller().is_some();
                let hint = if installed {
                    "Runs the Windows uninstaller for Kashi Rhythm."
                } else {
                    "Removes this portable executable and optional startup entry."
                };
                ui.label(egui::RichText::new(hint).size(11.5).color(text_muted()));
                ui.add_space(10.0);
                if danger_ghost_button(ui, "Uninstall Kashi Rhythm").clicked() {
                    self.remove_data = false;
                    self.modal_open = true;
                }
            },
        );
    }

    pub(crate) fn handle_escape(&mut self) -> bool {
        if self.modal_open {
            self.modal_open = false;
            return true;
        }
        false
    }

    pub(crate) fn show_modal(&mut self, ui: &mut egui::Ui, data_dir: &Path) -> Option<String> {
        if !self.modal_open {
            return None;
        }
        let screen = ui.ctx().content_rect();
        egui::Area::new(egui::Id::unique("kr_uninstall_backdrop"))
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
                    self.modal_open = false;
                }
            });

        let mut close = false;
        let mut confirm = false;
        egui::Area::new(egui::Id::unique("kr_uninstall_dialog"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(crate::theme::surface_card())
                    .stroke(egui::Stroke::new(1.0, crate::theme::border_hover()))
                    .corner_radius(12.0)
                    .inner_margin(egui::Margin::symmetric(22, 18))
                    .show(ui, |ui| {
                        ui.set_width(390.0);
                        ui.label(
                            egui::RichText::new("Uninstall Kashi Rhythm?")
                                .size(15.5)
                                .color(text_primary()),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(
                                "Choose whether to keep your personal settings, presets, game zones, and cached lyrics.",
                            )
                            .size(12.5)
                            .color(text_secondary()),
                        );
                        ui.add_space(12.0);
                        themed_checkbox(
                            ui,
                            &mut self.remove_data,
                            "Also delete saved data (%APPDATA%\\KashiRhythm)",
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(if self.remove_data {
                                "All settings, presets, caches, and logs will be permanently deleted."
                            } else {
                                "Your settings and presets will be kept safe if you reinstall later."
                            })
                            .size(11.5)
                            .color(text_muted()),
                        );
                        ui.add_space(16.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if accent_button(ui, "Uninstall").clicked() {
                                confirm = true;
                            }
                            if ghost_button(ui, "Cancel").clicked() {
                                close = true;
                            }
                        });
                    });
            });

        if close {
            self.modal_open = false;
            return None;
        }
        if confirm {
            self.modal_open = false;
            if self.remove_data {
                let _ = kr_platform::current_platform()
                    .delete_secret(kr_core::config::LLM_API_KEY_SECRET);
            }
            match launch_uninstall(data_dir, self.remove_data) {
                Ok(()) => {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    std::process::exit(0);
                }
                Err(err) => return Some(err),
            }
        }
        None
    }
}

fn find_uninstaller() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let candidate = dir.join("unins000.exe");
    candidate.is_file().then_some(candidate)
}

#[cfg(windows)]
fn launch_uninstall(data_dir: &Path, remove_data: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    if let Some(unins) = find_uninstaller() {
        let flag = if remove_data {
            "/REMOVE_DATA=1"
        } else {
            "/KEEP_DATA=1"
        };
        Command::new(unins)
            .arg(flag)
            .spawn()
            .map_err(|e| format!("Failed to start uninstaller: {e}"))?;
        return Ok(());
    }

    let exe = std::env::current_exe().map_err(|e| format!("Failed to locate executable: {e}"))?;
    let exe_esc = exe.to_string_lossy().replace('\'', "''");
    let data_esc = data_dir.to_string_lossy().replace('\'', "''");
    let del_data = if remove_data {
        format!(
            "if (Test-Path -LiteralPath '{data_esc}') {{ Remove-Item -LiteralPath '{data_esc}' -Recurse -Force -ErrorAction SilentlyContinue }}; "
        )
    } else {
        String::new()
    };
    let script = format!(
        "Start-Sleep -Milliseconds 1500; \
         Get-Process -Name 'kashi-rhythm' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; \
         Start-Sleep -Milliseconds 400; \
         Remove-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'KashiRhythm' -ErrorAction SilentlyContinue; \
         {del_data}\
         Remove-Item -LiteralPath '{exe_esc}' -Force -ErrorAction SilentlyContinue"
    );
    Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed to launch cleanup: {e}"))?;
    Ok(())
}

#[cfg(not(windows))]
fn launch_uninstall(_data_dir: &Path, _remove_data: bool) -> Result<(), String> {
    Err("Uninstall from Settings is only supported on Windows.".to_owned())
}
