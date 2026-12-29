use std::path::Path;

use kr_core::logs::{cache_file_count, clear_logs, log_path, log_size_bytes, read_tail};

use crate::theme::{border_subtle, field_bg, text_muted, text_secondary};

#[derive(Default)]
pub struct LogsPanelState {
    log_text: String,
    log_bytes: u64,
    cache_count: usize,
    initialized: bool,
}

impl LogsPanelState {
    pub fn refresh_logs(&mut self, data_dir: &Path) {
        self.log_text = read_tail(data_dir, 80);
        self.log_bytes = log_size_bytes(data_dir);
        self.cache_count = cache_file_count(data_dir);
        self.initialized = true;
    }

    pub fn clear_and_refresh(&mut self, data_dir: &Path) {
        clear_logs(data_dir);
        self.refresh_logs(data_dir);
    }

    pub fn show_body(&mut self, ui: &mut egui::Ui, data_dir: &Path) {
        if !self.initialized {
            self.refresh_logs(data_dir);
        }
        let path = log_path(data_dir);
        let kb = self.log_bytes as f64 / 1024.0;

        egui::Grid::new("grid_diag")
            .num_columns(2)
            .min_col_width(120.0)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Data folder")
                        .size(12.0)
                        .color(text_muted()),
                );
                ui.label(
                    egui::RichText::new(data_dir.display().to_string())
                        .size(12.0)
                        .color(text_secondary()),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Log file")
                        .size(12.0)
                        .color(text_muted()),
                );
                ui.label(
                    egui::RichText::new(format!("{} ({kb:.1} KB)", path.display()))
                        .size(12.0)
                        .color(text_secondary()),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Cached lyrics")
                        .size(12.0)
                        .color(text_muted()),
                );
                ui.label(
                    egui::RichText::new(format!("{} files", self.cache_count))
                        .size(12.0)
                        .color(text_secondary()),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Platform")
                        .size(12.0)
                        .color(text_muted()),
                );
                ui.label(
                    egui::RichText::new(kr_platform::current_platform().name())
                        .size(12.0)
                        .color(text_secondary()),
                );
                ui.end_row();
            });

        ui.add_space(12.0);
        egui::Frame::new()
            .fill(field_bg())
            .stroke(egui::Stroke::new(1.0, border_subtle()))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .max_height(210.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        let content = if self.log_text.is_empty() {
                            "No log entries yet. Start the Kashi Rhythm overlay to record diagnostics."
                        } else {
                            self.log_text.as_str()
                        };
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(content)
                                    .size(11.0)
                                    .color(text_secondary())
                                    .monospace(),
                            )
                            .selectable(true),
                        );
                    });
            });
    }
}
