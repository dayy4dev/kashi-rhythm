use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers};
use kr_core::ipc::read_hotkey_conflicts;
use kr_platform::traits::default_hotkeys;

use crate::theme::{
    accent_button_sm, card_row_sep, card_row_stack, danger_ghost_button_sm, danger_text,
    ghost_button_sm, group_card, kbd_badge, section_label, text_muted, text_primary,
    text_secondary, warn,
};

const RESET_CONFIRM_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Default)]
pub(crate) struct HotkeysUiState {
    pub(crate) recording_id: Option<String>,
    pub(crate) error: Option<String>,
    pending_reset_id: Option<(String, Instant)>,
    pending_reset_all: Option<Instant>,
}

fn hotkey_label(id: &str) -> &'static str {
    match id {
        "toggle" => "Toggle overlay",
        "mode" => "Cycle display mode",
        "color" => "Toggle album / white color",
        "style" => "Cycle animation style",
        "earlier" => "Track offset +0.25 s (earlier)",
        "later" => "Track offset -0.25 s (later)",
        "zones" => "Show game deadzones",
        "capture" => "Capture game screenshot",
        "screensaver" => "Toggle Screen Saver",
        "refetch" => "Re-fetch active lyrics",
        _ => "Shortcut",
    }
}

fn egui_key_to_name(key: Key) -> Option<&'static str> {
    match key {
        Key::ArrowUp => Some("Up"),
        Key::ArrowDown => Some("Down"),
        Key::ArrowLeft => Some("Left"),
        Key::ArrowRight => Some("Right"),
        Key::Space => Some("Space"),
        Key::Enter => Some("Enter"),
        Key::Tab => Some("Tab"),
        Key::Num0 => Some("0"),
        Key::Num1 => Some("1"),
        Key::Num2 => Some("2"),
        Key::Num3 => Some("3"),
        Key::Num4 => Some("4"),
        Key::Num5 => Some("5"),
        Key::Num6 => Some("6"),
        Key::Num7 => Some("7"),
        Key::Num8 => Some("8"),
        Key::Num9 => Some("9"),
        Key::A => Some("A"),
        Key::B => Some("B"),
        Key::C => Some("C"),
        Key::D => Some("D"),
        Key::E => Some("E"),
        Key::F => Some("F"),
        Key::G => Some("G"),
        Key::H => Some("H"),
        Key::I => Some("I"),
        Key::J => Some("J"),
        Key::K => Some("K"),
        Key::L => Some("L"),
        Key::M => Some("M"),
        Key::N => Some("N"),
        Key::O => Some("O"),
        Key::P => Some("P"),
        Key::Q => Some("Q"),
        Key::R => Some("R"),
        Key::S => Some("S"),
        Key::T => Some("T"),
        Key::U => Some("U"),
        Key::V => Some("V"),
        Key::W => Some("W"),
        Key::X => Some("X"),
        Key::Y => Some("Y"),
        Key::Z => Some("Z"),
        Key::F1 => Some("F1"),
        Key::F2 => Some("F2"),
        Key::F3 => Some("F3"),
        Key::F4 => Some("F4"),
        Key::F5 => Some("F5"),
        Key::F6 => Some("F6"),
        Key::F7 => Some("F7"),
        Key::F8 => Some("F8"),
        Key::F9 => Some("F9"),
        Key::F10 => Some("F10"),
        Key::F11 => Some("F11"),
        Key::F12 => Some("F12"),
        _ => None,
    }
}

fn format_shortcut(mods: Modifiers, key: Key) -> Option<String> {
    let key_name = egui_key_to_name(key)?;
    let mut parts = Vec::new();
    if mods.ctrl || mods.command {
        parts.push("Ctrl");
    }
    if mods.alt {
        parts.push("Alt");
    }
    if mods.shift {
        parts.push("Shift");
    }
    if mods.mac_cmd {
        parts.push("Win");
    }
    if parts.is_empty() {
        return None;
    }
    parts.push(key_name);
    Some(parts.join("+"))
}

