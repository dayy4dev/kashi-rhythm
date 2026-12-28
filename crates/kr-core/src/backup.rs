use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{Config, write_atomic};
use crate::presets::PresetStore;

pub const BACKUP_VERSION: u32 = 1;
pub const DEFAULT_BACKUP_FILE: &str = "kashi-rhythm-backup.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupBundle {
    pub version: u32,
    pub config: Value,
    #[serde(default)]
    pub presets: PresetStore,
}

impl BackupBundle {
    pub fn export_json(cfg: &Config, presets: &PresetStore) -> Result<String, String> {
        let mut sanitized = cfg.clone();
        sanitized.translation.llm_api_key.clear();
        let cfg_json = sanitized.to_json_pretty().map_err(|e| e.to_string())?;
        let config: Value = serde_json::from_str(&cfg_json).map_err(|e| e.to_string())?;
        let bundle = Self {
            version: BACKUP_VERSION,
            config,
            presets: presets.clone(),
        };
        serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())
    }

    pub fn import_json(json: &str) -> Result<(Config, PresetStore), String> {
        let bundle: Self =
            serde_json::from_str(json).map_err(|e| format!("Invalid backup JSON: {e}"))?;
        if bundle.version == 0 || bundle.version > BACKUP_VERSION {
            return Err(format!("Unsupported backup version: {}", bundle.version));
        }
        let cfg_json = serde_json::to_string(&bundle.config)
            .map_err(|e| format!("Invalid config payload: {e}"))?;
        let cfg = Config::from_json_lossy(&cfg_json);
        Ok((cfg, bundle.presets))
    }

    pub fn save_to_path(path: &Path, cfg: &Config, presets: &PresetStore) -> Result<(), String> {
        let json = Self::export_json(cfg, presets)?;
        write_atomic(path, json.as_bytes()).map_err(|e| format!("Failed to write backup: {e}"))
    }

    pub fn load_from_path(path: &Path) -> Result<(Config, PresetStore), String> {
        let text = fs::read_to_string(path).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => "Backup file not found.".to_owned(),
            _ => format!("Failed to read backup: {e}"),
        })?;
        Self::import_json(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DisplayMode;

    #[test]
    fn round_trips_config_hotkeys_and_presets() {
        let mut cfg = Config {
            mode: DisplayMode::Typewriter,
            scale: 1.3,
            ..Default::default()
        };
        cfg.hotkeys
            .insert("toggle".to_owned(), "Ctrl+Shift+K".to_owned());

        let mut presets = PresetStore::default();
        presets.save_preset("Desk", &cfg).expect("save preset");

        let json = BackupBundle::export_json(&cfg, &presets).expect("export");
        let (restored_cfg, restored_presets) = BackupBundle::import_json(&json).expect("import");

        assert_eq!(restored_cfg.mode, DisplayMode::Typewriter);
        assert!((restored_cfg.scale - 1.3).abs() < 0.001);
        assert_eq!(
            restored_cfg.hotkeys.get("toggle").map(String::as_str),
            Some("Ctrl+Shift+K")
        );
        assert!(restored_presets.matches_config("Desk", &restored_cfg));
    }

    #[test]
    fn rejects_invalid_or_future_backup_payloads() {
        assert!(BackupBundle::import_json("{not json").is_err());
        assert!(
            BackupBundle::import_json(r#"{"version": 99, "config": {}, "presets": {}}"#).is_err()
        );
    }

    #[test]
    fn saves_and_loads_backup_file() {
        let dir = std::env::temp_dir().join(format!("kr-backup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join(DEFAULT_BACKUP_FILE);

        let cfg = Config::default();
        let mut presets = PresetStore::default();
        presets.save_preset("Clean", &cfg).expect("save preset");

        BackupBundle::save_to_path(&path, &cfg, &presets).expect("save file");
        let (loaded_cfg, loaded_presets) = BackupBundle::load_from_path(&path).expect("load file");
        assert_eq!(loaded_cfg, cfg);
        assert_eq!(loaded_presets.names(), vec!["Clean".to_owned()]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_strips_llm_api_key() {
        let mut cfg = Config::default();
        cfg.translation.llm_api_key = "sk-secret-key".to_owned();
        let json = BackupBundle::export_json(&cfg, &PresetStore::default()).expect("export");
        assert!(!json.contains("sk-secret-key"));
    }
}
