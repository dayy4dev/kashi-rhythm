use std::path::Path;

use kr_core::logs::{cache_file_count, clear_logs, log_path, log_size_bytes, read_tail};

use crate::theme::{bg_color, hairline_color, muted_color, outline_pill_button, title_color};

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

    pub fn show(&mut self, ui: &mut egui::Ui, data_dir: &Path) -> Option<(String, bool)> {
        if !self.initialized {
            self.refresh_logs(data_dir);
        }
        let mut msg = None;
        let path = log_path(data_dir);
        let kb = self.log_bytes as f64 / 1024.0;
        let muted = muted_color();

        egui::Grid::new("grid_diag")
            .num_columns(2)
            .spacing([18.0, 6.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Data folder").color(muted));
                ui.label(egui::RichText::new(data_dir.display().to_string()).monospace());
                ui.end_row();

                ui.label(egui::RichText::new("Log file").color(muted));
                ui.label(
                    egui::RichText::new(format!("{} ({kb:.1} KB)", path.display())).monospace(),
                );
                ui.end_row();

                ui.label(egui::RichText::new("Cached lyrics").color(muted));
                ui.label(format!("{} files", self.cache_count));
                ui.end_row();

                ui.label(egui::RichText::new("Platform").color(muted));
                ui.label(kr_platform::current_platform().name());
                ui.end_row();
            });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if outline_pill_button(ui, "Refresh").clicked() {
                self.refresh_logs(data_dir);
            }
            if outline_pill_button(ui, "Copy Log Path").clicked() {
                ui.ctx().copy_text(path.display().to_string());
                msg = Some(("Log path copied".to_owned(), false));
            }
            if outline_pill_button(ui, "Clear Log").clicked() {
                clear_logs(data_dir);
                self.refresh_logs(data_dir);
                msg = Some(("Logs cleared".to_owned(), false));
            }
        });

        ui.add_space(10.0);
        egui::Frame::new()
            .fill(bg_color())
            .stroke(egui::Stroke::new(1.0, hairline_color()))
            .corner_radius(10.0)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .max_height(180.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        let content = if self.log_text.is_empty() {
                            "No log entries yet."
                        } else {
                            self.log_text.as_str()
                        };
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(content)
                                    .size(11.5)
                                    .color(title_color())
                                    .monospace(),
                            )
                            .selectable(true),
                        );
                    });
            });
        msg
    }
}
