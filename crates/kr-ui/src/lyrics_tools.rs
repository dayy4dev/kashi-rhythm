use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use egui::{Margin, Stroke};
use kr_core::ipc::{TrackSyncInfo, read_track_sync, send_reload_signal, write_track_sync};
use kr_core::lyrics::cache::{cache_path, cache_save_meta};
use kr_core::lyrics::offsets::{
    MAX_TRACK_OFFSET_SECS, MIN_TRACK_OFFSET_SECS, get_track_offset, set_track_offset,
    track_offsets_path,
};
use kr_core::lyrics::providers::{LyricCandidate, LyricsClient, has_word_timings};

use crate::theme::{
    CONTROL_RADIUS, accent_button, accent_button_sm, border_subtle, form_row, ghost_button_sm,
    offset_value_editor, pill_tag, section_card_with_desc, surface_elevated, text_muted,
    text_primary, text_secondary, themed_slider_f32,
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
    sync_info: Option<TrackSyncInfo>,
    sync_line_idx: usize,
    last_sync_poll: Option<Instant>,
    last_offsets_mtime: Option<SystemTime>,
    rx: Option<Receiver<SearchMessage>>,
}

impl LyricsToolsState {
    pub(crate) fn sync_track(&mut self, data_dir: &Path, title: &str, artist: &str) {
        let key = format!("{}|{}", title.trim(), artist.trim());
        let track_changed = key != self.last_track_key;
        if track_changed {
            self.last_track_key = key;
            self.sync_line_idx = 0;
            self.last_sync_poll = None;
            self.last_offsets_mtime = fs::metadata(track_offsets_path(data_dir))
                .ok()
                .and_then(|m| m.modified().ok());
            if title.trim().is_empty() {
                self.offset_value = 0.0;
                self.sync_info = None;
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
        if !title.trim().is_empty()
            && self
                .last_sync_poll
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(800))
        {
            self.last_sync_poll = Some(Instant::now());
            let cur_mtime = fs::metadata(track_offsets_path(data_dir))
                .ok()
                .and_then(|m| m.modified().ok());
            if cur_mtime != self.last_offsets_mtime {
                self.last_offsets_mtime = cur_mtime;
                self.offset_value = get_track_offset(data_dir, title, artist);
            }
            self.sync_info = read_track_sync(data_dir).filter(|info| {
                info.title.trim().eq_ignore_ascii_case(title.trim())
                    && info.artist.trim().eq_ignore_ascii_case(artist.trim())
            });
            if let Some(info) = &self.sync_info
                && !info.lines.is_empty()
                && self.sync_line_idx >= info.lines.len()
            {
                self.sync_line_idx = 0;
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
        if thread::Builder::new()
            .name("kr-ui-lyric-search".to_owned())
            .spawn(move || {
                let client = LyricsClient::new();
                let candidates = client.search_candidates(&query, 6);
                let _ = tx.send(SearchMessage::Results(candidates));
            })
            .is_err()
        {
            self.searching = false;
            self.rx = None;
        }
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
        if thread::Builder::new()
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
                if let Err(err) = cache_save_meta(
                    &cache_dir,
                    &target_title,
                    &target_artist,
                    duration_secs,
                    Some(&lines),
                    is_final,
                    "",
                    &provider_name,
                    candidate.duration_secs,
                ) {
                    let _ = tx.send(SearchMessage::Error(format!(
                        "Failed to save lyrics: {err}"
                    )));
                    return;
                }
                let preview_lines: Vec<(f64, String)> = lines
                    .iter()
                    .filter(|l| !l.text.trim().is_empty())
                    .take(200)
                    .map(|l| (l.time_secs, l.text.clone()))
                    .collect();
                let _ = write_track_sync(
                    &ipc_dir,
                    &TrackSyncInfo {
                        title: target_title.clone(),
                        artist: target_artist.clone(),
                        source: provider_name.clone(),
                        lyrics_duration_secs: candidate.duration_secs,
                        lines: preview_lines,
                    },
                );
                let _ = send_reload_signal(&ipc_dir);
                let _ = tx.send(SearchMessage::Applied {
                    title: target_title,
                    provider: provider_name,
                    count,
                });
            })
            .is_err()
        {
            self.applying = false;
            self.rx = None;
        }
    }
}

fn format_duration(secs: f64) -> String {
    if secs <= 0.0 {
        return "--:--".to_owned();
    }
    let total = secs.round() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_lyrics_tools(
    ui: &mut egui::Ui,
    state: &mut LyricsToolsState,
    data_dir: &Path,
    global_offset: &mut f32,
    track_title: Option<&str>,
    track_artist: Option<&str>,
    duration_secs: f64,
    position_secs: f64,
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
                    ui.spacing_mut().slider_width =
                        crate::theme::responsive_slider_width(ui, 154.0);
                    global_changed |=
                        themed_slider_f32(ui, global_offset, -5.0..=5.0, Some(0.05)).changed();
                    let (ed_changed, was_reset) = offset_value_editor(
                        ui,
                        "sources_global_offset",
                        global_offset,
                        -5.0,
                        5.0,
                        2,
                    );
                    global_changed |= ed_changed;
                    if was_reset {
                        feedback = Some(("Global offset reset to 0.00 s".to_owned(), false));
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
                    ui.spacing_mut().slider_width =
                        crate::theme::responsive_slider_width(ui, 154.0);
                    let slider_resp = themed_slider_f32(
                        ui,
                        &mut state.offset_value,
                        MIN_TRACK_OFFSET_SECS..=MAX_TRACK_OFFSET_SECS,
                        Some(0.05),
                    );
                    let (ed_changed, was_reset) = offset_value_editor(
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
                    } else if slider_resp.drag_stopped() || ed_changed {
                        let next = (state.offset_value * 100.0).round() / 100.0;
                        state.offset_value = next;
                        match set_track_offset(data_dir, title, artist, next) {
                            Ok(()) => {
                                let _ = send_reload_signal(data_dir);
                                feedback =
                                    Some((format!("Saved track offset ({next:+.2} s)"), false));
                            }
                            Err(err) => {
                                feedback = Some((format!("Failed to save offset: {err}"), true));
                            }
                        }
                    }
                });
            });
            ui.add_space(6.0);
            let has_ly_dur = state
                .sync_info
                .as_ref()
                .is_some_and(|i| i.lyrics_duration_secs > 0.0);
            if let Some(info) = state.sync_info.as_ref()
                && has_ly_dur
                && duration_secs > 0.0
            {
                let diff = ((info.lyrics_duration_secs - duration_secs) * 10.0).round() / 10.0;
                let src_label = if info.source.is_empty() {
                    "Lyrics"
                } else {
                    info.source.as_str()
                };
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
                    let summary = if diff.abs() < 0.5 {
                        format!(
                            "Player: {}  |  {src_label}: {}  (matched)",
                            format_duration(duration_secs),
                            format_duration(info.lyrics_duration_secs)
                        )
                    } else {
                        format!(
                            "Player: {}  |  {src_label}: {}  (diff: {diff:+.1}s)",
                            format_duration(duration_secs),
                            format_duration(info.lyrics_duration_secs)
                        )
                    };
                    ui.label(egui::RichText::new(summary).size(11.5).color(text_muted()));
                    if diff.abs() >= 0.5
                        && ghost_button_sm(ui, &format!("Apply {diff:+.1}s")).clicked()
                    {
                        let target =
                            (diff as f32).clamp(MIN_TRACK_OFFSET_SECS, MAX_TRACK_OFFSET_SECS);
                        state.offset_value = target;
                        match set_track_offset(data_dir, title, artist, target) {
                            Ok(()) => {
                                let _ = send_reload_signal(data_dir);
                                feedback = Some((
                                    format!("Applied suggested offset ({target:+.2} s)"),
                                    false,
                                ));
                            }
                            Err(err) => {
                                feedback = Some((format!("Failed to save offset: {err}"), true));
                            }
                        }
                    }
                });
                ui.add_space(6.0);
            } else if duration_secs > 0.0 {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
                    ui.label(
                        egui::RichText::new("No provider duration cached yet for this track.")
                            .size(11.5)
                            .color(text_muted()),
                    );
                    if ghost_button_sm(ui, "Re-fetch").clicked() {
                        let _ = fs::remove_file(cache_path(&data_dir.join("cache"), title, artist));
                        let _ = send_reload_signal(data_dir);
                        state.last_sync_poll = None;
                        feedback = Some((format!("Re-fetching lyrics for {title}..."), false));
                    }
                });
                ui.add_space(6.0);
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                if accent_button_sm(ui, "Save Offset").clicked() {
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
                for (lbl, delta) in [
                    ("Too early (-0.5s)", -0.5_f32),
                    ("Too late (+0.5s)", 0.5_f32),
                ] {
                    if ghost_button_sm(ui, lbl).clicked() {
                        let next = (state.offset_value + delta)
                            .clamp(MIN_TRACK_OFFSET_SECS, MAX_TRACK_OFFSET_SECS);
                        let next = (next * 100.0).round() / 100.0;
                        state.offset_value = next;
                        match set_track_offset(data_dir, title, artist, next) {
                            Ok(()) => {
                                let _ = send_reload_signal(data_dir);
                                feedback =
                                    Some((format!("Track offset updated ({next:+.2} s)"), false));
                            }
                            Err(err) => {
                                feedback = Some((format!("Failed to save offset: {err}"), true));
                            }
                        }
                    }
                }
            });
            if let Some(info) = state.sync_info.clone()
                && !info.lines.is_empty()
            {
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(
                        "Same duration but different intro? Pick a line and click when it starts:",
                    )
                    .size(11.5)
                    .color(text_muted()),
                );
                ui.add_space(4.0);
                let idx = state.sync_line_idx.min(info.lines.len() - 1);
                state.sync_line_idx = idx;
                let (target_secs, target_text) = &info.lines[idx];
                let preview = if target_text.chars().count() > 36 {
                    let s: String = target_text.chars().take(35).collect();
                    format!("{s}...")
                } else {
                    target_text.clone()
                };
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    let combo_w = (ui.available_width() - 122.0).clamp(150.0, 280.0);
                    egui::ComboBox::from_id_salt("sources_sync_line_pick")
                        .selected_text(format!("[{}] {preview}", format_duration(*target_secs)))
                        .width(combo_w)
                        .show_ui(ui, |ui| {
                            for (i, (t, txt)) in info.lines.iter().enumerate() {
                                let short = if txt.chars().count() > 42 {
                                    let s: String = txt.chars().take(41).collect();
                                    format!("{s}...")
                                } else {
                                    txt.clone()
                                };
                                ui.selectable_value(
                                    &mut state.sync_line_idx,
                                    i,
                                    format!("[{}] {short}", format_duration(*t)),
                                );
                            }
                        });
                    if ghost_button_sm(ui, "Line starts now").clicked() {
                        let raw_off = *target_secs - position_secs - (*global_offset as f64);
                        let clamped =
                            (raw_off as f32).clamp(MIN_TRACK_OFFSET_SECS, MAX_TRACK_OFFSET_SECS);
                        let rounded = (clamped * 100.0).round() / 100.0;
                        state.offset_value = rounded;
                        match set_track_offset(data_dir, title, artist, rounded) {
                            Ok(()) => {
                                let _ = send_reload_signal(data_dir);
                                feedback = Some((
                                    format!("Synced to \"{preview}\" ({rounded:+.2} s)"),
                                    false,
                                ));
                            }
                            Err(err) => {
                                feedback = Some((format!("Failed to save offset: {err}"), true));
                            }
                        }
                    }
                });
            }
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Tip: + shifts lyrics earlier, - delays lyrics.")
                    .size(11.0)
                    .color(text_muted()),
            );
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
                let query_w = (ui.available_width() - 170.0).clamp(150.0, 280.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut state.query)
                        .desired_width(query_w)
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
                            match cache_save_meta(
                                &data_dir.join("cache"),
                                title,
                                artist,
                                duration_secs,
                                Some(&cleaned),
                                true,
                                "",
                                "Manual LRC",
                                0.0,
                            ) {
                                Ok(()) => {
                                    let preview_lines: Vec<(f64, String)> = cleaned
                                        .iter()
                                        .filter(|l| !l.text.trim().is_empty())
                                        .take(200)
                                        .map(|l| (l.time_secs, l.text.clone()))
                                        .collect();
                                    let _ = write_track_sync(
                                        data_dir,
                                        &TrackSyncInfo {
                                            title: title.to_owned(),
                                            artist: artist.to_owned(),
                                            source: "Manual LRC".to_owned(),
                                            lyrics_duration_secs: 0.0,
                                            lines: preview_lines,
                                        },
                                    );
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
