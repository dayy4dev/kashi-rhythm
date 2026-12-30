mod markdown;
mod modals;

use std::sync::mpsc::{self, Receiver};
use std::thread;

use kr_core::updater::{
    CURRENT_VERSION, ReleaseInfo, UpdateStatus, check_latest_release,
    download_and_install_with_progress, open_url, releases_page_url,
};

use markdown::bold_font_id;
use modals::{UpdatePromptAction, render_changelog_modal, render_update_prompt_modal};

use crate::theme::{
    accent_button_sm, card_row, card_row_sep, card_row_stack, danger_text, ghost_button_sm,
    toggle_switch,
};

const CURRENT_RELEASE_NOTES: &str = include_str!("../../../../RELEASE_NOTES.md");

enum InstallEvent {
    Progress { downloaded: u64, total: Option<u64> },
    Done(Result<(), String>),
}

pub struct UpdatesState {
    rx: Option<Receiver<UpdateStatus>>,
    install_rx: Option<Receiver<InstallEvent>>,
    checking: bool,
    installing: bool,
    install_progress: Option<(u64, Option<u64>)>,
    auto_started: bool,
    available: Option<ReleaseInfo>,
    status_text: String,
    status_error: bool,
    show_changelog: bool,
    show_update_prompt: bool,
    update_prompt_dismissed: bool,
}

impl Default for UpdatesState {
    fn default() -> Self {
        Self {
            rx: None,
            install_rx: None,
            checking: false,
            installing: false,
            install_progress: None,
            auto_started: false,
            available: None,
            status_text: format!("Current version: v{CURRENT_VERSION}"),
            status_error: false,
            show_changelog: false,
            show_update_prompt: false,
            update_prompt_dismissed: false,
        }
    }
}

impl UpdatesState {
    pub fn maybe_auto_check(&mut self, enabled: bool) {
        if enabled && !self.auto_started {
            self.auto_started = true;
            self.start_check();
        }
    }

