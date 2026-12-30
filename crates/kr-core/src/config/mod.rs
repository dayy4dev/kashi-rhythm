mod raw;
mod settings;
mod types;

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use self::raw::RawConfig;
pub use self::settings::*;
pub use self::types::*;

/// Top-level application configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub mode: DisplayMode,
    pub edit_template: EditTemplate,
    pub edit_allow_bottom: bool,
    pub edit_custom_pos: bool,
    pub edit_x: f32,
    pub edit_y: f32,
    pub block_scale: f32,
    pub block_album: bool,
    pub block_color: BlockColorMode,
    pub block_camera: BlockCameraFeel,
    pub block_glitch: bool,
    pub block_trail: bool,
    pub block_star: bool,
    pub block_pillars: bool,
    pub block_shadow: f32,
    pub block_outline: f32,
    pub block_outline_color: RgbColor,
    pub paper_scale: f32,
    pub paper_washi: bool,
    pub paper_dark: bool,
    pub paper_tilt: f32,
    pub paper_translation_style: PaperTranslationStyle,
    pub editorial_scale: f32,
    pub editorial_accent: bool,
    pub editorial_rules: bool,
    pub editorial_numbers: bool,
    pub editorial_shadow: f32,
    pub editorial_outline: f32,
    pub editorial_outline_color: RgbColor,
    pub position: Position,
    pub column_custom: bool,
    pub column_x: f32,
    pub column_y: f32,
    pub column_width: f32,
    pub color: ColorMode,
    pub text_color: RgbColor,
    pub font: String,
    pub font_bold: bool,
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
    pub interlude_style: InterludeStyle,
    pub tilt: bool,
    pub tilt_strength: f32,
    pub tilt_rotation: f32,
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
    pub depth: DepthSettings,
    pub romaji: RomajiSettings,
    pub translation: TranslationSettings,
    pub card: CoverCardSettings,
    pub screensaver: ScreensaverSettings,
    pub discord: DiscordSettings,
    pub hotkeys: BTreeMap<String, String>,
    pub discord_default_migrated: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: DisplayMode::default(),
            edit_template: EditTemplate::default(),
            edit_allow_bottom: false,
            edit_custom_pos: false,
            edit_x: 0.5,
            edit_y: 0.30,
            block_scale: 1.0,
            block_album: false,
            block_color: BlockColorMode::default(),
            block_camera: BlockCameraFeel::default(),
            block_glitch: true,
            block_trail: true,
            block_star: true,
            block_pillars: true,
            block_shadow: 0.32,
            block_outline: 0.0,
            block_outline_color: RgbColor {
                r: 12,
                g: 12,
                b: 16,
            },
            paper_scale: 0.9,
            paper_washi: true,
            paper_dark: false,
            paper_tilt: 1.0,
            paper_translation_style: PaperTranslationStyle::Note,
            editorial_scale: 1.0,
            editorial_accent: true,
            editorial_rules: true,
            editorial_numbers: true,
            editorial_shadow: 0.30,
            editorial_outline: 0.0,
            editorial_outline_color: RgbColor {
                r: 12,
                g: 12,
                b: 16,
            },
            position: Position::default(),
            column_custom: false,
            column_x: 0.02,
            column_y: 0.04,
            column_width: 0.36,
            color: ColorMode::default(),
            text_color: RgbColor::WHITE,
            font: "Segoe UI Variable Display".to_owned(),
            font_bold: true,
            style: AnimationStyle::default(),
            scale: 0.7,
            offset: 0.0,
            lang: "en".to_owned(),
            liriqo: true,
            lyrics_source: LyricSource::default(),
            beat: true,
            beat_text: false,
            particles: true,
            held_style: HeldStyle::default(),
            interlude_style: InterludeStyle::default(),
            tilt: true,
            tilt_strength: 1.0,
            tilt_rotation: 1.0,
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
            depth: DepthSettings::default(),
            romaji: RomajiSettings::default(),
            translation: TranslationSettings::default(),
            card: CoverCardSettings::default(),
            screensaver: ScreensaverSettings::default(),
            discord: DiscordSettings::default(),
            hotkeys: BTreeMap::new(),
            discord_default_migrated: true,
        }
    }
}

impl Config {
    pub fn active_edit_template(&self) -> EditTemplate {
        if self.mode == DisplayMode::Edit {
            self.edit_template
        } else {
            EditTemplate::Original
        }
    }

    pub fn effective_edit_scale(&self) -> f32 {
        match self.active_edit_template() {
            EditTemplate::Original => self.scale,
            EditTemplate::Block => self.block_scale,
            EditTemplate::Paper => self.paper_scale,
            EditTemplate::Editorial => self.editorial_scale,
        }
    }