fn find_conflict(
    defaults: &[kr_platform::traits::HotkeyBinding],
    overrides: &BTreeMap<String, String>,
    target_id: &str,
    candidate: &str,
) -> Option<String> {
    defaults.iter().find_map(|b| {
        if b.id == target_id {
            return None;
        }
        let active = overrides
            .get(&b.id)
            .map(String::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(b.shortcut.as_str());
        if active.eq_ignore_ascii_case(candidate) {
            Some(b.id.clone())
        } else {
            None
        }
    })
}

pub(crate) fn render_hotkeys_card(
    ui: &mut egui::Ui,
    state: &mut HotkeysUiState,
    overrides: &mut BTreeMap<String, String>,
    data_dir: &Path,
) -> bool {
    let conflicts = read_hotkey_conflicts(data_dir);
    let mut changed = false;
    let defaults = default_hotkeys();

    if let Some((_, at)) = &state.pending_reset_id {
        if at.elapsed() >= RESET_CONFIRM_TIMEOUT {
            state.pending_reset_id = None;
        } else {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
    }
    if let Some(at) = state.pending_reset_all {
        if at.elapsed() >= RESET_CONFIRM_TIMEOUT {
            state.pending_reset_all = None;
        } else {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
    }

    if let Some(rec_id) = state.recording_id.clone() {
        let mut captured: Option<Result<String, String>> = None;
        let mut cancelled = false;
        ui.input(|input| {
            for ev in &input.events {
                if let Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = ev
                {
                    if *key == Key::Escape {
                        cancelled = true;
                        break;
                    }
                    if let Some(formatted) = format_shortcut(*modifiers, *key) {
                        if let Some(other) =
                            find_conflict(&defaults, overrides, &rec_id, &formatted)
                        {
                            captured = Some(Err(format!(
                                "{formatted} is already assigned to {}",
                                hotkey_label(&other)
                            )));
                        } else {
                            captured = Some(Ok(formatted));
                        }
                        break;
                    } else if egui_key_to_name(*key).is_some() {
                        captured = Some(Err(
                            "Include at least one modifier (Ctrl, Alt, or Shift).".to_owned(),
                        ));
                        break;
                    }
                }
            }
        });
        if cancelled {
            state.recording_id = None;
            state.error = None;
        } else if let Some(res) = captured {
            match res {
                Ok(shortcut) => {
                    let default_val = defaults
                        .iter()
                        .find(|b| b.id == rec_id)
                        .map(|b| b.shortcut.as_str());
                    if default_val.is_some_and(|d| d.eq_ignore_ascii_case(&shortcut)) {
                        overrides.remove(&rec_id);
                    } else {
                        overrides.insert(rec_id, shortcut);
                    }
                    state.recording_id = None;
                    state.error = None;
                    changed = true;
                }
                Err(msg) => {
                    state.error = Some(msg);
                }
            }
        }
    }

    section_label(
        ui,
        "Keyboard Shortcuts",
        Some("Click Edit to record, Esc to cancel"),
    );
    group_card(ui, |ui| {
        if let Some(err) = &state.error {
            card_row_stack(ui, |ui| {
                ui.label(egui::RichText::new(err).size(11.5).color(danger_text()));
            });
            card_row_sep(ui);
        }

        for (i, binding) in defaults.iter().enumerate() {
            if i > 0 {
                card_row_sep(ui);
            }
            let is_custom = overrides
                .get(&binding.id)
                .is_some_and(|s| !s.trim().is_empty());
            let current = overrides
                .get(&binding.id)
                .map(String::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(binding.shortcut.as_str())
                .to_owned();
            let is_recording = state.recording_id.as_deref() == Some(binding.id.as_str());

            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(18, 9))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width().max(100.0));
                    ui.horizontal(|ui| {
                        let left_w = (ui.available_width() - 220.0).max(120.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.label(
                                    egui::RichText::new(hotkey_label(&binding.id))
                                        .size(13.0)
                                        .color(if is_custom {
                                            text_primary()
                                        } else {
                                            text_secondary()
                                        }),
                                );
                                if conflicts.iter().any(|id| id == &binding.id) {
                                    ui.label(
                                        egui::RichText::new("In use by another app")
                                            .size(11.0)
                                            .color(warn()),
                                    );
                                }
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let confirming_reset = state
                                .pending_reset_id
                                .as_ref()
                                .is_some_and(|(id, _)| id == &binding.id);
                            let reset_clicked = ui
                                .add_enabled_ui(is_custom, |ui| {
                                    if confirming_reset {
                                        danger_ghost_button_sm(ui, "Confirm?").clicked()
                                    } else {
                                        ghost_button_sm(ui, "Reset").clicked()
                                    }
                                })
                                .inner;
                            if reset_clicked {
                                if confirming_reset {
                                    overrides.remove(&binding.id);
                                    if is_recording {
                                        state.recording_id = None;
                                    }
                                    state.pending_reset_id = None;
                                    state.error = None;
                                    changed = true;
                                } else {
                                    state.pending_reset_id =
                                        Some((binding.id.clone(), Instant::now()));
                                    state.pending_reset_all = None;
                                    ui.ctx().request_repaint_after(RESET_CONFIRM_TIMEOUT);
                                }
                            }
                            if is_recording {
                                if accent_button_sm(ui, "Press keys...").clicked() {
                                    state.recording_id = None;
                                    state.error = None;
                                }
                            } else if ghost_button_sm(ui, "Edit").clicked() {
                                state.recording_id = Some(binding.id.clone());
                                state.pending_reset_id = None;
                                state.pending_reset_all = None;
                                state.error = None;
                            }
                            kbd_badge(ui, &current);
                        });
                    });
                });
        }

        if !overrides.is_empty() {
            card_row_sep(ui);
            card_row_stack(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let confirming_all = state.pending_reset_all.is_some();
                    let reset_all_clicked = if confirming_all {
                        danger_ghost_button_sm(ui, "Confirm Reset All?").clicked()
                    } else {
                        ghost_button_sm(ui, "Reset All Shortcuts").clicked()
                    };
                    if reset_all_clicked {
                        if confirming_all {
                            overrides.clear();
                            state.recording_id = None;
                            state.pending_reset_id = None;
                            state.pending_reset_all = None;
                            state.error = None;
                            changed = true;
                        } else {
                            state.pending_reset_all = Some(Instant::now());
                            state.pending_reset_id = None;
                            ui.ctx().request_repaint_after(RESET_CONFIRM_TIMEOUT);
                        }
                    }
                    ui.label(
                        egui::RichText::new(if confirming_all {
                            "Click again to confirm."
                        } else {
                            "Restores default Ctrl+Alt bindings."
                        })
                        .size(11.5)
                        .color(if confirming_all {
                            danger_text()
                        } else {
                            text_muted()
                        }),
                    );
                });
            });
        }
    });

    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_shortcuts_with_modifiers() {
        let mods = Modifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        };
        assert_eq!(
            format_shortcut(mods, Key::L).as_deref(),
            Some("Ctrl+Shift+L")
        );
        assert_eq!(format_shortcut(Modifiers::NONE, Key::L), None);
    }

    #[test]
    fn detects_duplicate_hotkey_conflicts() {
        let defaults = default_hotkeys();
        let mut overrides = BTreeMap::new();
        assert_eq!(
            find_conflict(&defaults, &overrides, "mode", "Ctrl+Alt+L").as_deref(),
            Some("toggle")
        );
        assert_eq!(
            find_conflict(&defaults, &overrides, "toggle", "Ctrl+Alt+L"),
            None
        );
        overrides.insert("toggle".to_owned(), "Ctrl+Shift+L".to_owned());
        assert_eq!(
            find_conflict(&defaults, &overrides, "mode", "Ctrl+Shift+L").as_deref(),
            Some("toggle")
        );
    }
}
