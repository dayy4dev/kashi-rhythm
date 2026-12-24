use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use egui::{Margin, Stroke};
use kr_core::ipc::send_reload_signal;
use kr_core::lyrics::cache::{cache_path, cache_save};
use kr_core::lyrics::offsets::{
    MAX_TRACK_OFFSET_SECS, MIN_TRACK_OFFSET_SECS, get_track_offset, set_track_offset,
};
use kr_core::lyrics::providers::{LyricCandidate, LyricsClient, has_word_timings};

use crate::theme::{
    CONTROL_RADIUS, accent_button, border_subtle, form_row, ghost_button_sm, offset_value_editor,
    pill_tag, section_card_with_desc, surface_elevated, text_muted, text_primary, text_secondary,
};

enum SearchMessage {
    Results(Vec<LyricCandidate>),
    Applied {
        title: String,
        provider: String,
        count: usize,
    },
    Error(String),
}

#[derive(Default)]
pub(crate) struct LyricsToolsState {
    pub(crate) query: String,
    pub(crate) lrc_paste: String,
    pub(crate) results: Vec<LyricCandidate>,
    pub(crate) searching: bool,
    pub(crate) applying: bool,
    pub(crate) last_track_key: String,
    pub(crate) offset_value: f32,
    rx: Option<Receiver<SearchMessage>>,
}

impl LyricsToolsState {
    pub(crate) fn sync_track(&mut self, data_dir: &Path, title: &str, artist: &str) {
        let key = format!("{}|{}", title.trim(), artist.trim());
        if key == self.last_track_key {
            return;
        }
        self.last_track_key = key;
        if title.trim().is_empty() {
            self.offset_value = 0.0;
        } else {
            self.offset_value = get_track_offset(data_dir, title, artist);
            if self.query.trim().is_empty() {
                self.query = if artist.trim().is_empty() {
                    title.trim().to_owned()
                } else {
                    format!("{} {}", title.trim(), artist.trim())
                };
            }
        }
    }

    pub(crate) fn poll(&mut self, ctx: &egui::Context) -> Option<(String, bool)> {
        let mut feedback = None;
        let mut done = false;
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    SearchMessage::Results(items) => {
                        self.searching = false;
                        let count = items.len();
                        self.results = items;
                        done = true;
                        feedback = Some((
                            if count == 0 {
                                "No synced lyrics found for query".to_owned()
                            } else {
                                format!("Found {count} lyric candidates")
                            },
                            count == 0,
                        ));
                    }
                    SearchMessage::Applied {
                        title,
                        provider,
                        count,
                    } => {
                        self.applying = false;
                        done = true;
                        feedback = Some((
                            format!("Applied {provider} lyrics ({count} lines) to {title}"),
                            false,
                        ));
                    }
                    SearchMessage::Error(err) => {
                        self.searching = false;
                        self.applying = false;
                        done = true;
                        feedback = Some((err, true));
                    }
                }
            }
        }
        if done {
            self.rx = None;
        } else if self.searching || self.applying {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        feedback
    }

    fn start_search(&mut self) {
        let query = self.query.trim().to_owned();
        if query.is_empty() || self.searching || self.applying {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.searching = true;
        self.results.clear();
        let _ = thread::Builder::new()
            .name("kr-ui-lyric-search".to_owned())
            .spawn(move || {
                let client = LyricsClient::new();
                let candidates = client.search_candidates(&query, 6);
                let _ = tx.send(SearchMessage::Results(candidates));
            });
    }

    fn start_apply(
        &mut self,
        candidate: LyricCandidate,
        data_dir: &Path,
        target_title: String,
        target_artist: String,
        duration_secs: f64,
    ) {
        if self.searching || self.applying || target_title.trim().is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.applying = true;
        let cache_dir = data_dir.join("cache");
        let ipc_dir = data_dir.to_path_buf();
        let provider_name = candidate.provider.label().to_owned();
        let _ = thread::Builder::new()
            .name("kr-ui-lyric-apply".to_owned())
            .spawn(move || {
                let client = LyricsClient::new();
                let Some(lines) =
                    client.fetch_candidate_lyrics(&candidate, &target_title, &target_artist)
                else {
                    let _ = tx.send(SearchMessage::Error(format!(
                        "No synced lyrics available from {provider_name}"
                    )));
                    return;
                };
                let count = lines.len();
                let is_final = has_word_timings(&lines);
                if let Err(err) = cache_save(
                    &cache_dir,
                    &target_title,
                    &target_artist,
                    duration_secs,
                    Some(&lines),
                    is_final,
                    "",
                ) {
                    let _ = tx.send(SearchMessage::Error(format!(
                        "Failed to save lyrics: {err}"
                    )));
                    return;
                }
                let _ = send_reload_signal(&ipc_dir);
                let _ = tx.send(SearchMessage::Applied {
                    title: target_title,
                    provider: provider_name,
                    count,
                });
            });
    }
}