    pub fn effective_exit_secs(&self) -> f64 {
        let tpl = self.active_edit_template();
        if tpl == EditTemplate::Block && self.block_camera == BlockCameraFeel::Calm {
            0.22
        } else {
            tpl.exit_secs()
        }
    }

    pub fn clamp(&mut self) {
        let cf = |v: f32, lo: f32, hi: f32, def: f32| {
            if v.is_finite() { v.clamp(lo, hi) } else { def }
        };
        self.scale = cf(self.scale, 0.4, 1.6, 0.7);
        self.offset = cf(self.offset, -5.0, 5.0, 0.0);
        self.edit_x = cf(self.edit_x, 0.10, 0.90, 0.5);
        self.edit_y = cf(self.edit_y, 0.11, 0.89, 0.30);
        self.block_scale = cf(self.block_scale, 0.3, 1.6, 1.0);
        self.paper_scale = cf(self.paper_scale, 0.3, 1.6, 0.9);
        self.editorial_scale = cf(self.editorial_scale, 0.3, 1.6, 1.0);
        self.block_shadow = cf(self.block_shadow, 0.0, 1.0, 0.32);
        self.block_outline = cf(self.block_outline, 0.0, 6.0, 0.0);
        self.paper_tilt = cf(self.paper_tilt, 0.0, 1.5, 1.0);
        self.editorial_shadow = cf(self.editorial_shadow, 0.0, 1.0, 0.30);
        self.editorial_outline = cf(self.editorial_outline, 0.0, 6.0, 0.0);
        self.column_x = cf(self.column_x, 0.0, 1.0, 0.02);
        self.column_y = cf(self.column_y, 0.0, 1.0, 0.04);
        self.column_width = cf(self.column_width, 0.18, 0.90, 0.36);
        self.shadow.opacity = cf(self.shadow.opacity, 0.0, 1.0, 0.7);
        self.shadow.blur = cf(self.shadow.blur, 0.0, 2.0, 0.6);
        self.shadow.offset_x = self.shadow.offset_x.clamp(-16, 16);
        self.shadow.offset_y = self.shadow.offset_y.clamp(-16, 16);
        self.glow.intensity = cf(self.glow.intensity, 0.0, 2.0, 0.8);
        self.outline.width = cf(self.outline.width, 0.5, 4.0, 1.5);
        self.depth.layers = self.depth.layers.clamp(1, 8);
        self.depth.offset_x = self.depth.offset_x.clamp(-4, 4);
        self.depth.offset_y = self.depth.offset_y.clamp(-4, 4);
        self.romaji.scale = cf(self.romaji.scale, 0.2, 0.6, 0.32);
        self.romaji.gap = self.romaji.gap.clamp(-6, 16);
        self.romaji.opacity = cf(self.romaji.opacity, 0.2, 1.0, 0.8);
        self.romaji.outline_width = cf(self.romaji.outline_width, 0.5, 4.0, 1.5);
        self.translation.scale = cf(self.translation.scale, 0.15, 0.8, 0.5);
        self.translation.gap = self.translation.gap.clamp(-4, 24);
        self.translation.opacity = cf(self.translation.opacity, 0.2, 1.0, 0.82);
        self.translation.outline_width = cf(self.translation.outline_width, 0.5, 4.0, 1.5);
        self.card.scale = cf(self.card.scale, 0.6, 1.6, 0.6);
        self.screensaver.font_scale = cf(self.screensaver.font_scale, 0.6, 2.2, 1.15);
        self.card.blur_radius = self.card.blur_radius.clamp(0, 32);
        self.card.opacity = cf(self.card.opacity, 0.35, 1.0, 0.78);
        self.card.frost = cf(self.card.frost, 0.0, 0.4, 0.1);
        self.card.duration = cf(self.card.duration, 2.0, 15.0, 5.0);
        self.tilt_strength = cf(self.tilt_strength, 0.0, 2.0, 1.0);
        self.tilt_rotation = cf(self.tilt_rotation, 0.0, 2.5, 1.0);
        self.screensaver.auto_idle_mins = self.screensaver.auto_idle_mins.min(60);
        self.discord.client_id = self.discord.client_id.trim().to_owned();
        self.translation.llm_endpoint = self.translation.llm_endpoint.trim().to_owned();
        self.translation.llm_api_key = self.translation.llm_api_key.trim().to_owned();
        self.translation.llm_model = self.translation.llm_model.trim().to_owned();
        self.translation.llm_saved_models.retain_mut(|m| {
            m.name = m.name.trim().to_owned();
            m.model = m.model.trim().to_owned();
            m.endpoint = m.endpoint.trim().to_owned();
            if m.name.is_empty() {
                m.name = m.model.clone();
            }
            !m.model.is_empty() && !m.endpoint.is_empty()
        });
        self.translation.llm_saved_models.truncate(20);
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
        Self::load_from_path_raw(path).0
    }

