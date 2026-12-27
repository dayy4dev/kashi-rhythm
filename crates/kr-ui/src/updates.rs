use std::sync::mpsc::{self, Receiver};
use std::thread;

use kr_core::updater::{
    CURRENT_VERSION, ReleaseInfo, UpdateStatus, check_latest_release,
    download_and_install_with_progress, open_url, releases_page_url,
};

use crate::theme::{accent_button_sm, danger_text, ghost_button_sm, text_muted, toggle_row};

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

        if self.installing
            && let Some((downloaded, total)) = self.install_progress
        {
            ui.add_space(8.0);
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
            ui.add_space(2.0);
        }

        if let Some(info) = &self.available {
            ui.add_space(10.0);
            let info_clone = info.clone();
            let html_url = info_clone.html_url.clone();
            let has_notes = !info_clone.notes.trim().is_empty();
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
                    self.install_progress = Some((0, None));
                    self.status_text = format!("Downloading {}... 0%", info_clone.tag);
                    self.status_error = false;
                    let _ = thread::Builder::new()
                        .name("kr-update-install".to_owned())
                        .spawn(move || {
                            let tx_prog = tx.clone();
                            let res = download_and_install_with_progress(
                                &info_clone,
                                |downloaded, total| {
                                    let _ =
                                        tx_prog.send(InstallEvent::Progress { downloaded, total });
                                },
                            )
                            .map(|_| ());
                            let _ = tx.send(InstallEvent::Done(res));
                        });
                }
                if has_notes && ghost_button_sm(ui, "View Changelog").clicked() {
                    self.show_changelog = true;
                }
                if ghost_button_sm(ui, "Open Release Page").clicked()
                    && let Err(err) = open_url(&html_url)
                {
                    feedback = Some((err, true));
                }
            });
            if self.show_changelog && has_notes {
                let mut open = self.show_changelog;
                render_changelog_modal(ui, &info.tag, &info.notes, &mut open);
                self.show_changelog = open;
            }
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

        #[cfg(debug_assertions)]
        {
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                ui.label(
                    egui::RichText::new("Debug preview:")
                        .size(11.5)
                        .color(text_muted()),
                );
                if ghost_button_sm(ui, "Mock Update").clicked() {
                    self.available = Some(mock_release());
                    self.installing = false;
                    self.install_progress = None;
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
    painter.rect_filled(rect, radius, crate::theme::surface_elevated());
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
        painter.rect_filled(fill_rect, radius, crate::theme::text_primary());
    }

    let font = bold_font_id(11.0);
    let text_galley =
        painter.layout_no_wrap(label.to_owned(), font.clone(), crate::theme::bg_base());
    let pad_x = 9.0;
    let inside = fill_w >= text_galley.size().x + pad_x * 2.0;
    let (text_x, text_color) = if inside {
        (
            rect.min.x + fill_w - pad_x - text_galley.size().x,
            crate::theme::bg_base(),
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

fn bold_font_id(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("bold".into()))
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

fn render_changelog_modal(ui: &mut egui::Ui, tag: &str, notes: &str, open: &mut bool) {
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

    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        *open = false;
    }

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
                            ui.label(
                                egui::RichText::new(format!("Changelog ({tag})"))
                                    .size(15.0)
                                    .strong()
                                    .color(crate::theme::text_primary()),
                            );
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

fn is_table_separator(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.contains('|') {
        return false;
    }
    trimmed
        .chars()
        .all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}

fn split_table_cells(line: &str) -> Vec<&str> {
    let trimmed = line.trim().trim_matches('|');
    trimmed.split('|').map(str::trim).collect()
}

fn render_markdown_notes(ui: &mut egui::Ui, notes: &str) {
    let lines: Vec<&str> = notes.lines().collect();
    let mut i = 0usize;
    let body_color = crate::theme::text_secondary();
    let head_color = crate::theme::text_primary();
    let muted = text_muted();

    let mut skip_section = false;
    while i < lines.len() {
        let raw = lines[i];
        let trimmed = raw.trim();

        if let Some(rest) = trimmed.strip_prefix("## ") {
            if rest.trim().eq_ignore_ascii_case("What to Download") {
                skip_section = true;
                i += 1;
                continue;
            }
            skip_section = false;
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(strip_inline_md(rest))
                    .font(bold_font_id(14.5))
                    .color(head_color),
            );
            ui.add_space(4.0);
            i += 1;
            continue;
        }
        if trimmed.starts_with("# ") {
            skip_section = false;
        }
        if skip_section {
            i += 1;
            continue;
        }

        if trimmed.is_empty() {
            ui.add_space(6.0);
            i += 1;
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("### ") {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(strip_inline_md(rest))
                    .font(bold_font_id(13.0))
                    .color(head_color),
            );
            ui.add_space(2.0);
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(strip_inline_md(rest))
                    .font(bold_font_id(15.5))
                    .color(head_color),
            );
            ui.add_space(4.0);
            i += 1;
            continue;
        }

        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            let mut table_rows: Vec<Vec<&str>> = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim();
                if !(t.starts_with('|') && t.ends_with('|')) {
                    break;
                }
                if !is_table_separator(t) {
                    table_rows.push(split_table_cells(t));
                }
                i += 1;
            }
            if !table_rows.is_empty() {
                egui::Grid::new(ui.scope_id().with(("cl_tbl", i)))
                    .num_columns(table_rows[0].len())
                    .max_col_width((ui.available_width() * 0.65).max(160.0))
                    .spacing([14.0, 6.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for (r_idx, row) in table_rows.iter().enumerate() {
                            for cell in row {
                                let job = if r_idx == 0 {
                                    inline_markdown_job(cell, 12.0, head_color, true)
                                } else {
                                    inline_markdown_job(cell, 12.0, body_color, false)
                                };
                                ui.add(egui::Label::new(job).wrap());
                            }
                            ui.end_row();
                        }
                    });
                ui.add_space(6.0);
            }
            continue;
        }

        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            ui.horizontal_top(|ui| {
                ui.add_space(4.0);
                let (dot_rect, _) =
                    ui.allocate_exact_size(egui::vec2(8.0, 16.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    egui::pos2(dot_rect.center().x, dot_rect.min.y + 8.5),
                    2.2,
                    muted,
                );
                let job = inline_markdown_job(rest, 12.5, body_color, false);
                ui.add(egui::Label::new(job).wrap());
            });
            ui.add_space(2.0);
            i += 1;
            continue;
        }

        let job = inline_markdown_job(trimmed, 12.5, body_color, false);
        ui.add(egui::Label::new(job).wrap());
        ui.add_space(2.0);
        i += 1;
    }
}

