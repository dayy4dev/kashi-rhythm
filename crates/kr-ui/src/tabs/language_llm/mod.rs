mod saved_models;

use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use kr_core::config::{LLM_API_KEY_SECRET, LlmApiMode, TranslationProvider, TranslationSettings};
use kr_core::lyrics::providers::{
    LlmTranslateConfig, fetch_llm_models, is_insecure_remote_http, is_loopback_endpoint, llm_ready,
    normalize_llm_endpoint, test_llm_connection,
};

use crate::theme::{
    CONTROL_RADIUS, INNER_RADIUS, accent_button_sm, border_focus, border_hover, border_subtle,
    chip_button, danger_ghost_button_sm, danger_text, field_bg, form_row, ghost_button_sm, note_bg,
    segmented_bar, success, surface_card, surface_elevated, text_muted, text_primary,
    text_secondary, warn,
};

use self::saved_models::SavedModelDialog;

struct LlmPreset {
    name: &'static str,
    endpoint: &'static str,
    mode: LlmApiMode,
    models: &'static [&'static str],
}

const LLM_PRESETS: &[LlmPreset] = &[
    LlmPreset {
        name: "OpenAI",
        endpoint: "https://api.openai.com/v1",
        mode: LlmApiMode::ChatCompletions,
        models: &["gpt-6-luna", "gpt-6.1-terra", "gpt-6.2-sol"],
    },
    LlmPreset {
        name: "Gemini",
        endpoint: "https://generativelanguage.googleapis.com/v1beta/openai",
        mode: LlmApiMode::ChatCompletions,
        models: &["gemini-3.5-flash-lite", "gemini-3.8-flash"],
    },
    LlmPreset {
        name: "OpenRouter",
        endpoint: "https://openrouter.ai/api/v1",
        mode: LlmApiMode::ChatCompletions,
        models: &[
            "openrouter/free",
            "openai/gpt-6-luna",
            "google/gemini-3.5-flash-lite",
            "anthropic/claude-haiku-5-5",
        ],
    },
    LlmPreset {
        name: "Anthropic",
        endpoint: "https://api.anthropic.com/v1",
        mode: LlmApiMode::AnthropicMessages,
        models: &["claude-haiku-5-5", "claude-sonnet-5-6"],
    },
    LlmPreset {
        name: "DeepSeek",
        endpoint: "https://api.deepseek.com/v1",
        mode: LlmApiMode::ChatCompletions,
        models: &["deepseek-flash"],
    },
    LlmPreset {
        name: "Groq",
        endpoint: "https://api.groq.com/openai/v1",
        mode: LlmApiMode::ChatCompletions,
        models: &[
            "openai/gpt-oss-20b",
            "llama-3.1-8b-instant",
            "qwen/qwen3.8-27b",
        ],
    },
    LlmPreset {
        name: "OpenCode",
        endpoint: "https://opencode.ai/zen/v1",
        mode: LlmApiMode::ChatCompletions,
        models: &["deepseek-v4-flash-free", "big-pickle", "mimo-v2.5-free"],
    },
    LlmPreset {
        name: "Ollama",
        endpoint: "http://localhost:11434/v1",
        mode: LlmApiMode::ChatCompletions,
        models: &["qwen3:8b", "llama3.2", "gemma3:4b"],
    },
];

fn find_preset(endpoint: &str) -> Option<&'static LlmPreset> {
    let ep = endpoint.trim().trim_end_matches('/');
    LLM_PRESETS.iter().find(|p| p.endpoint == ep)
}

enum TestStatus {
    Idle,
    Running,
    Ok(String),
    Err(String),
}

enum ModelsStatus {
    Idle,
    Running,
    Ok(usize),
    Err(String),
}

