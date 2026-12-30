use kr_core::config::LlmApiMode;

use super::{TestStatus, TranslationLlmUiState};
use crate::theme::{
    CONTROL_RADIUS, border_focus, border_hover, border_subtle, field_bg, surface_card,
    surface_elevated, text_muted, text_primary,
};

pub(super) struct LlmPreset {
    pub(super) name: &'static str,
    pub(super) endpoint: &'static str,
    pub(super) mode: LlmApiMode,
    pub(super) models: &'static [&'static str],
}

pub(super) const LLM_PRESETS: &[LlmPreset] = &[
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

pub(super) fn find_preset(endpoint: &str) -> Option<&'static LlmPreset> {
    let ep = endpoint.trim().trim_end_matches('/');
    LLM_PRESETS.iter().find(|p| p.endpoint == ep)
}

impl TranslationLlmUiState {
    pub(super) fn draw_dropdown_button(ui: &mut egui::Ui, open: bool) -> egui::Response {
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

    pub(super) fn render_model_dropdown(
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
            self.model_menu_open = false;
            self.model_menu_filter = false;
        }
    }
}
