use std::sync::mpsc::{self, Receiver};
use std::thread;

use kr_core::updater::{
    CURRENT_VERSION, ReleaseInfo, UpdateStatus, check_latest_release, download_and_install,
    open_url, releases_page_url,
};

use crate::theme::{accent_button_sm, danger_text, ghost_button_sm, text_muted, toggle_row};

pub struct UpdatesState {
    rx: Option<Receiver<UpdateStatus>>,
    install_rx: Option<Receiver<Result<(), String>>>,
    checking: bool,
    installing: bool,
    auto_started: bool,
    available: Option<ReleaseInfo>,
    status_text: String,
    status_error: bool,
}

impl Default for UpdatesState {
    fn default() -> Self {
        Self {
            rx: None,
            install_rx: None,
            checking: false,
            installing: false,
            auto_started: false,
            available: None,
            status_text: format!("Current version: v{CURRENT_VERSION}"),
            status_error: false,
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
        let _ = thread::Builder::new()
            .name("kr-update-check".to_owned())
            .spawn(move || {
                let _ = tx.send(check_latest_release());
            });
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
                    msg = Some((format!("Update available: {}", info.tag), false));
                    self.available = Some(info);
                }
                UpdateStatus::Failed(err) => {
                    self.status_text = err.clone();
                    self.status_error = true;
                }
            }
        }
        if let Some(rx) = &self.install_rx
            && let Ok(res) = rx.try_recv()
        {
            self.install_rx = None;
            self.installing = false;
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
        }
        msg
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        auto_check: &mut bool,
    ) -> (bool, Option<(String, bool)>) {
        let mut feedback = None;

        let sub = if self.status_error {
            None
        } else {
            Some(self.status_text.as_str())
        };
        let cfg_changed = toggle_row(
            ui,
            auto_check,
            "Automatically check for updates on startup",
            sub,
        );
        if self.status_error {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(&self.status_text)
                    .color(danger_text())
                    .size(12.0),
            );
        }

        if let Some(info) = &self.available {
            if !info.notes.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(&info.notes)
                        .color(text_muted())
                        .size(12.0),
                );
            }
            ui.add_space(10.0);
            let info_clone = info.clone();
            let html_url = info_clone.html_url.clone();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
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
                    let (tx, rx) = mpsc::channel();
                    self.install_rx = Some(rx);
                    self.installing = true;
                    self.status_text = format!("Downloading {}...", info_clone.tag);
                    self.status_error = false;
                    let _ = thread::Builder::new()
                        .name("kr-update-install".to_owned())
                        .spawn(move || {
                            let res = download_and_install(&info_clone).map(|_| ());
                            let _ = tx.send(res);
                        });
                }
                if ghost_button_sm(ui, "Open Release Page").clicked()
                    && let Err(err) = open_url(&html_url)
                {
                    feedback = Some((err, true));
                }
            });
        } else {
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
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
                if ghost_button_sm(ui, "Open Releases").clicked()
                    && let Err(err) = open_url(&releases_page_url())
                {
                    feedback = Some((err, true));
                }
            });
        }

        (cfg_changed, feedback)
    }
}