pub(crate) struct TranslationLlmUiState {
    endpoint_draft: String,
    mode_draft: LlmApiMode,
    model_draft: String,
    api_key_draft: String,
    custom_mode: bool,
    active_saved_idx: Option<usize>,
    saved_dialog: SavedModelDialog,
    has_saved_key: bool,
    show_key: bool,
    model_menu_open: bool,
    model_menu_filter: bool,
    fetched_models: Vec<String>,
    models_status: ModelsStatus,
    models_rx: Option<Receiver<Result<Vec<String>, String>>>,
    test_status: TestStatus,
    test_rx: Option<Receiver<Result<String, String>>>,
    vault_error: Option<String>,
}

impl TranslationLlmUiState {
    pub(crate) fn from_settings(settings: &TranslationSettings) -> Self {
        let has_saved_key = kr_platform::current_platform()
            .get_secret(LLM_API_KEY_SECRET)
            .is_some();
        let ep = settings.llm_endpoint.trim();
        let custom_mode = !ep.is_empty() && find_preset(ep).is_none();
        let active_saved_idx = settings.llm_saved_models.iter().position(|m| {
            m.endpoint == ep
                && m.model == settings.llm_model.trim()
                && LlmApiMode::from_code(&m.mode) == settings.llm_mode
        });
        Self {
            endpoint_draft: settings.llm_endpoint.clone(),
            mode_draft: settings.llm_mode,
            model_draft: settings.llm_model.clone(),
            api_key_draft: String::new(),
            custom_mode,
            active_saved_idx,
            saved_dialog: SavedModelDialog::None,
            has_saved_key,
            show_key: false,
            model_menu_open: false,
            model_menu_filter: false,
            fetched_models: Vec::new(),
            models_status: ModelsStatus::Idle,
            models_rx: None,
            test_status: TestStatus::Idle,
            test_rx: None,
            vault_error: None,
        }
    }

    pub(crate) fn has_active_overlay(&self) -> bool {
        self.model_menu_open || !matches!(self.saved_dialog, SavedModelDialog::None)
    }

    pub(crate) fn sync_from_settings(&mut self, settings: &TranslationSettings) {
        let ep_changed = self.endpoint_draft.trim() != settings.llm_endpoint.trim();
        self.endpoint_draft = settings.llm_endpoint.clone();
        self.mode_draft = settings.llm_mode;
        self.model_draft = settings.llm_model.clone();
        if ep_changed {
            self.fetched_models.clear();
        }
        self.api_key_draft.clear();
        self.show_key = false;
        self.model_menu_open = false;
        self.model_menu_filter = false;
        self.saved_dialog = SavedModelDialog::None;
        let ep = settings.llm_endpoint.trim();
        self.custom_mode = !ep.is_empty() && find_preset(ep).is_none();
        self.active_saved_idx = settings.llm_saved_models.iter().position(|m| {
            m.endpoint == ep
                && m.model == settings.llm_model.trim()
                && LlmApiMode::from_code(&m.mode) == settings.llm_mode
        });
        self.has_saved_key = kr_platform::current_platform()
            .get_secret(LLM_API_KEY_SECRET)
            .is_some();
        self.test_status = TestStatus::Idle;
        self.test_rx = None;
        self.models_status = ModelsStatus::Idle;
        self.models_rx = None;
        self.vault_error = None;
    }

    fn effective_api_key(&self) -> String {
        let draft = self.api_key_draft.trim();
        if !draft.is_empty() {
            draft.to_owned()
        } else if self.has_saved_key {
            kr_platform::current_platform()
                .get_secret(LLM_API_KEY_SECRET)
                .unwrap_or_default()
        } else {
            String::new()
        }
    }

    fn draft_config(&self, include_saved_key: bool) -> LlmTranslateConfig {
        let api_key = if include_saved_key {
            let draft = self.api_key_draft.trim();
            if !draft.is_empty() {
                draft.to_owned()
            } else if self.has_saved_key {
                "saved".to_owned()
            } else {
                String::new()
            }
        } else {
            self.api_key_draft.trim().to_owned()
        };
        LlmTranslateConfig {
            endpoint: self.endpoint_draft.trim().to_owned(),
            mode: self.mode_draft,
            api_key,
            model: self.model_draft.trim().to_owned(),
        }
    }

