use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::UNIX_EPOCH;

use kr_core::ipc::read_discord_state;
use kr_core::sites::SITES;

use crate::SettingsApp;
use crate::theme::{
    INNER_RADIUS, border_subtle, chip_button, danger_ghost_button_sm, danger_text, divider,
    form_row, ghost_button_sm, section_card, section_card_with_desc, success, surface_elevated,
    text_muted, text_secondary, toggle_row, warn,
};

const CUSTOM_ICON_FILE: &str = "discord-small-icon.png";

fn status_badge_view(enabled: bool, raw_state: Option<&str>) -> (&'static str, egui::Color32) {
    if !enabled {
        return ("Off", text_muted());
    }
    match raw_state {
        Some("connected") => ("Connected", success()),
        Some("waiting") => ("Waiting for Discord", warn()),
        Some("error") => ("Connection error", danger_text()),
        Some("off") | None => ("Starting", warn()),
        _ => ("Active", success()),
    }
}

fn load_small_icon_texture(
    ctx: &egui::Context,
    data_dir: &Path,
) -> (Option<egui::TextureHandle>, bool) {
    let custom_path = data_dir.join(CUSTOM_ICON_FILE);
    let custom_mtime = fs::metadata(&custom_path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let has_custom = custom_path.exists();
    let key_id = egui::Id::unique("kr_discord_icon_mtime");
    let tex_id = egui::Id::unique("kr_discord_icon_tex");

    let cached_mtime = ctx.data(|d| d.get_temp::<u64>(key_id)).unwrap_or(u64::MAX);
    if cached_mtime == custom_mtime
        && let Some(tex) = ctx
            .data(|d| d.get_temp::<Option<egui::TextureHandle>>(tex_id))
            .flatten()
    {
        return (Some(tex), has_custom);
    }

    let bytes = if has_custom {
        fs::read(&custom_path).ok()
    } else {
        Some(include_bytes!("../../../../assets/icon_64.png").to_vec())
    };
    let tex = bytes.and_then(|raw| {
        let img = image::load_from_memory(&raw).ok()?;
        let resized = img
            .resize_to_fill(64, 64, image::imageops::FilterType::Triangle)
            .to_rgba8();
        let ci = egui::ColorImage::from_rgba_unmultiplied(
            [resized.width() as usize, resized.height() as usize],
            resized.as_raw(),
        );
        Some(ctx.load_texture("kr_discord_small_icon", ci, egui::TextureOptions::LINEAR))
    });
    ctx.data_mut(|d| {
        d.insert_temp(key_id, custom_mtime);
        d.insert_temp(tex_id, tex.clone());
    });
    (tex, has_custom)
}

fn spawn_local_icon_picker(data_dir: &Path) -> Receiver<Result<bool, String>> {
    let (tx, rx) = mpsc::channel();
    let dest = data_dir.join(CUSTOM_ICON_FILE);
    let _ = thread::Builder::new()
        .name("kr-ui-icon-picker".to_owned())
        .spawn(move || {
            #[cfg(windows)]
            {
                let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = 'Select Discord Small Icon'; $d.Filter = 'Images (*.png;*.jpg;*.jpeg;*.webp)|*.png;*.jpg;*.jpeg;*.webp'; if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::Out.Write($d.FileName) }";
                let output = Command::new("powershell")
                    .args(["-NoProfile", "-STA", "-Command", script])
                    .output();
                let Ok(out) = output else {
                    let _ = tx.send(Err("Failed to open file picker".to_owned()));
                    return;
                };
                let chosen = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                if chosen.is_empty() {
                    let _ = tx.send(Ok(false));
                    return;
                }
                let raw = match fs::read(&chosen) {
                    Ok(b) => b,
                    Err(e) => {
                        let _ = tx.send(Err(format!("Failed to read image: {e}")));
                        return;
                    }
                };
                let img = match image::load_from_memory(&raw) {
                    Ok(i) => i,
                    Err(e) => {
                        let _ = tx.send(Err(format!("Unsupported image file: {e}")));
                        return;
                    }
                };
                let resized = img.resize_to_fill(128, 128, image::imageops::FilterType::Lanczos3);
                if let Some(parent) = dest.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                match resized.save_with_format(&dest, image::ImageFormat::Png) {
                    Ok(()) => {
                        let _ = tx.send(Ok(true));
                    }
                    Err(e) => {
                        let _ = tx.send(Err(format!("Failed to save icon: {e}")));
                    }
                }
            }
            #[cfg(not(windows))]
            {
                let _ = dest;
                let _ = tx.send(Err("File picker is not supported on this platform yet".to_owned()));
            }
        });
    rx
}

