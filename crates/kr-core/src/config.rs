//! Application configuration schema (`config.json`).

use std::fs;
use std::io;
use std::path::Path;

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
        ("arc", "Arc"),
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
    let trimmed = app_id.split('!').next().unwrap_or(app_id);
    let base = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    base.strip_suffix(".exe")
        .or_else(|| base.strip_suffix(".EXE"))
        .unwrap_or(base)
        .to_owned()
}

/// RGB color parsed from `#RRGGBB`.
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

    /// Parses a `#RRGGBB` string, returning `None` if malformed.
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
}

impl ColorMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Album => "album",
            Self::White => "white",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "white" => Self::White,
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
    #[default]
    Kinetic,
    Float,
    Glow,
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
            "stretch" => Self::Stretch,
            "shimmer" => Self::Shimmer,
            "wave" => Self::Wave,
            "off" => Self::Off,
            _ => Self::Kinetic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TitleDropMode {
    #[default]
    Always,
    Desktop,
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
            "desktop" => Self::Desktop,
            "never" => Self::Never,
            _ => Self::Always,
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

    /// Resolves `Auto` against the UI language code.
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
            enabled: false,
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

#[derive(Debug, Clone, PartialEq)]
pub struct TranslationSettings {
    pub enabled: bool,
    pub target: TranslationTarget,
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
            scale: 1.0,
            blur: true,
            blur_radius: 18,
            opacity: 0.78,
            frost: 0.1,
            duration: 5.0,
            always_show: false,
        }
    }
}

/// Background fill mode for the Screen Saver / Stage window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreensaverBgMode {
    #[default]
    Solid,
    Gradient,
    Cover,
}

impl ScreensaverBgMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Gradient => "gradient",
            Self::Cover => "cover",
        }
    }

    pub fn from_code(s: &str) -> Self {
        match s {
            "gradient" => Self::Gradient,
            "cover" => Self::Cover,
            _ => Self::Solid,
        }
    }
}

/// Customizable Screen Saver stage window settings.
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
            bg_mode: ScreensaverBgMode::Solid,
            bg_color: RgbColor {
                r: 0x0A,
                g: 0x0A,
                b: 0x0C,
            },
            monitor: String::new(),
            font_scale: 1.15,
            beat_pulse: true,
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