    /// Loads `config.json` and returns the raw file text so callers avoid a second read.
    pub fn load_from_path_raw(path: &Path) -> (Self, Option<String>) {
        let raw = fs::read_to_string(path).ok();
        let mut cfg = raw
            .as_deref()
            .map(Self::from_json_lossy)
            .unwrap_or_default();
        if !cfg.discord_default_migrated {
            cfg.discord.enabled = true;
            cfg.discord_default_migrated = true;
            let _ = cfg.save_atomic(path);
        }
        (cfg, raw)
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
            tilt_strength: 5.0,
            tilt_rotation: -1.0,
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
        assert_eq!(cfg.tilt_strength, 2.0);
        assert_eq!(cfg.tilt_rotation, 0.0);
        assert_eq!(cfg.translation.target.code(), "id");
        let mut small = Config {
            scale: 0.1,
            translation: TranslationSettings {
                scale: 0.05,
                ..Default::default()
            },
            ..Default::default()
        };
        small.clamp();
        assert_eq!(small.scale, 0.4);
        assert_eq!(small.translation.scale, 0.15);
        let mut out_cfg = Config {
            romaji: RomajiSettings {
                outline: true,
                outline_width: 9.0,
                ..Default::default()
            },
            translation: TranslationSettings {
                outline: true,
                outline_width: 0.1,
                ..Default::default()
            },
            ..Default::default()
        };
        out_cfg.clamp();
        assert_eq!(out_cfg.romaji.outline_width, 4.0);
        assert_eq!(out_cfg.translation.outline_width, 0.5);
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

    #[test]
    fn round_trips_discord_settings() {
        let mut cfg = Config::default();
        assert!(cfg.discord.enabled);
        assert_eq!(cfg.discord.effective_client_id(), DEFAULT_DISCORD_APP_ID);

        cfg.discord.enabled = true;
        cfg.discord.client_id = "  123456789012345678  ".to_owned();
        cfg.discord.show_cover = false;
        cfg.discord.show_song_button = false;
        cfg.discord.show_button = true;
        cfg.discord.clear_on_pause = false;
        cfg.clamp();

        let json = cfg.to_json_pretty().expect("serialize");
        let reparsed = Config::from_json_lossy(&json);
        assert_eq!(reparsed.discord, cfg.discord);
        assert_eq!(reparsed.discord.effective_client_id(), "123456789012345678");
    }

    #[test]
    fn round_trips_custom_hotkeys() {
        let mut cfg = Config::default();
        cfg.hotkeys
            .insert("toggle".to_owned(), "Ctrl+Shift+L".to_owned());
        let json = cfg.to_json_pretty().expect("serialize");
        let reparsed = Config::from_json_lossy(&json);
        assert_eq!(
            reparsed.hotkeys.get("toggle").map(String::as_str),
            Some("Ctrl+Shift+L")
        );
    }

    #[test]
    fn round_trips_edit_template_settings_and_clamps() {
        let mut cfg = Config {
            edit_template: EditTemplate::Paper,
            edit_custom_pos: true,
            edit_x: 1.8,
            edit_y: -0.2,
            block_scale: 0.1,
            block_album: true,
            block_color: BlockColorMode::Accent,
            block_camera: BlockCameraFeel::Calm,
            block_glitch: false,
            block_trail: false,
            block_star: false,
            block_pillars: false,
            block_shadow: 1.5,
            block_outline: 9.0,
            block_outline_color: RgbColor {
                r: 255,
                g: 0,
                b: 120,
            },
            paper_scale: 0.3,
            paper_washi: false,
            paper_dark: true,
            paper_tilt: 2.2,
            paper_translation_style: PaperTranslationStyle::Clean,
            editorial_scale: 2.5,
            editorial_accent: false,
            editorial_rules: false,
            editorial_numbers: false,
            editorial_shadow: -0.5,
            editorial_outline: 7.5,
            editorial_outline_color: RgbColor {
                r: 10,
                g: 20,
                b: 30,
            },
            ..Default::default()
        };
        cfg.clamp();
        assert_eq!(cfg.edit_x, 0.90);
        assert_eq!(cfg.edit_y, 0.11);
        assert_eq!(cfg.block_scale, 0.3);
        assert_eq!(cfg.block_shadow, 1.0);
        assert_eq!(cfg.block_outline, 6.0);
        assert_eq!(cfg.paper_scale, 0.3);
        assert_eq!(cfg.paper_tilt, 1.5);
        assert_eq!(cfg.editorial_scale, 1.6);
        assert_eq!(cfg.editorial_shadow, 0.0);
        assert_eq!(cfg.editorial_outline, 6.0);
        assert_eq!(cfg.effective_edit_scale(), 0.3);

        let json = cfg.to_json_pretty().expect("serialize");
        let reparsed = Config::from_json_lossy(&json);
        assert_eq!(reparsed.edit_template, EditTemplate::Paper);
        assert!(reparsed.edit_custom_pos);
        assert_eq!(reparsed.edit_x, 0.90);
        assert_eq!(reparsed.edit_y, 0.11);
        assert_eq!(reparsed.block_scale, 0.3);
        assert!(!reparsed.block_album);
        assert_eq!(reparsed.block_color, BlockColorMode::Accent);
        assert_eq!(reparsed.block_camera, BlockCameraFeel::Calm);
        assert!(!reparsed.block_glitch);
        assert!(!reparsed.block_trail);
        assert!(!reparsed.block_star);
        assert!(!reparsed.block_pillars);
        assert_eq!(reparsed.block_shadow, 1.0);
        assert_eq!(reparsed.block_outline, 6.0);
        assert_eq!(reparsed.block_outline_color.r, 255);
        assert_eq!(reparsed.paper_scale, 0.3);
        assert!(!reparsed.paper_washi);
        assert!(reparsed.paper_dark);
        assert_eq!(reparsed.paper_tilt, 1.5);
        assert_eq!(
            reparsed.paper_translation_style,
            PaperTranslationStyle::Clean
        );
        assert_eq!(reparsed.editorial_scale, 1.6);
        assert!(!reparsed.editorial_accent);
        assert!(!reparsed.editorial_rules);
        assert!(!reparsed.editorial_numbers);
        assert_eq!(reparsed.editorial_shadow, 0.0);
        assert_eq!(reparsed.editorial_outline, 6.0);
        assert_eq!(reparsed.editorial_outline_color.b, 30);

        // Old configs without new fields keep safe defaults matching previous behavior.
        let legacy = Config::from_json_lossy(r#"{"mode":"edit","edit_template":"block"}"#);
        assert_eq!(legacy.block_camera, BlockCameraFeel::Snappy);
        assert!(
            legacy.block_glitch && legacy.block_trail && legacy.block_star && legacy.block_pillars
        );
        assert!((legacy.block_shadow - 0.32).abs() < 0.001);
        assert_eq!(legacy.block_outline, 0.0);
        assert_eq!(legacy.paper_tilt, 1.0);
        assert_eq!(legacy.paper_translation_style, PaperTranslationStyle::Note);
        assert!(legacy.editorial_accent && legacy.editorial_rules && legacy.editorial_numbers);
    }

    #[test]
    fn round_trips_translation_llm_settings() {
        let mut cfg = Config::default();
        cfg.translation.provider = TranslationProvider::Llm;
        cfg.translation.llm_endpoint = "  https://api.openai.com/v1  ".to_owned();
        cfg.translation.llm_mode = LlmApiMode::Responses;
        cfg.translation.llm_api_key = "  sk-test-123  ".to_owned();
        cfg.translation.llm_model = "  gpt-4o-mini  ".to_owned();
        cfg.translation.llm_key_rev = 3;
        cfg.clamp();

        let json = cfg.to_json_pretty().expect("serialize");
        let reparsed = Config::from_json_lossy(&json);
        assert_eq!(reparsed.translation.provider, TranslationProvider::Llm);
        assert_eq!(
            reparsed.translation.llm_endpoint,
            "https://api.openai.com/v1"
        );
        assert_eq!(reparsed.translation.llm_mode, LlmApiMode::Responses);
        assert_eq!(reparsed.translation.llm_api_key, "sk-test-123");
        assert_eq!(reparsed.translation.llm_model, "gpt-4o-mini");
        assert_eq!(reparsed.translation.llm_key_rev, 3);

        let mut clean = cfg;
        clean.translation.llm_api_key.clear();
        let clean_json = clean.to_json_pretty().expect("serialize");
        assert!(!clean_json.contains("translation_llm_api_key"));
    }

    #[test]
    fn source_label_avoids_arc_false_positives() {
        assert_eq!(source_label("StarCraft II.exe"), "StarCraft II");
        assert_eq!(source_label("archive_player.exe"), "archive_player");
        assert_eq!(source_label("Arc.exe"), "Arc");
        assert_eq!(source_label("TheBrowserCompany.Arc_abc!App"), "Arc");
    }
}
