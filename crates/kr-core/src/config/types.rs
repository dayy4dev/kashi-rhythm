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
pub enum PaperTranslationStyle {
    #[default]
    Note,
    Clean,
}

impl PaperTranslationStyle {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Clean => "clean",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "clean" => Self::Clean,
            _ => Self::Note,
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