/// Top-level application configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub mode: DisplayMode,
    pub position: Position,
    pub column_custom: bool,
    pub column_x: f32,
    pub column_y: f32,
    pub column_width: f32,
    pub color: ColorMode,
    pub font: String,
    pub style: AnimationStyle,
    pub scale: f32,
    pub offset: f32,
    pub lang: String,
    pub liriqo: bool,
    pub lyrics_source: LyricSource,
    pub beat: bool,
    pub beat_text: bool,
    pub particles: bool,
    pub held_style: HeldStyle,
    pub tilt: bool,
    pub stack: bool,
    pub title_drop: TitleDropMode,
    pub sources_blocked: Vec<String>,
    pub sites_off: Vec<String>,
    pub sites_other: bool,
    pub screen: String,
    pub auto_update_check: bool,
    pub auto_start: bool,
    pub settings_dark: bool,
    pub shadow: ShadowSettings,
    pub glow: GlowSettings,
    pub outline: OutlineSettings,
    pub romaji: RomajiSettings,
    pub translation: TranslationSettings,
    pub card: CoverCardSettings,
    pub screensaver: ScreensaverSettings,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: DisplayMode::default(),
            position: Position::default(),
            column_custom: false,
            column_x: 0.02,
            column_y: 0.04,
            column_width: 0.36,
            color: ColorMode::default(),
            font: "Segoe UI Variable Display".to_owned(),
            style: AnimationStyle::default(),
            scale: 1.0,
            offset: 0.0,
            lang: "en".to_owned(),
            liriqo: true,
            lyrics_source: LyricSource::default(),
            beat: true,
            beat_text: false,
            particles: true,
            held_style: HeldStyle::default(),
            tilt: true,
            stack: true,
            title_drop: TitleDropMode::default(),
            sources_blocked: Vec::new(),
            sites_off: Vec::new(),
            sites_other: false,
            screen: String::new(),
            auto_update_check: true,
            auto_start: true,
            settings_dark: false,
            shadow: ShadowSettings::default(),
            glow: GlowSettings::default(),
            outline: OutlineSettings::default(),
            romaji: RomajiSettings::default(),
            translation: TranslationSettings::default(),
            card: CoverCardSettings::default(),
            screensaver: ScreensaverSettings::default(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
struct RawConfig {
    mode: String,
    position: String,
    column_custom: bool,
    column_x: f32,
    column_y: f32,
    column_width: f32,
    color: String,
    font: String,
    style: String,
    scale: f32,
    offset: f32,
    translation: bool,
    translation_lang: String,
    romaji: bool,
    romaji_japanese: bool,
    romaji_korean: bool,
    shadow_enabled: bool,
    shadow_opacity: f32,
    shadow_blur: f32,
    shadow_offset_x: f32,
    shadow_offset_y: f32,
    shadow_color: String,
    glow_enabled: bool,
    glow_intensity: f32,
    outline_enabled: bool,
    outline_width: f32,
    outline_color: String,
    romaji_scale: f32,
    romaji_gap: f32,
    romaji_opacity: f32,
    romaji_italic: bool,
    romaji_color: String,
    romaji_shadow: bool,
    translation_scale: f32,
    translation_gap: f32,
    translation_opacity: f32,
    translation_italic: bool,
    translation_color: String,
    translation_shadow: bool,
    card: bool,
    card_scale: f32,
    card_blur: bool,
    card_blur_radius: f32,
    card_opacity: f32,
    card_frost: f32,
    card_duration: f32,
    card_always: bool,
    lang: String,
    liriqo: bool,
    lyrics_source: String,
    beat: bool,
    beat_text: bool,
    particles: bool,
    held_style: String,
    tilt: bool,
    stack: bool,
    title_drop: String,
    sources_blocked: Vec<String>,
    sites_off: Vec<String>,
    sites_other: bool,
    screen: String,
    auto_update_check: bool,
    auto_start: bool,
    settings_dark: bool,
    screensaver_bg_mode: String,
    screensaver_bg_color: String,
    screensaver_monitor: String,
    screensaver_font_scale: f32,
    screensaver_beat_pulse: bool,
    screensaver_start_fullscreen: bool,
    screensaver_hide_cursor: bool,
    screensaver_oled_drift: bool,
    screensaver_show_clock: bool,
    screensaver_show_track: bool,
    screensaver_exit_on_input: bool,
    screensaver_auto_idle_mins: u32,
}

impl Default for RawConfig {
    fn default() -> Self {
        Self::from(&Config::default())
    }
}

impl From<&Config> for RawConfig {
    fn from(c: &Config) -> Self {
        Self {
            mode: c.mode.as_str().to_owned(),
            position: c.position.as_str().to_owned(),
            column_custom: c.column_custom,
            column_x: c.column_x,
            column_y: c.column_y,
            column_width: c.column_width,
            color: c.color.as_str().to_owned(),
            font: c.font.clone(),
            style: c.style.as_str().to_owned(),
            scale: c.scale,
            offset: c.offset,
            translation: c.translation.enabled,
            translation_lang: c.translation.target.code().to_owned(),
            romaji: c.romaji.enabled,
            romaji_japanese: c.romaji.japanese,
            romaji_korean: c.romaji.korean,
            shadow_enabled: c.shadow.enabled,
            shadow_opacity: c.shadow.opacity,
            shadow_blur: c.shadow.blur,
            shadow_offset_x: c.shadow.offset_x as f32,
            shadow_offset_y: c.shadow.offset_y as f32,
            shadow_color: c.shadow.color.to_hex(),
            glow_enabled: c.glow.enabled,
            glow_intensity: c.glow.intensity,
            outline_enabled: c.outline.enabled,
            outline_width: c.outline.width,
            outline_color: c.outline.color.to_hex(),
            romaji_scale: c.romaji.scale,
            romaji_gap: c.romaji.gap as f32,
            romaji_opacity: c.romaji.opacity,
            romaji_italic: c.romaji.italic,
            romaji_color: c.romaji.color.to_hex(),
            romaji_shadow: c.romaji.shadow,
            translation_scale: c.translation.scale,
            translation_gap: c.translation.gap as f32,
            translation_opacity: c.translation.opacity,
            translation_italic: c.translation.italic,
            translation_color: c.translation.color.to_hex(),
            translation_shadow: c.translation.shadow,
            card: c.card.enabled,
            card_scale: c.card.scale,
            card_blur: c.card.blur,
            card_blur_radius: c.card.blur_radius as f32,
            card_opacity: c.card.opacity,
            card_frost: c.card.frost,
            card_duration: c.card.duration,
            card_always: c.card.always_show,
            lang: c.lang.clone(),
            liriqo: c.liriqo,
            lyrics_source: c.lyrics_source.as_str().to_owned(),
            beat: c.beat,
            beat_text: c.beat_text,
            particles: c.particles,
            held_style: c.held_style.as_str().to_owned(),
            tilt: c.tilt,
            stack: c.stack,
            title_drop: c.title_drop.as_str().to_owned(),
            sources_blocked: c.sources_blocked.clone(),
            sites_off: c.sites_off.clone(),
            sites_other: c.sites_other,
            screen: c.screen.clone(),
            auto_update_check: c.auto_update_check,
            auto_start: c.auto_start,
            settings_dark: c.settings_dark,
            screensaver_bg_mode: c.screensaver.bg_mode.as_str().to_owned(),
            screensaver_bg_color: c.screensaver.bg_color.to_hex(),
            screensaver_monitor: c.screensaver.monitor.clone(),
            screensaver_font_scale: c.screensaver.font_scale,
            screensaver_beat_pulse: c.screensaver.beat_pulse,
            screensaver_start_fullscreen: c.screensaver.start_fullscreen,
            screensaver_hide_cursor: c.screensaver.hide_cursor,
            screensaver_oled_drift: c.screensaver.oled_drift,
            screensaver_show_clock: c.screensaver.show_clock,
            screensaver_show_track: c.screensaver.show_track,
            screensaver_exit_on_input: c.screensaver.exit_on_input,
            screensaver_auto_idle_mins: c.screensaver.auto_idle_mins,
        }
    }
}

impl From<RawConfig> for Config {
    fn from(r: RawConfig) -> Self {
        let lang = match r.lang.as_str() {
            "en" | "id" | "fr" | "es" | "zh" | "ru" | "ja" => r.lang,
            _ => "en".to_owned(),
        };
        let mut cfg = Self {
            mode: DisplayMode::from_code(&r.mode),
            position: Position::from_code(&r.position),
            column_custom: r.column_custom,
            column_x: r.column_x,
            column_y: r.column_y,
            column_width: r.column_width,
            color: ColorMode::from_code(&r.color),
            font: r.font,
            style: AnimationStyle::from_code(&r.style),
            scale: if r.scale.is_finite() { r.scale } else { 1.0 },
            offset: if r.offset.is_finite() { r.offset } else { 0.0 },
            lang,
            liriqo: r.liriqo,
            lyrics_source: LyricSource::from_code(&r.lyrics_source),
            beat: r.beat,
            beat_text: r.beat_text,
            particles: r.particles,
            held_style: HeldStyle::from_code(&r.held_style),
            tilt: r.tilt,
            stack: r.stack,
            title_drop: TitleDropMode::from_code(&r.title_drop),
            sources_blocked: r.sources_blocked,
            sites_off: r.sites_off,
            sites_other: r.sites_other,
            screen: r.screen,
            auto_update_check: r.auto_update_check,
            auto_start: r.auto_start,
            settings_dark: r.settings_dark,
            shadow: ShadowSettings {
                enabled: r.shadow_enabled,
                opacity: r.shadow_opacity,
                blur: r.shadow_blur,
                offset_x: r.shadow_offset_x.round() as i32,
                offset_y: r.shadow_offset_y.round() as i32,
                color: RgbColor::parse_hex(&r.shadow_color).unwrap_or(RgbColor::BLACK),
            },
            glow: GlowSettings {
                enabled: r.glow_enabled,
                intensity: r.glow_intensity,
            },
            outline: OutlineSettings {
                enabled: r.outline_enabled,
                width: r.outline_width,
                color: RgbColor::parse_hex(&r.outline_color).unwrap_or(RgbColor::BLACK),
            },
            romaji: RomajiSettings {
                enabled: r.romaji,
                japanese: r.romaji_japanese,
                korean: r.romaji_korean,
                scale: r.romaji_scale,
                gap: r.romaji_gap.round() as i32,
                opacity: r.romaji_opacity,
                italic: r.romaji_italic,
                color: RgbColor::parse_hex(&r.romaji_color).unwrap_or(RgbColor::WHITE),
                shadow: r.romaji_shadow,
            },
            translation: TranslationSettings {
                enabled: r.translation,
                target: TranslationTarget::from_code(&r.translation_lang),
                scale: r.translation_scale,
                gap: r.translation_gap.round() as i32,
                opacity: r.translation_opacity,
                italic: r.translation_italic,
                color: RgbColor::parse_hex(&r.translation_color).unwrap_or(RgbColor::WHITE),
                shadow: r.translation_shadow,
            },
            card: CoverCardSettings {
                enabled: r.card,
                scale: if r.card_scale.is_finite() {
                    r.card_scale
                } else {
                    1.0
                },
                blur: r.card_blur,
                blur_radius: r.card_blur_radius.round() as i32,
                opacity: r.card_opacity,
                frost: r.card_frost,
                duration: r.card_duration,
                always_show: r.card_always,
            },
            screensaver: ScreensaverSettings {
                bg_mode: ScreensaverBgMode::from_code(&r.screensaver_bg_mode),
                bg_color: RgbColor::parse_hex(&r.screensaver_bg_color).unwrap_or(RgbColor {
                    r: 0x0A,
                    g: 0x0A,
                    b: 0x0C,
                }),
                monitor: r.screensaver_monitor,
                font_scale: if r.screensaver_font_scale.is_finite() {
                    r.screensaver_font_scale
                } else {
                    1.15
                },
                beat_pulse: r.screensaver_beat_pulse,
                start_fullscreen: r.screensaver_start_fullscreen,
                hide_cursor: r.screensaver_hide_cursor,
                oled_drift: r.screensaver_oled_drift,
                show_clock: r.screensaver_show_clock,
                show_track: r.screensaver_show_track,
                exit_on_input: r.screensaver_exit_on_input,
                auto_idle_mins: r.screensaver_auto_idle_mins,
            },
        };
        cfg.clamp();
        cfg
    }
}

impl Config {
    pub fn clamp(&mut self) {
        self.scale = self.scale.clamp(0.7, 1.6);
        self.column_x = if self.column_x.is_finite() {
            self.column_x.clamp(0.0, 1.0)
        } else {
            0.02
        };
        self.column_y = if self.column_y.is_finite() {
            self.column_y.clamp(0.0, 1.0)
        } else {
            0.04
        };
        self.column_width = if self.column_width.is_finite() {
            self.column_width.clamp(0.18, 0.90)
        } else {
            0.36
        };
        self.shadow.opacity = self.shadow.opacity.clamp(0.0, 1.0);
        self.shadow.blur = self.shadow.blur.clamp(0.0, 2.0);
        self.shadow.offset_x = self.shadow.offset_x.clamp(-16, 16);
        self.shadow.offset_y = self.shadow.offset_y.clamp(-16, 16);
        self.glow.intensity = self.glow.intensity.clamp(0.0, 2.0);
        self.outline.width = self.outline.width.clamp(0.5, 4.0);
        self.romaji.scale = self.romaji.scale.clamp(0.2, 0.6);
        self.romaji.gap = self.romaji.gap.clamp(-6, 16);
        self.romaji.opacity = self.romaji.opacity.clamp(0.2, 1.0);
        self.translation.scale = self.translation.scale.clamp(0.3, 0.8);
        self.translation.gap = self.translation.gap.clamp(-4, 24);
        self.translation.opacity = self.translation.opacity.clamp(0.2, 1.0);
        self.card.scale = self.card.scale.clamp(0.6, 1.6);
        self.screensaver.font_scale = self.screensaver.font_scale.clamp(0.6, 2.2);
        self.card.blur_radius = self.card.blur_radius.clamp(0, 32);
        self.card.opacity = self.card.opacity.clamp(0.35, 1.0);
        self.card.frost = self.card.frost.clamp(0.0, 0.4);
        self.card.duration = self.card.duration.clamp(2.0, 15.0);
        self.screensaver.auto_idle_mins = self.screensaver.auto_idle_mins.min(60);
    }

    pub fn from_json_lossy(json: &str) -> Self {
        serde_json::from_str::<RawConfig>(json)
            .map(Config::from)
            .unwrap_or_default()
    }

    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&RawConfig::from(self))
    }

    /// Loads `config.json` from `path`, returning defaults if missing or unreadable.
    pub fn load_from_path(path: &Path) -> Self {
        fs::read_to_string(path)
            .map(|text| Self::from_json_lossy(&text))
            .unwrap_or_default()
    }

    /// Writes `config.json` atomically via a sibling `.tmp` file and rename.
    pub fn save_atomic(&self, path: &Path) -> io::Result<()> {
        let json = self
            .to_json_pretty()
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        write_atomic(path, json.as_bytes())
    }
}