    fn suggested_models(&self) -> Vec<String> {
        if !self.fetched_models.is_empty() {
            return self.fetched_models.clone();
        }
        if let Some(preset) = find_preset(&self.endpoint_draft) {
            return preset.models.iter().map(|s| (*s).to_owned()).collect();
        }
        Vec::new()
    }

    fn poll_tasks(&mut self, ctx: &egui::Context) {
        if let Some(ref rx) = self.test_rx {
            match rx.try_recv() {
                Ok(Ok(sample)) => {
                    let text = if sample.trim().is_empty() {
                        "Connected (empty sample response)".to_owned()
                    } else {
                        format!("Connected: {sample}")
                    };
                    self.test_status = TestStatus::Ok(text);
                    self.test_rx = None;
                }
                Ok(Err(err)) => {
                    self.test_status = TestStatus::Err(err);
                    self.test_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.test_status =
                        TestStatus::Err("Connection test stopped unexpectedly.".into());
                    self.test_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(120));
                }
            }
        }
        if let Some(ref rx) = self.models_rx {
            match rx.try_recv() {
                Ok(Ok(models)) => {
                    let count = models.len();
                    self.fetched_models = models;
                    if self.model_draft.trim().is_empty()
                        && let Some(first) = self.fetched_models.first()
                    {
                        self.model_draft = first.clone();
                    }
                    self.models_status = ModelsStatus::Ok(count);
                    self.models_rx = None;
                }
                Ok(Err(err)) => {
                    self.models_status = ModelsStatus::Err(err);
                    self.models_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.models_status = ModelsStatus::Err("Model fetch stopped.".into());
                    self.models_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(120));
                }
            }
        }
    }

    fn start_test(&mut self, target: String) {
        let mut cfg = self.draft_config(false);
        cfg.api_key = self.effective_api_key();
        let (tx, rx) = mpsc::channel();
        self.test_status = TestStatus::Running;
        self.test_rx = Some(rx);
        if thread::Builder::new()
            .name("kr-llm-test".to_owned())
            .spawn(move || {
                let _ = tx.send(test_llm_connection(&cfg, &target));
            })
            .is_err()
        {
            self.test_status = TestStatus::Err("Failed to start connection test thread.".into());
            self.test_rx = None;
        }
    }

    fn start_fetch_models(&mut self) {
        let mut cfg = self.draft_config(false);
        cfg.api_key = self.effective_api_key();
        let (tx, rx) = mpsc::channel();
        self.models_status = ModelsStatus::Running;
        self.models_rx = Some(rx);
        if thread::Builder::new()
            .name("kr-llm-models".to_owned())
            .spawn(move || {
                let _ = tx.send(fetch_llm_models(&cfg));
            })
            .is_err()
        {
            self.models_status = ModelsStatus::Err("Failed to start model fetch thread.".into());
            self.models_rx = None;
        }
    }

    fn draw_dropdown_button(ui: &mut egui::Ui, open: bool) -> egui::Response {
        let size = egui::vec2(27.0, 27.0);
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        let fill = if open || resp.hovered() {
            surface_elevated()
        } else {
            field_bg()
        };
        let stroke = if open || resp.hovered() {
            border_hover()
        } else {
            border_subtle()
        };
        let p = ui.painter();
        p.rect_filled(rect, CONTROL_RADIUS, fill);
        p.rect_stroke(
            rect,
            CONTROL_RADIUS,
            egui::Stroke::new(1.0, stroke),
            egui::StrokeKind::Inside,
        );
        let c = rect.center();
        let w = 4.5;
        let h = 2.6;
        let tri = vec![
            egui::pos2(c.x - w, c.y - h * 0.65),
            egui::pos2(c.x + w, c.y - h * 0.65),
            egui::pos2(c.x, c.y + h * 1.1),
        ];
        p.add(egui::Shape::convex_polygon(
            tri,
            text_primary(),
            egui::Stroke::NONE,
        ));
        if crate::theme::show_focus_ring(&resp) {
            p.rect_stroke(
                rect.expand(1.5),
                CONTROL_RADIUS + 1.0,
                egui::Stroke::new(1.5, border_focus()),
                egui::StrokeKind::Outside,
            );
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Browse models")
    }

    fn render_model_dropdown(
        &mut self,
        ui: &egui::Ui,
        suggestions: &[String],
        input_rect: Option<egui::Rect>,
        dd_rect: Option<egui::Rect>,
    ) {
        if !self.model_menu_open || suggestions.is_empty() {
            return;
        }
        let Some(ir) = input_rect else {
            return;
        };
        let right = dd_rect.map_or(ir.right(), |r| r.right());
        let popup_w = (right - ir.left()).max(220.0);
        let inner_w = (popup_w - 12.0).max(200.0);
        let anchor = egui::pos2(ir.left(), ir.bottom() + 4.0);

        let query = self.model_draft.trim().to_ascii_lowercase();
        let filtered: Vec<&String> = if self.model_menu_filter && !query.is_empty() {
            suggestions
                .iter()
                .filter(|m| m.to_ascii_lowercase().contains(&query))
                .collect()
        } else {
            suggestions.iter().collect()
        };

        let area_resp = egui::Area::new(egui::Id::unique("llm_model_dropdown"))
            .order(egui::Order::Foreground)
            .fixed_pos(anchor)
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(surface_card())
                    .stroke(egui::Stroke::new(1.0, border_hover()))
                    .corner_radius(CONTROL_RADIUS)
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(inner_w);
                        if filtered.is_empty() {
                            ui.label(
                                egui::RichText::new("No matching models found.")
                                    .size(11.5)
                                    .color(text_muted())
                                    .italics(),
                            );
                        } else {
                            let row_w = (inner_w - 8.0).max(160.0);
                            egui::ScrollArea::vertical()
                                .max_height(280.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.set_width(inner_w);
                                    ui.with_layout(
                                        egui::Layout::top_down_justified(egui::Align::LEFT),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            for model in filtered {
                                                let selected =
                                                    self.model_draft.trim() == model.as_str();
                                                let resp = ui.add_sized(
                                                    egui::vec2(row_w, 25.0),
                                                    egui::Button::selectable(
                                                        selected,
                                                        model.as_str(),
                                                    )
                                                    .truncate(),
                                                );
                                                if resp.clicked() {
                                                    self.model_draft = model.clone();
                                                    self.model_menu_open = false;
                                                    self.model_menu_filter = false;
                                                    self.test_status = TestStatus::Idle;
                                                }
                                            }
                                        },
                                    );
                                });
                        }
                    });
            });

        let clicked_outside = ui.input(|i| i.pointer.any_click())
            && !area_resp.response.hovered()
            && !ui.rect_contains_pointer(ir)
            && dd_rect.is_none_or(|r| !ui.rect_contains_pointer(r));
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if clicked_outside || esc {
            if esc {
                crate::theme::mark_escape_consumed(ui.ctx());
            }
            self.model_menu_open = false;
            self.model_menu_filter = false;
        }
    }

    pub(crate) fn render(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut TranslationSettings,
        resolved_target: &str,
    ) -> bool {
        self.poll_tasks(ui.ctx());
        let mut changed = false;

        form_row(ui, "Engine", |ui| {
            changed |= segmented_bar(
                ui,
                &mut settings.provider,
                &[
                    (TranslationProvider::Google, "Google Translate"),
                    (TranslationProvider::Llm, "LLM API (context)"),
                ],
            );
        });

        if settings.provider == TranslationProvider::Google {
            ui.add_space(8.0);
            egui::Frame::new()
                .fill(note_bg())
                .stroke(egui::Stroke::new(1.0, border_subtle()))
                .corner_radius(INNER_RADIUS)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(
                            "Free, no API key needed. Sends lines in song order for better context.",
                        )
                        .size(11.5)
                        .color(text_muted()),
                    );
                });
            return changed;
        }

        ui.add_space(10.0);
        changed |= self.render_saved_models(ui, settings);

        ui.add_space(8.0);
        let ep_trimmed = self.endpoint_draft.trim().trim_end_matches('/').to_owned();
        form_row(ui, "Quick preset", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                for preset in LLM_PRESETS {
                    let active = !self.custom_mode && ep_trimmed == preset.endpoint;
                    if chip_button(ui, preset.name, active).clicked() {
                        self.custom_mode = false;
                        self.endpoint_draft = preset.endpoint.to_owned();
                        self.mode_draft = preset.mode;
                        self.model_draft = preset.models.first().copied().unwrap_or("").to_owned();
                        self.model_menu_open = false;
                        self.model_menu_filter = false;
                        self.fetched_models.clear();
                        self.models_status = ModelsStatus::Idle;
                        self.test_status = TestStatus::Idle;
                    }
                }
                if chip_button(ui, "Custom", self.custom_mode).clicked() {
                    self.custom_mode = true;
                    self.model_menu_open = false;
                    self.model_menu_filter = false;
                    self.fetched_models.clear();
                    self.models_status = ModelsStatus::Idle;
                    self.test_status = TestStatus::Idle;
                }
            });
        });

        if self.custom_mode {
            ui.add_space(8.0);
            form_row(ui, "Endpoint URL", |ui| {
                let w = ui.available_width().clamp(140.0, 380.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.endpoint_draft)
                        .hint_text("https://api.openai.com/v1")
                        .desired_width(w)
                        .margin(egui::Margin::symmetric(8, 5)),
                );
                if resp.changed() {
                    self.fetched_models.clear();
                    self.models_status = ModelsStatus::Idle;
                    self.test_status = TestStatus::Idle;
                }
                ui.add_space(3.0);
                ui.label(
                    egui::RichText::new(
                        "Enter the base URL up to /v1 only. The app appends /chat/completions, /responses, or /messages automatically.",
                    )
                    .size(11.0)
                    .color(text_muted()),
                );
            });

            if is_insecure_remote_http(&self.endpoint_draft) {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Warning: plain HTTP sends your API key without TLS encryption. Use HTTPS whenever possible.",
                    )
                    .size(11.5)
                    .color(warn()),
                );
            }

            ui.add_space(8.0);
            form_row(ui, "API Mode", |ui| {
                if segmented_bar(
                    ui,
                    &mut self.mode_draft,
                    &[
                        (LlmApiMode::Auto, "Auto-detect"),
                        (LlmApiMode::ChatCompletions, "Chat Completions"),
                        (LlmApiMode::Responses, "Responses API"),
                        (LlmApiMode::AnthropicMessages, "Anthropic Messages"),
                    ],
                ) {
                    self.test_status = TestStatus::Idle;
                }
            });
        }

        ui.add_space(8.0);
        let suggestions = self.suggested_models();
        let fetching_models = matches!(self.models_status, ModelsStatus::Running);
        let can_fetch_models =
            normalize_llm_endpoint(&self.endpoint_draft).is_ok() && !fetching_models;
        let mut model_input_rect: Option<egui::Rect> = None;
        let mut dd_button_rect: Option<egui::Rect> = None;

        form_row(ui, "Model", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let extra_w = if !suggestions.is_empty() { 33.0 } else { 0.0 } + 62.0;
                let text_w = (ui.available_width() - extra_w).clamp(100.0, 300.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.model_draft)
                        .hint_text("Type or search model ID")
                        .desired_width(text_w)
                        .margin(egui::Margin::symmetric(8, 5)),
                );
                model_input_rect = Some(resp.rect);
                if resp.changed() {
                    self.test_status = TestStatus::Idle;
                    if !suggestions.is_empty() {
                        self.model_menu_open = true;
                        self.model_menu_filter = true;
                    }
                }
                if !suggestions.is_empty() {
                    let dd_resp = Self::draw_dropdown_button(ui, self.model_menu_open);
                    if dd_resp.clicked() {
                        if self.model_menu_open {
                            self.model_menu_open = false;
                            self.model_menu_filter = false;
                        } else {
                            self.model_menu_open = true;
                            self.model_menu_filter = false;
                        }
                    }
                    dd_button_rect = Some(dd_resp.rect);
                }
                let fetch_label = if fetching_models { "..." } else { "Fetch" };
                if ui
                    .add_enabled_ui(can_fetch_models, |ui| ghost_button_sm(ui, fetch_label))
                    .inner
                    .on_hover_text("Load available models from <endpoint>/models")
                    .clicked()
                {
                    self.start_fetch_models();
                }
            });
            match &self.models_status {
                ModelsStatus::Idle | ModelsStatus::Running => {}
                ModelsStatus::Ok(n) => {
                    ui.add_space(3.0);
                    ui.label(
                        egui::RichText::new(format!("Loaded {n} models from endpoint."))
                            .size(11.0)
                            .color(success()),
                    );
                }
                ModelsStatus::Err(err) => {
                    ui.add_space(3.0);
                    ui.label(egui::RichText::new(err).size(11.0).color(danger_text()));
                }
            }
        });

        self.render_model_dropdown(ui, &suggestions, model_input_rect, dd_button_rect);

        let is_local = is_loopback_endpoint(&self.endpoint_draft);
        ui.add_space(8.0);
        form_row(ui, "API Key", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let key_w = (ui.available_width() - 58.0).clamp(100.0, 320.0);
                let hint = if self.has_saved_key {
                    "Leave blank to keep current key"
                } else if is_local {
                    "Optional for local endpoints"
                } else {
                    "Required for remote endpoints"
                };
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.api_key_draft)
                        .password(!self.show_key)
                        .hint_text(hint)
                        .desired_width(key_w)
                        .margin(egui::Margin::symmetric(8, 5)),
                );
                if resp.changed() {
                    self.test_status = TestStatus::Idle;
                    self.vault_error = None;
                }
                let toggle_label = if self.show_key { "Hide" } else { "Show" };
                if ghost_button_sm(ui, toggle_label).clicked() {
                    self.show_key = !self.show_key;
                }
            });
            if self.has_saved_key {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
                    ui.label(
                        egui::RichText::new("API key stored in Windows Credential Manager.")
                            .size(11.0)
                            .color(success()),
                    );
                    if danger_ghost_button_sm(ui, "Remove key").clicked() {
                        match kr_platform::current_platform().delete_secret(LLM_API_KEY_SECRET) {
                            Ok(()) => {
                                self.has_saved_key = false;
                                self.api_key_draft.clear();
                                self.show_key = false;
                                self.vault_error = None;
                                settings.llm_key_rev = settings.llm_key_rev.wrapping_add(1);
                                changed = true;
                            }
                            Err(err) => self.vault_error = Some(err),
                        }
                    }
                });
            }
        });

        let draft_cfg = self.draft_config(true);
        let endpoint_check = if draft_cfg.endpoint.is_empty() {
            Ok(String::new())
        } else {
            normalize_llm_endpoint(&draft_cfg.endpoint)
        };
        let ready_check = llm_ready(&draft_cfg);

        let normalized_draft = endpoint_check.clone().unwrap_or_default();
        let has_new_key = !self.api_key_draft.trim().is_empty();
        let all_empty = normalized_draft.is_empty() && draft_cfg.model.is_empty() && !has_new_key;
        let differs = normalized_draft != settings.llm_endpoint.trim()
            || self.mode_draft != settings.llm_mode
            || draft_cfg.model != settings.llm_model.trim()
            || has_new_key;
        let can_apply = differs && (all_empty || endpoint_check.is_ok());
        let is_testing = matches!(self.test_status, TestStatus::Running);
        let can_test = ready_check.is_ok() && !is_testing;
        let can_save_model = !draft_cfg.model.is_empty() && endpoint_check.is_ok();

        if self.custom_mode
            && let Err(ref err) = endpoint_check
        {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(err).size(11.5).color(danger_text()));
        }
        if let Some(ref err) = self.vault_error {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(err).size(11.5).color(danger_text()));
        }

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            if ui
                .add_enabled_ui(can_apply, |ui| accent_button_sm(ui, "Apply LLM Settings"))
                .inner
                .clicked()
            {
                let mut ok = true;
                if has_new_key {
                    let key_val = self.api_key_draft.trim().to_owned();
                    match kr_platform::current_platform().set_secret(LLM_API_KEY_SECRET, &key_val) {
                        Ok(()) => {
                            self.has_saved_key = true;
                            self.api_key_draft.clear();
                            self.show_key = false;
                            self.vault_error = None;
                            settings.llm_key_rev = settings.llm_key_rev.wrapping_add(1);
                        }
                        Err(err) => {
                            self.vault_error = Some(err);
                            ok = false;
                        }
                    }
                }
                if ok {
                    self.endpoint_draft = normalized_draft.clone();
                    settings.llm_endpoint = normalized_draft;
                    settings.llm_mode = self.mode_draft;
                    settings.llm_model = draft_cfg.model;
                    changed = true;
                }
            }
            let test_label = if is_testing { "Testing..." } else { "Test" };
            if ui
                .add_enabled_ui(can_test, |ui| ghost_button_sm(ui, test_label))
                .inner
                .clicked()
            {
                self.start_test(resolved_target.to_owned());
            }
            if ui
                .add_enabled_ui(can_save_model, |ui| ghost_button_sm(ui, "Save Model"))
                .inner
                .on_hover_text("Save current endpoint, mode, and model as a reusable preset")
                .clicked()
            {
                self.open_save_model_dialog();
            }
        });

        match &self.test_status {
            TestStatus::Idle => {}
            TestStatus::Running => {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("Sending a one-line lyric test request...")
                        .size(11.5)
                        .color(text_secondary()),
                );
            }
            TestStatus::Ok(msg) => {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(msg).size(11.5).color(success()));
            }
            TestStatus::Err(err) => {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(err).size(11.5).color(danger_text()));
            }
        }

        let saved_marker = if self.has_saved_key {
            "saved".to_owned()
        } else {
            String::new()
        };
        let saved_cfg = LlmTranslateConfig::from_settings(settings, saved_marker);
        if llm_ready(&saved_cfg).is_err() {
            let msg = if ready_check.is_ok() {
                "Unsaved LLM changes. Click Apply LLM Settings to activate."
            } else {
                "Not configured yet. Using Google Translate until endpoint, model, and key (if remote) are applied."
            };
            ui.add_space(6.0);
            ui.label(egui::RichText::new(msg).size(11.5).color(warn()));
        } else if differs {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Unapplied changes. Click Apply LLM Settings to activate.")
                    .size(11.5)
                    .color(warn()),
            );
        }

        ui.add_space(8.0);
        egui::Frame::new()
            .fill(note_bg())
            .stroke(egui::Stroke::new(1.0, border_subtle()))
            .corner_radius(INNER_RADIUS)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    egui::RichText::new(
                        "API key is encrypted in Windows Credential Manager and never written to config.json, backups, or presets. Falls back to Google Translate on error or rate limit.",
                    )
                    .size(11.0)
                    .color(text_muted()),
                );
            });

        changed
    }
}
