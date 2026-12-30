use serde::{Deserialize, Serialize};

pub const RECOMMENDED_FONTS: &[&str] = &[
    "Segoe UI Variable Display",
    "Bahnschrift",
    "Segoe UI Black",
    "Arial Black",
    "Impact",
    "Franklin Gothic Heavy",
    "Gill Sans Ultra Bold",
    "Montserrat",
    "Poppins",
    "Inter",
    "Ink Free",
    "Segoe Print",
    "Cascadia Code",
    "Consolas",
    "Courier New",
    "Georgia",
    "Trebuchet MS",
];

pub fn source_label(app_id: &str) -> String {
    let lower = app_id.to_ascii_lowercase();
    for (needle, label) in [
        ("spotify", "Spotify"),
        ("chrome", "Chrome"),
        ("msedge", "Edge"),
        ("edge", "Edge"),
        ("firefox", "Firefox"),
        ("brave", "Brave"),
        ("opera", "Opera"),
        ("vivaldi", "Vivaldi"),
        ("thebrowsercompany", "Arc"),
        ("music", "Music"),
        ("vlc", "VLC"),
        ("foobar", "foobar2000"),
        ("tidal", "TIDAL"),
        ("deezer", "Deezer"),
        ("ytm", "YouTube Music"),
    ] {
        if lower.contains(needle) {
            return label.to_owned();
        }
    }
    if lower == "arc"
        || lower == "arc.exe"
        || lower.ends_with("\\arc.exe")
        || lower.ends_with("/arc.exe")
    {
        return "Arc".to_owned();
    }
    let trimmed = app_id.split('!').next().unwrap_or(app_id);
    let base = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    base.strip_suffix(".exe")
        .or_else(|| base.strip_suffix(".EXE"))
        .unwrap_or(base)
        .to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0 };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
    };

    pub fn parse_hex(value: &str) -> Option<Self> {
        let hex = value.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Converts to normalized `[r, g, b, a]` floats for WGSL uniforms.
    pub fn to_rgba_f32(self, alpha: f32) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            alpha.clamp(0.0, 1.0),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayMode {
    Classic,
    #[default]
    Edit,
    Typewriter,
}

impl DisplayMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Edit => "edit",
            Self::Typewriter => "typewriter",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "classic" => Self::Classic,
            "typewriter" => Self::Typewriter,
            _ => Self::Edit,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditTemplate {
    #[default]
    Original,
    Block,
    Paper,
    Editorial,
}

impl EditTemplate {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Block => "block",
            Self::Paper => "paper",
            Self::Editorial => "editorial",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "block" => Self::Block,
            "paper" => Self::Paper,
            "editorial" => Self::Editorial,
            _ => Self::Original,
        }
    }

    pub const fn is_templated(self) -> bool {
        !matches!(self, Self::Original)
    }

    pub const fn lead_secs(self) -> f64 {
        match self {
            Self::Original => 0.0,
            Self::Block => 0.12,
            Self::Paper => 0.08,
            Self::Editorial => 0.06,
        }
    }

    pub const fn exit_secs(self) -> f64 {
        match self {
            Self::Original => 0.45,
            Self::Block => 0.17,
            Self::Paper => 0.85,
            Self::Editorial => 0.45,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlockColorMode {
    #[default]
    White,
    Accent,
    Album,
}

impl BlockColorMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Accent => "accent",
            Self::Album => "album",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "accent" => Self::Accent,
            "album" => Self::Album,
            _ => Self::White,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlockCameraFeel {
    #[default]
    Snappy,
    Calm,
}

impl BlockCameraFeel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Snappy => "snappy",
            Self::Calm => "calm",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "calm" => Self::Calm,
            _ => Self::Snappy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Position {
    #[default]
    Left,
    Center,
    Right,
}

impl Position {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "center" => Self::Center,
            "right" => Self::Right,
            _ => Self::Left,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorMode {
    #[default]
    Album,
    White,
    Custom,
}

impl ColorMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Album => "album",
            Self::White => "white",
            Self::Custom => "custom",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "white" => Self::White,
            "custom" => Self::Custom,
            _ => Self::Album,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnimationStyle {
    #[default]
    Kinetic,
    Karaoke,
    Simple,
}

impl AnimationStyle {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Kinetic => "kinetic",
            Self::Karaoke => "karaoke",
            Self::Simple => "simple",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "karaoke" => Self::Karaoke,
            "simple" => Self::Simple,
            // Legacy alias migrated from older configs.
            "pop" | "kinetic" => Self::Kinetic,
            _ => Self::Kinetic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeldStyle {
    Kinetic,
    Float,
    Glow,
    #[default]
    Stretch,
    Shimmer,
    Wave,
    Off,
}

impl HeldStyle {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Kinetic => "kinetic",
            Self::Float => "float",
            Self::Glow => "glow",
            Self::Stretch => "stretch",
            Self::Shimmer => "shimmer",
            Self::Wave => "wave",
            Self::Off => "off",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "float" => Self::Float,
            "glow" => Self::Glow,
            "kinetic" => Self::Kinetic,
            "shimmer" => Self::Shimmer,
            "wave" => Self::Wave,
            "off" => Self::Off,
            _ => Self::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InterludeStyle {
    Dots,
    CountdownRing,
    Waveform,
    #[default]
    Spectrum,
    Spark,
}

impl InterludeStyle {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dots => "dots",
            Self::CountdownRing => "ring",
            Self::Waveform => "waveform",
            Self::Spectrum => "spectrum",
            Self::Spark => "spark",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "dots" => Self::Dots,
            "ring" | "countdown_ring" => Self::CountdownRing,
            "waveform" => Self::Waveform,
            "spark" => Self::Spark,
            _ => Self::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TitleDropMode {
    Always,
    Desktop,
    #[default]
    Never,
}

impl TitleDropMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Desktop => "desktop",
            Self::Never => "never",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "always" => Self::Always,
            "desktop" => Self::Desktop,
            _ => Self::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LyricSource {
    #[default]
    Auto,
    LrcLib,
    NetEase,
}

impl LyricSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::LrcLib => "lrclib",
            Self::NetEase => "netease",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "lrclib" => Self::LrcLib,
            "netease" => Self::NetEase,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TranslationTarget {
    #[default]
    Auto,
    Indonesian,
    English,
    French,
    Spanish,
    SimplifiedChinese,
    Russian,
    Japanese,
    Korean,
}

impl TranslationTarget {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Indonesian => "id",
            Self::English => "en",
            Self::French => "fr",
            Self::Spanish => "es",
            Self::SimplifiedChinese => "zh-CN",
            Self::Russian => "ru",
            Self::Japanese => "ja",
            Self::Korean => "ko",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "id" => Self::Indonesian,
            "en" => Self::English,
            "fr" => Self::French,
            "es" => Self::Spanish,
            "zh-CN" => Self::SimplifiedChinese,
            "ru" => Self::Russian,
            "ja" => Self::Japanese,
            "ko" => Self::Korean,
            _ => Self::Auto,
        }
    }

    pub fn resolve(self, ui_lang: &str) -> &str {
        match self {
            Self::Auto => match ui_lang {
                "zh" => "zh-CN",
                other => other,
            },
            specific => specific.code(),
        }
    }
}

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
    pub italic: bool,
    pub color: RgbColor,
    pub shadow: bool,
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
            italic: false,
            color: RgbColor::WHITE,
            shadow: true,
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
    pub italic: bool,
    pub color: RgbColor,
    pub shadow: bool,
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
            italic: true,
            color: RgbColor::WHITE,
            shadow: true,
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