/// Atomically writes `bytes` to `path` via a sibling temporary file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let tmp_name = format!(
        ".tmp-{}-{}.tmp",
        std::process::id(),
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("kr-data")
    );
    let tmp_path = path.with_file_name(tmp_name);
    if let Err(err) = fs::write(&tmp_path, bytes).and_then(|()| fs::rename(&tmp_path, path)) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_color_round_trip() {
        let color = RgbColor::parse_hex("#1a2b3c").expect("valid hex");
        assert_eq!(color.to_hex(), "#1A2B3C");
        assert!(RgbColor::parse_hex("1a2b3c").is_none());
        assert!(RgbColor::parse_hex("#12345").is_none());
        assert!(RgbColor::parse_hex("#GGGGGG").is_none());
    }

    #[test]
    fn clamp_enforces_fork_bounds() {
        let mut cfg = Config {
            scale: 5.0,
            shadow: ShadowSettings {
                offset_x: 99,
                ..Default::default()
            },
            card: CoverCardSettings {
                blur_radius: 128,
                duration: 0.5,
                ..Default::default()
            },
            translation: TranslationSettings {
                target: TranslationTarget::from_code("id"),
                ..Default::default()
            },
            ..Default::default()
        };
        cfg.clamp();

        assert_eq!(cfg.scale, 1.6);
        assert_eq!(cfg.shadow.offset_x, 16);
        assert_eq!(cfg.card.blur_radius, 32);
        assert_eq!(cfg.card.duration, 2.0);
        assert_eq!(cfg.translation.target.code(), "id");
    }

    #[test]
    fn loads_config_json_and_round_trips() {
        let sample = r##"{
            "mode": "classic",
            "style": "pop",
            "romaji": true,
            "romaji_color": "#ffaa00",
            "translation": true,
            "translation_lang": "id",
            "shadow_offset_x": -20,
            "shadow_offset_y": 3.4,
            "card_blur_radius": 24,
            "card_always": true,
            "unknown_future_key": 123
        }"##;
        let cfg = Config::from_json_lossy(sample);
        assert_eq!(cfg.mode, DisplayMode::Classic);
        assert_eq!(cfg.style, AnimationStyle::Kinetic);
        assert!(cfg.romaji.enabled);
        assert_eq!(cfg.romaji.color.to_hex(), "#FFAA00");
        assert!(cfg.translation.enabled);
        assert_eq!(cfg.translation.target, TranslationTarget::Indonesian);
        assert_eq!(cfg.shadow.offset_x, -16);
        assert_eq!(cfg.shadow.offset_y, 3);
        assert_eq!(cfg.card.blur_radius, 24);
        assert!(cfg.card.always_show);

        let dumped = cfg.to_json_pretty().expect("serialize");
        let reparsed = Config::from_json_lossy(&dumped);
        assert_eq!(cfg, reparsed);
    }
}