fn strip_inline_md(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}

fn inline_markdown_job(
    text: &str,
    size: f32,
    base_color: egui::Color32,
    force_bold: bool,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let head_color = crate::theme::text_primary();
    let code_bg = crate::theme::surface_elevated();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    let mut bold = force_bold;
    let mut code = false;
    let mut buf = String::new();

    let flush = |job: &mut egui::text::LayoutJob, buf: &mut String, bold: bool, code: bool| {
        if buf.is_empty() {
            return;
        }
        let fmt = if code {
            egui::TextFormat {
                font_id: egui::FontId::monospace((size - 0.5).max(10.0)),
                color: head_color,
                background: code_bg,
                ..Default::default()
            }
        } else if bold {
            egui::TextFormat {
                font_id: bold_font_id(size),
                color: head_color,
                ..Default::default()
            }
        } else {
            egui::TextFormat {
                font_id: egui::FontId::proportional(size),
                color: base_color,
                ..Default::default()
            }
        };
        job.append(buf, 0.0, fmt);
        buf.clear();
    };

    while i < chars.len() {
        if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            flush(&mut job, &mut buf, bold, code);
            bold = !bold;
            i += 2;
            continue;
        }
        if chars[i] == '`' {
            flush(&mut job, &mut buf, bold, code);
            code = !code;
            i += 1;
            continue;
        }
        buf.push(chars[i]);
        i += 1;
    }
    flush(&mut job, &mut buf, bold, code);
    job
}