    pub fn start_check(&mut self) {
        if self.checking {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.checking = true;
        self.status_text = "Checking GitHub releases...".to_owned();
        self.status_error = false;
        if thread::Builder::new()
            .name("kr-update-check".to_owned())
            .spawn(move || {
                let _ = tx.send(check_latest_release());
            })
            .is_err()
        {
            self.checking = false;
            self.rx = None;
            self.status_text = "Failed to start update check thread.".to_owned();
            self.status_error = true;
        }
    }

    pub fn poll(&mut self) -> Option<(String, bool)> {
        let mut msg = None;
        if let Some(rx) = &self.rx
            && let Ok(res) = rx.try_recv()
        {
            self.rx = None;
            self.checking = false;
            match res {
                UpdateStatus::UpToDate(v) => {
                    self.available = None;
                    self.status_text = format!("You are up to date (v{v}).");
                    self.status_error = false;
                }
                UpdateStatus::Available(info) => {
                    self.status_text = format!("Update available: {}", info.tag);
                    self.status_error = false;
                    if !self.update_prompt_dismissed {
                        self.show_update_prompt = true;
                    }
                    msg = Some((format!("Update available: {}", info.tag), false));
                    self.available = Some(info);
                }
                UpdateStatus::Failed(err) => {
                    self.status_text = err.clone();
                    self.status_error = true;
                }
            }
        }
        if let Some(rx) = &self.install_rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    InstallEvent::Progress { downloaded, total } => {
                        self.install_progress = Some((downloaded, total));
                        let tag = self.available.as_ref().map_or("", |r| r.tag.as_str());
                        self.status_text = format_download_status(tag, downloaded, total);
                        self.status_error = false;
                    }
                    InstallEvent::Done(res) => {
                        self.install_rx = None;
                        self.installing = false;
                        self.install_progress = None;
                        match res {
                            Ok(()) => {
                                self.status_text = "Update downloaded. Restarting...".to_owned();
                                self.status_error = false;
                                msg = Some(("Update downloaded. Restarting...".to_owned(), false));
                            }
                            Err(err) => {
                                self.status_text = err.clone();
                                self.status_error = true;
                                msg = Some((err, true));
                            }
                        }
                        break;
                    }
                }
            }
        }
        msg
    }

    pub fn handle_escape(&mut self) -> bool {
        if self.show_changelog {
            self.show_changelog = false;
            return true;
        }
        if self.show_update_prompt {
            self.show_update_prompt = false;
            self.update_prompt_dismissed = true;
            return true;
        }
        false
    }

    pub fn show_modals(&mut self, ui: &mut egui::Ui) -> bool {
        let mut open_updates_tab = false;
        if self.show_update_prompt
            && !self.show_changelog
            && let Some(info) = self.available.clone()
        {
            match render_update_prompt_modal(ui, &info, self.installing) {
                UpdatePromptAction::None => {}
                UpdatePromptAction::Update => {
                    self.show_update_prompt = false;
                    self.update_prompt_dismissed = true;
                    self.start_install(info);
                    open_updates_tab = true;
                }
                UpdatePromptAction::Changelog => {
                    self.show_changelog = true;
                }
                UpdatePromptAction::Later => {
                    self.show_update_prompt = false;
                    self.update_prompt_dismissed = true;
                }
            }
        }
        if self.show_changelog {
            let (tag, notes) = self.changelog_content();
            let mut open = self.show_changelog;
            render_changelog_modal(ui, &tag, &notes, &mut open);
            self.show_changelog = open;
        }
        open_updates_tab
    }

    fn changelog_content(&self) -> (String, String) {
        if let Some(info) = &self.available
            && !info.notes.trim().is_empty()
        {
            return (info.tag.clone(), info.notes.clone());
        }
        (
            format!("v{CURRENT_VERSION}"),
            CURRENT_RELEASE_NOTES.to_owned(),
        )
    }

    fn start_install(&mut self, info: ReleaseInfo) {
        if self.installing || info.asset_url.is_none() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.install_rx = Some(rx);
        self.installing = true;
        self.install_progress = Some((0, None));
        self.status_text = format!("Downloading {}... 0%", info.tag);
        self.status_error = false;
        if thread::Builder::new()
            .name("kr-update-install".to_owned())
            .spawn(move || {
                let tx_prog = tx.clone();
                let res = download_and_install_with_progress(&info, |downloaded, total| {
                    let _ = tx_prog.send(InstallEvent::Progress { downloaded, total });
                })
                .map(|_| ());
                let _ = tx.send(InstallEvent::Done(res));
            })
            .is_err()
        {
            self.installing = false;
            self.install_rx = None;
            self.install_progress = None;
            self.status_text = "Failed to start update download thread.".to_owned();
            self.status_error = true;
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        auto_check: &mut bool,
    ) -> (bool, Option<(String, bool)>) {
        if self.checking || self.installing {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        let mut feedback = None;

        let sub = if self.status_error {
            None
        } else {
            Some(self.status_text.as_str())
        };
        let mut cfg_changed = false;
        card_row(
            ui,
            "Automatically check for updates on startup",
            sub,
            |ui| {
                cfg_changed = toggle_switch(ui, auto_check, false).changed();
            },
        );
        if self.status_error {
            card_row_sep(ui);
            card_row_stack(ui, |ui| {
                ui.label(
                    egui::RichText::new(&self.status_text)
                        .color(danger_text())
                        .size(12.0),
                );
            });
        }

        if self.installing
            && let Some((downloaded, total)) = self.install_progress
        {
            card_row_sep(ui);
            card_row_stack(ui, |ui| {
                if let Some(t) = total.filter(|&n| n > 0) {
                    let frac = (downloaded as f32 / t as f32).clamp(0.0, 1.0);
                    let pct = (frac * 100.0).round() as u32;
                    draw_download_progress_bar(ui, frac, &format!("{pct}%"));
                } else {
                    let mb = downloaded as f64 / (1024.0 * 1024.0);
                    ui.add(
                        egui::ProgressBar::new(0.0)
                            .animate(true)
                            .desired_height(20.0)
                            .text(format!("{mb:.1} MB")),
                    );
                }
            });
        }

        card_row_sep(ui);
        card_row_stack(ui, |ui| {
            if let Some(info) = &self.available {
                let info_clone = info.clone();
                let html_url = info_clone.html_url.clone();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                    if info_clone.asset_url.is_some()
                        && ui
                            .add_enabled_ui(!self.installing, |ui| {
                                accent_button_sm(
                                    ui,
                                    if self.installing {
                                        "Downloading..."
                                    } else {
                                        "Update & Restart"
                                    },
                                )
                            })
                            .inner
                            .clicked()
                    {
                        self.start_install(info_clone);
                    }
                    if ghost_button_sm(ui, "View Changelog").clicked() {
                        self.show_changelog = true;
                    }
                    if ghost_button_sm(ui, "Open Release Page").clicked()
                        && let Err(err) = open_url(&html_url)
                    {
                        feedback = Some((err, true));
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                    if ui
                        .add_enabled_ui(!self.checking, |ui| {
                            accent_button_sm(
                                ui,
                                if self.checking {
                                    "Checking..."
                                } else {
                                    "Check for Updates"
                                },
                            )
                        })
                        .inner
                        .clicked()
                    {
                        self.start_check();
                    }
                    if ghost_button_sm(ui, "View Changelog").clicked() {
                        self.show_changelog = true;
                    }
                    if ghost_button_sm(ui, "Open Releases").clicked()
                        && let Err(err) = open_url(&releases_page_url())
                    {
                        feedback = Some((err, true));
                    }
                });
            }
        });

        #[cfg(debug_assertions)]
        {
            card_row_sep(ui);
            card_row_stack(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                    ui.label(
                        egui::RichText::new("Preview states (debug):")
                            .size(11.5)
                            .color(crate::theme::text_muted()),
                    );
                    if ghost_button_sm(ui, "Mock Update").clicked() {
                        self.available = Some(mock_release());
                        self.installing = false;
                        self.install_progress = None;
                        self.update_prompt_dismissed = false;
                        self.show_update_prompt = true;
                        self.status_text = "Update available: v0.9.9-preview".to_owned();
                        self.status_error = false;
                    }
                    if ghost_button_sm(ui, "Mock 45%").clicked() {
                        if self.available.is_none() {
                            self.available = Some(mock_release());
                        }
                        self.installing = true;
                        let dl = 5_662_310u64;
                        let tot = 12_582_912u64;
                        self.install_progress = Some((dl, Some(tot)));
                        self.status_text = format_download_status("v0.9.9-preview", dl, Some(tot));
                        self.status_error = false;
                    }
                    if ghost_button_sm(ui, "Open Changelog").clicked() {
                        if self.available.is_none() {
                            self.available = Some(mock_release());
                        }
                        self.show_changelog = true;
                    }
                    if ghost_button_sm(ui, "Mock Error").clicked() {
                        self.installing = false;
                        self.install_progress = None;
                        self.status_text =
                            "Download failed: sample error state for UI audit".to_owned();
                        self.status_error = true;
                    }
                    if ghost_button_sm(ui, "Reset").clicked() {
                        *self = Self::default();
                    }
                });
            });
        }

        (cfg_changed, feedback)
    }
}