fn format_duration(secs: f64) -> String {
    if secs <= 0.0 {
        return "--:--".to_owned();
    }
    let total = secs.round() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

pub(crate) fn render_lyrics_tools(
    ui: &mut egui::Ui,
    state: &mut LyricsToolsState,
    data_dir: &Path,
    global_offset: &mut f32,
    track_title: Option<&str>,
    track_artist: Option<&str>,
    duration_secs: f64,
) -> (bool, Option<(String, bool)>) {
    let title = track_title.unwrap_or("").trim();
    let artist = track_artist.unwrap_or("").trim();
    state.sync_track(data_dir, title, artist);
    let mut feedback = state.poll(ui.ctx());
    let mut global_changed = false;
    let has_track = !title.is_empty();

    section_card_with_desc(
        ui,
        "Timing Offset",
        Some("Adjust the global delay for all songs or fine-tune the currently playing track."),
        |ui| {
            form_row(ui, "Global offset", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width = 210.0;
                    global_changed |= ui
                        .add(
                            egui::Slider::new(global_offset, -5.0..=5.0)
                                .step_by(0.1)
                                .show_value(false),
                        )
                        .changed();
                    let (ed_changed, was_reset) = offset_value_editor(
                        ui,
                        "sources_global_offset",
                        global_offset,
                        -5.0,
                        5.0,
                        1,
                    );
                    global_changed |= ed_changed;
                    if was_reset {
                        feedback = Some(("Global offset reset to 0.0 s".to_owned(), false));
                    }
                });
            });
            ui.add_space(10.0);

            if !has_track {
                ui.label(
                    egui::RichText::new("Play a track to adjust its individual timing offset.")
                        .size(12.0)
                        .color(text_muted())
                        .italics(),
                );
                return;
            }
            let display_track = if artist.is_empty() {
                title.to_owned()
            } else {
                format!("{title} - {artist}")
            };
            ui.label(
                egui::RichText::new(display_track)
                    .size(12.5)
                    .strong()
                    .color(text_primary()),
            );
            ui.add_space(6.0);
            form_row(ui, "Track offset", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width = 210.0;
                    ui.add(
                        egui::Slider::new(
                            &mut state.offset_value,
                            MIN_TRACK_OFFSET_SECS..=MAX_TRACK_OFFSET_SECS,
                        )
                        .step_by(0.1)
                        .show_value(false),
                    );
                    let (_, was_reset) = offset_value_editor(
                        ui,
                        "sources_track_offset",
                        &mut state.offset_value,
                        MIN_TRACK_OFFSET_SECS,
                        MAX_TRACK_OFFSET_SECS,
                        2,
                    );
                    if was_reset {
                        match set_track_offset(data_dir, title, artist, 0.0) {
                            Ok(()) => {
                                let _ = send_reload_signal(data_dir);
                                feedback = Some(("Track offset cleared".to_owned(), false));
                            }
                            Err(err) => {
                                feedback = Some((format!("Failed to clear offset: {err}"), true));
                            }
                        }
                    }
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if accent_button(ui, "Save Offset").clicked() {
                    match set_track_offset(data_dir, title, artist, state.offset_value) {
                        Ok(()) => {
                            let _ = send_reload_signal(data_dir);
                            feedback = Some((
                                format!("Saved track offset ({:+.2} s)", state.offset_value),
                                false,
                            ));
                        }
                        Err(err) => {
                            feedback = Some((format!("Failed to save offset: {err}"), true));
                        }
                    }
                }
            });
        },
    );

    ui.add_space(14.0);
    section_card_with_desc(
        ui,
        "Manual Lyrics Override",
        Some(
            "Search NetEase and LRCLIB to pick a different synced lyric match for the current track.",
        ),
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut state.query)
                        .desired_width(260.0)
                        .margin(egui::Margin::symmetric(8, 5))
                        .hint_text("Search song title and artist"),
                );
                ui.add_space(4.0);
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let search_label = if state.searching {
                    "Searching..."
                } else {
                    "Search"
                };
                let search_clicked = ui
                    .add_enabled_ui(!state.searching && !state.applying, |ui| {
                        accent_button(ui, search_label).clicked()
                    })
                    .inner;
                if (search_clicked || enter) && !state.searching && !state.applying {
                    state.start_search();
                }
                if has_track && ghost_button_sm(ui, "Use Current").clicked() {
                    state.query = if artist.is_empty() {
                        title.to_owned()
                    } else {
                        format!("{title} {artist}")
                    };
                }
                if has_track && ghost_button_sm(ui, "Reload Cache").clicked() {
                    let path = cache_path(&data_dir.join("cache"), title, artist);
                    let _ = fs::remove_file(&path);
                    let _ = send_reload_signal(data_dir);
                    feedback = Some((
                        "Cleared track cache and requested fresh lyrics".to_owned(),
                        false,
                    ));
                }
            });

            if !state.results.is_empty() {
                ui.add_space(10.0);
                let mut chosen = None;
                for (idx, item) in state.results.iter().enumerate() {
                    egui::Frame::new()
                        .fill(surface_elevated())
                        .stroke(Stroke::new(1.0, border_subtle()))
                        .corner_radius(CONTROL_RADIUS)
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let info_w = (ui.available_width() - 80.0).max(160.0);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(info_w, 0.0),
                                    egui::Layout::top_down(egui::Align::LEFT),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.y = 3.0;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            ui.label(
                                                egui::RichText::new(&item.title)
                                                    .size(12.5)
                                                    .strong()
                                                    .color(text_primary()),
                                            );
                                            pill_tag(ui, item.provider.label());
                                        });
                                        let meta = format!(
                                            "{} | {}",
                                            if item.artist.is_empty() {
                                                "Unknown artist"
                                            } else {
                                                &item.artist
                                            },
                                            format_duration(item.duration_secs)
                                        );
                                        ui.label(
                                            egui::RichText::new(meta)
                                                .size(11.0)
                                                .color(text_secondary()),
                                        );
                                    },
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let can_apply =
                                            has_track && !state.applying && !state.searching;
                                        let label = if state.applying { "..." } else { "Apply" };
                                        if ui
                                            .add_enabled(can_apply, egui::Button::new(label))
                                            .clicked()
                                        {
                                            chosen = Some(idx);
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(6.0);
                }
                if let Some(idx) = chosen {
                    let candidate = state.results[idx].clone();
                    state.start_apply(
                        candidate,
                        data_dir,
                        title.to_owned(),
                        artist.to_owned(),
                        duration_secs,
                    );
                }
            } else if !has_track {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("Play a track before applying a manual override.")
                        .size(11.5)
                        .color(text_muted())
                        .italics(),
                );
            }

            if has_track {
                ui.add_space(10.0);
                ui.collapsing("Paste LRC text manually", |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut state.lrc_paste)
                            .desired_rows(5)
                            .desired_width(ui.available_width())
                            .hint_text("[00:12.34] Paste synced LRC lines here"),
                    );
                    ui.add_space(8.0);
                    if accent_button(ui, "Apply Pasted LRC").clicked() {
                        let parsed = kr_core::lyrics::parsing::parse_lrc(&state.lrc_paste);
                        let cleaned = kr_core::lyrics::providers::tidy(parsed, title, artist);
                        if cleaned.is_empty() {
                            feedback =
                                Some(("No valid timestamped LRC lines found".to_owned(), true));
                        } else {
                            let count = cleaned.len();
                            match cache_save(
                                &data_dir.join("cache"),
                                title,
                                artist,
                                duration_secs,
                                Some(&cleaned),
                                true,
                                "",
                            ) {
                                Ok(()) => {
                                    let _ = send_reload_signal(data_dir);
                                    state.lrc_paste.clear();
                                    feedback = Some((
                                        format!("Applied pasted LRC ({count} lines) to {title}"),
                                        false,
                                    ));
                                }
                                Err(err) => {
                                    feedback =
                                        Some((format!("Failed to save pasted LRC: {err}"), true));
                                }
                            }
                        }
                    }
                });
            }
        },
    );

    (global_changed, feedback)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn formats_track_duration_strings() {
        assert_eq!(format_duration(0.0), "--:--");
        assert_eq!(format_duration(-5.0), "--:--");
        assert_eq!(format_duration(65.2), "1:05");
        assert_eq!(format_duration(239.9), "4:00");
    }

    #[test]
    fn sync_track_loads_offset_and_prefills_query() {
        let dir = std::env::temp_dir().join(format!("kr-ui-lyrics-tools-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        set_track_offset(&dir, "Blue", "Artist", 1.5).expect("save offset");

        let mut state = LyricsToolsState::default();
        state.sync_track(&dir, "Blue", "Artist");
        assert!((state.offset_value - 1.5).abs() < 0.001);
        assert_eq!(state.query, "Blue Artist");

        state.sync_track(&dir, "", "");
        assert_eq!(state.offset_value, 0.0);
        let _ = fs::remove_dir_all(&dir);
    }
}