impl SettingsApp {
    pub fn render_integrations(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        let picker_id = egui::Id::unique("kr_discord_icon_picker_rx");

        if let Some(rx) = ui.ctx().data(|d| {
            d.get_temp::<std::sync::Arc<std::sync::Mutex<Option<Receiver<Result<bool, String>>>>>>(
                picker_id,
            )
        }) && let Ok(mut guard) = rx.lock()
            && let Some(ref recv) = *guard
            && let Ok(result) = recv.try_recv()
        {
            *guard = None;
            match result {
                Ok(true) => {
                    crate::ui_clear_discord_icon_cache(ui.ctx());
                    self.status = "Saved custom local icon".to_owned();
                    self.status_error = false;
                }
                Ok(false) => {}
                Err(err) => {
                    self.status = err;
                    self.status_error = true;
                }
            }
        }

        let discord_state = self
            .cfg
            .discord
            .enabled
            .then(|| read_discord_state(&self.data_dir))
            .flatten();
        let (status_label, status_color) =
            status_badge_view(self.cfg.discord.enabled, discord_state.as_deref());

        section_card_with_desc(
            ui,
            "Discord Rich Presence",
            Some(
                "Shows your current song as Listening status on Discord using native local IPC. Uses zero background threads when disabled.",
            ),
            |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    egui::Frame::new()
                        .fill(surface_elevated())
                        .stroke(egui::Stroke::new(1.0, border_subtle()))
                        .corner_radius(INNER_RADIUS)
                        .inner_margin(egui::Margin::symmetric(9, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let (dot_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(7.0, 7.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .circle_filled(dot_rect.center(), 3.2, status_color);
                                ui.label(
                                    egui::RichText::new(status_label)
                                        .size(11.5)
                                        .strong()
                                        .color(text_secondary()),
                                );
                            });
                        });
                    if self.cfg.discord.enabled && discord_state.as_deref() == Some("waiting") {
                        ui.label(
                            egui::RichText::new("Open Discord desktop to connect automatically.")
                                .size(11.5)
                                .color(text_muted()),
                        );
                    }
                });

                divider(ui);

                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.enabled,
                    "Enable Discord Rich Presence",
                    Some("Broadcasts title, artist, album, and playback progress."),
                );
            },
        );

        ui.add_space(14.0);

        section_card(ui, "Presence Display", |ui| {
            ui.add_enabled_ui(self.cfg.discord.enabled, |ui| {
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.show_cover,
                    "Show album cover art",
                    Some("Looks up HTTPS artwork on Deezer and iTunes and caches it in memory."),
                );
                ui.add_space(10.0);
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.show_small_image,
                    "Show small app icon",
                    Some("Displays the Kashi Rhythm badge in the corner of the cover art."),
                );
                ui.add_space(8.0);

                let (icon_tex, has_custom_icon) = load_small_icon_texture(ui.ctx(), &self.data_dir);
                form_row(ui, "Small icon image", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
                        if let Some(tex) = icon_tex {
                            ui.painter().image(
                                tex.id(),
                                rect,
                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                                egui::Color32::WHITE,
                            );
                        } else {
                            ui.painter().rect_filled(rect, 6.0, surface_elevated());
                        }
                        ui.painter().rect_stroke(
                            rect,
                            6.0,
                            egui::Stroke::new(1.0, border_subtle()),
                            egui::StrokeKind::Inside,
                        );
                        if ghost_button_sm(ui, "Choose Image...").clicked() {
                            let recv = spawn_local_icon_picker(&self.data_dir);
                            let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(recv)));
                            ui.ctx().data_mut(|d| d.insert_temp(picker_id, slot));
                        }
                        if has_custom_icon && danger_ghost_button_sm(ui, "Reset Icon").clicked() {
                            self.confirm_action = Some(crate::ConfirmAction::ResetDiscordSmallIcon);
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(if has_custom_icon {
                            "Stored locally only. Discord IPC requires a public HTTPS URL or an Art Asset uploaded in Discord Developer Portal."
                        } else {
                            "Default small icon sends the GitHub raw icon URL (requires public repo access) with hover text \"Kashi Rhythm\"."
                        })
                        .size(11.0)
                        .color(text_muted()),
                    );
                });

                ui.add_space(10.0);
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.show_song_button,
                    "Show song link button",
                    Some(
                        "Uses direct Deezer/Apple Music links when available, or search links for Spotify and YouTube.",
                    ),
                );
                ui.add_space(10.0);
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.show_button,
                    "Show Kashi Rhythm link button",
                    Some("Adds a profile button opening the GitHub repository."),
                );
                ui.add_space(10.0);
                changed |= toggle_row(
                    ui,
                    &mut self.cfg.discord.clear_on_pause,
                    "Clear status when paused",
                    Some("Removes your Discord activity while playback is paused."),
                );
            });
        });

        ui.add_space(14.0);

        section_card_with_desc(
            ui,
            "Hide Presence on Sites",
            Some(
                "Keep Discord status hidden when playing music or video from selected browser sites.",
            ),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for &(id, label) in SITES {
                        let hidden = self
                            .cfg
                            .discord
                            .hidden_sites
                            .iter()
                            .any(|s| s.eq_ignore_ascii_case(id));
                        if chip_button(ui, label, hidden).clicked() {
                            if hidden {
                                self.cfg
                                    .discord
                                    .hidden_sites
                                    .retain(|s| !s.eq_ignore_ascii_case(id));
                            } else {
                                self.cfg.discord.hidden_sites.push(id.to_owned());
                            }
                            changed = true;
                        }
                    }
                });
                if !self.cfg.discord.hidden_sites.is_empty() {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Hidden on {} site(s).",
                            self.cfg.discord.hidden_sites.len()
                        ))
                        .size(11.5)
                        .color(text_muted()),
                    );
                }
            },
        );

        if changed {
            self.mark_dirty();
        }
    }
}
