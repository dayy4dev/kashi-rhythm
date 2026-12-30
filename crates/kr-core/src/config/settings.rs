use serde::{Deserialize, Serialize};

use super::types::{RgbColor, TranslationTarget};

#[derive(Debug, Clone, PartialEq)]
pub struct ShadowSettings {
    pub enabled: bool,
    pub opacity: f32,
    pub blur: f32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub color: RgbColor,
}

impl Default for ShadowSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            opacity: 0.7,
            blur: 0.6,
            offset_x: 0,
            offset_y: 1,
            color: RgbColor::BLACK,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlowSettings {
    pub enabled: bool,
    pub intensity: f32,
}

impl Default for GlowSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            intensity: 0.8,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutlineSettings {
    pub enabled: bool,
    pub width: f32,
    pub color: RgbColor,
}

impl Default for OutlineSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            width: 1.5,
            color: RgbColor::BLACK,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DepthSettings {
    pub enabled: bool,
    pub layers: i32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub color: RgbColor,
}

impl Default for DepthSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            layers: 2,
            offset_x: 1,
            offset_y: 1,
            color: RgbColor {
                r: 0x61,
                g: 0x62,
                b: 0x80,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RomajiSettings {
    pub enabled: bool,
    pub japanese: bool,
    pub korean: bool,
    pub scale: f32,
    pub gap: i32,
    pub opacity: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: RgbColor,
    pub shadow: bool,
    pub outline: bool,
    pub outline_width: f32,
    pub outline_color: RgbColor,
}

impl Default for RomajiSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            japanese: true,
            korean: true,
            scale: 0.32,
            gap: 1,
            opacity: 0.8,
            bold: true,
            italic: false,
            color: RgbColor::WHITE,
            shadow: true,
            outline: false,
            outline_width: 1.5,
            outline_color: RgbColor::BLACK,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TranslationProvider {
    #[default]
    Google,
    Llm,
}

impl TranslationProvider {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Llm => "llm",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "llm" => Self::Llm,
            _ => Self::Google,
        }
    }
}

pub const LLM_API_KEY_SECRET: &str = "llm_api_key";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LlmApiMode {
    #[default]
    Auto,
    ChatCompletions,
    Responses,
    AnthropicMessages,
}

impl LlmApiMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::ChatCompletions => "chat_completions",
            Self::Responses => "responses",
            Self::AnthropicMessages => "anthropic_messages",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "chat_completions" => Self::ChatCompletions,
            "responses" => Self::Responses,
            "anthropic_messages" => Self::AnthropicMessages,
            _ => Self::Auto,
        }
    }
}

fn default_llm_mode_str() -> String {
    "auto".to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlmSavedModel {
    #[serde(default)]
    pub name: String,
    pub model: String,
    pub endpoint: String,
    #[serde(default = "default_llm_mode_str")]
    pub mode: String,
}

impl LlmSavedModel {
    pub fn display_name(&self) -> &str {
        let trimmed = self.name.trim();
        if trimmed.is_empty() {
            self.model.trim()
        } else {
            trimmed
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TranslationSettings {
    pub enabled: bool,
    pub target: TranslationTarget,
    pub provider: TranslationProvider,
    pub llm_endpoint: String,
    pub llm_mode: LlmApiMode,
    /// Legacy migration slot only; runtime keys live in the OS credential store.
    pub llm_api_key: String,
    pub llm_model: String,
    /// Incremented whenever the OS-stored API key changes so workers refresh cleanly.
    pub llm_key_rev: u64,
    pub llm_saved_models: Vec<LlmSavedModel>,
    pub scale: f32,
    pub gap: i32,
    pub opacity: f32,
    pub bold: bool,
    pub italic: bool,
    pub color: RgbColor,
    pub shadow: bool,
    pub outline: bool,
    pub outline_width: f32,
    pub outline_color: RgbColor,
}

impl Default for TranslationSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            target: TranslationTarget::Auto,
            provider: TranslationProvider::Google,
            llm_endpoint: String::new(),
            llm_mode: LlmApiMode::Auto,
            llm_api_key: String::new(),
            llm_model: String::new(),
            llm_key_rev: 0,
            llm_saved_models: Vec::new(),
            scale: 0.5,
            gap: 2,
            opacity: 0.82,
            bold: true,
            italic: true,
            color: RgbColor::WHITE,
            shadow: true,
            outline: false,
            outline_width: 1.5,
            outline_color: RgbColor::BLACK,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoverCardSettings {
    pub enabled: bool,
    pub scale: f32,
    pub blur: bool,
    pub blur_radius: i32,
    pub opacity: f32,
    pub frost: f32,
    pub duration: f32,
    pub always_show: bool,
}

impl Default for CoverCardSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            scale: 0.6,
            blur: true,
            blur_radius: 18,
            opacity: 0.78,
            frost: 0.1,
            duration: 5.0,
            always_show: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreensaverBgMode {
    Solid,
    Gradient,
    Cover,
    #[default]
    Vinyl,
}

impl ScreensaverBgMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Gradient => "gradient",
            Self::Cover => "cover",
            Self::Vinyl => "vinyl",
        }
    }

    pub fn from_code(s: &str) -> Self {
        match s {
            "solid" => Self::Solid,
            "gradient" => Self::Gradient,
            "cover" => Self::Cover,
            _ => Self::default(),
        }
    }
}

pub const DEFAULT_DISCORD_APP_ID: &str = "1585628312523243614";
pub const KASHI_RHYTHM_REPO_URL: &str = "https://github.com/dayy4dev/kashi-rhythm";
pub const DEFAULT_DISCORD_SMALL_ICON_URL: &str = "kashi_rhythm";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscordSettings {
    pub enabled: bool,
    pub client_id: String,
    pub show_cover: bool,
    pub show_small_image: bool,
    pub small_image_url: String,
    pub show_song_button: bool,
    pub show_button: bool,
    pub clear_on_pause: bool,
    pub hidden_sites: Vec<String>,
}

impl Default for DiscordSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            client_id: String::new(),
            show_cover: true,
            show_small_image: true,
            small_image_url: String::new(),
            show_song_button: true,
            show_button: true,
            clear_on_pause: true,
            hidden_sites: Vec::new(),
        }
    }
}

impl DiscordSettings {
    pub fn effective_client_id(&self) -> &str {
        let trimmed = self.client_id.trim();
        if crate::discord::is_valid_client_id(trimmed) {
            trimmed
        } else {
            DEFAULT_DISCORD_APP_ID
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScreensaverSettings {
    pub bg_mode: ScreensaverBgMode,
    pub bg_color: RgbColor,
    pub monitor: String,
    pub font_scale: f32,
    pub beat_pulse: bool,
    pub start_fullscreen: bool,
    pub hide_cursor: bool,
    pub oled_drift: bool,
    pub show_clock: bool,
    pub show_track: bool,
    pub exit_on_input: bool,
    pub auto_idle_mins: u32,
}

impl Default for ScreensaverSettings {
    fn default() -> Self {
        Self {
            bg_mode: ScreensaverBgMode::Vinyl,
            bg_color: RgbColor {
                r: 0x0A,
                g: 0x0A,
                b: 0x0C,
            },
            monitor: String::new(),
            font_scale: 1.15,
            beat_pulse: false,
            start_fullscreen: true,
            hide_cursor: true,
            oled_drift: false,
            show_clock: true,
            show_track: true,
            exit_on_input: false,
            auto_idle_mins: 0,
        }
    }
}