#[cfg(debug_assertions)]
fn mock_release() -> ReleaseInfo {
    ReleaseInfo {
        tag: "v0.9.9-preview".to_owned(),
        version: "0.9.9".to_owned(),
        html_url: releases_page_url(),
        asset_url: Some("https://example.com/kashi-rhythm.exe".to_owned()),
        asset_name: Some("kashi-rhythm.exe".to_owned()),
        checksum_url: None,
        notes: "## What to Download\n\n| File | Description |\n| :--- | :--- |\n| **`KashiRhythm-Setup-v0.9.9.exe`** | **Recommended.** Windows installer with shortcuts. |\n| `kashi-rhythm.exe` | Portable standalone executable. |\n\n## What's New in v0.9.9\n\n### Improvements\n- **Sample changelog modal**: Headings, tables, bullets, **bold**, and `inline code` preview.\n- **Smooth progress bar**: Live percentage and MB readout during downloads.\n\n**Full Changelog**: https://github.com/dayy4dev/kashi-rhythm/releases".to_owned(),
    }
}

fn draw_download_progress_bar(ui: &mut egui::Ui, frac: f32, label: &str) {
    let desired = egui::vec2(ui.available_width().max(120.0), 20.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let radius = rect.height() * 0.5;
    let painter = ui.painter();
    painter.rect_filled(rect, radius, crate::theme::field_bg());
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, crate::theme::border_subtle()),
        egui::StrokeKind::Inside,
    );

    let fill_w =
        (rect.width() * frac.clamp(0.0, 1.0)).max(if frac > 0.0 { rect.height() } else { 0.0 });
    if fill_w > 0.0 {
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(fill_w, rect.height()));
        let acc = crate::theme::accent();
        let left = crate::theme::mix_color(crate::theme::accent_2(), acc, 0.38);
        crate::theme::paint_hgrad_bar(painter, fill_rect, left, acc);
    }

    let font = bold_font_id(11.0);
    let text_galley =
        painter.layout_no_wrap(label.to_owned(), font.clone(), crate::theme::accent_ink());
    let pad_x = 9.0;
    let inside = fill_w >= text_galley.size().x + pad_x * 2.0;
    let (text_x, text_color) = if inside {
        (
            rect.min.x + fill_w - pad_x - text_galley.size().x,
            crate::theme::accent_ink(),
        )
    } else {
        (rect.min.x + fill_w + 8.0, crate::theme::text_primary())
    };
    let text_y = rect.center().y - text_galley.size().y * 0.5;
    painter.text(
        egui::pos2(text_x, text_y),
        egui::Align2::LEFT_TOP,
        label,
        font,
        text_color,
    );
}

fn format_download_status(tag: &str, downloaded: u64, total: Option<u64>) -> String {
    let dl_mb = downloaded as f64 / (1024.0 * 1024.0);
    if let Some(t) = total.filter(|&n| n > 0) {
        let pct = ((downloaded as f64 / t as f64) * 100.0)
            .clamp(0.0, 100.0)
            .round() as u32;
        let tot_mb = t as f64 / (1024.0 * 1024.0);
        format!("Downloading {tag}... {pct}% ({dl_mb:.1} / {tot_mb:.1} MB)")
    } else {
        format!("Downloading {tag}... {dl_mb:.1} MB")
    }
}
