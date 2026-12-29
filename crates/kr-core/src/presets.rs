use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{Config, LlmApiMode, write_atomic};

fn strip_llm_connection(cfg: &mut Config) {
    cfg.translation.llm_endpoint.clear();
    cfg.translation.llm_mode = LlmApiMode::Auto;
    cfg.translation.llm_model.clear();
    cfg.translation.llm_api_key.clear();
    cfg.translation.llm_key_rev = 0;
    cfg.translation.llm_saved_models.clear();
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PresetStore {
    #[serde(default)]
    pub presets: BTreeMap<String, Value>,
}

impl PresetStore {
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save_atomic(&self, path: &Path) -> io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        write_atomic(path, json.as_bytes())
    }

    pub fn names(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn save_preset(&mut self, name: &str, cfg: &Config) -> Result<(), String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Preset name cannot be empty".to_owned());
        }
        let mut sanitized = cfg.clone();
        strip_llm_connection(&mut sanitized);
        let json = sanitized.to_json_pretty().map_err(|e| e.to_string())?;
        let val: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        self.presets.insert(trimmed.to_owned(), val);
        Ok(())
    }

    pub fn get_config(&self, name: &str) -> Option<Config> {
        let val = self.presets.get(name)?;
        let json = serde_json::to_string(val).ok()?;
        Some(Config::from_json_lossy(&json))
    }

    pub fn delete(&mut self, name: &str) -> bool {
        self.presets.remove(name).is_some()
    }

    pub fn rename(&mut self, old: &str, new: &str) -> Result<String, String> {
        let trimmed = new.trim();
        if trimmed.is_empty() {
            return Err("Preset name cannot be empty".to_owned());
        }
        if !self.presets.contains_key(old) {
            return Err(format!("Preset \"{old}\" not found"));
        }
        if trimmed == old {
            return Ok(trimmed.to_owned());
        }
        if self.presets.contains_key(trimmed) {
            return Err(format!("Preset \"{trimmed}\" already exists"));
        }
        if let Some(val) = self.presets.remove(old) {
            self.presets.insert(trimmed.to_owned(), val);
        }
        Ok(trimmed.to_owned())
    }

    /// Normalizes both sides through `Config` so newly added default fields
    /// do not trigger a false dirty state on older presets.
    pub fn matches_config(&self, name: &str, cfg: &Config) -> bool {
        let Some(mut stored) = self.get_config(name) else {
            return false;
        };
        let mut current = cfg.clone();
        strip_llm_connection(&mut stored);
        strip_llm_connection(&mut current);
        let Ok(stored_json) = stored.to_json_pretty() else {
            return false;
        };
        let Ok(current_json) = current.to_json_pretty() else {
            return false;
        };
        let Ok(stored_val) = serde_json::from_str::<Value>(&stored_json) else {
            return false;
        };
        let Ok(current_val) = serde_json::from_str::<Value>(&current_json) else {
            return false;
        };
        stored_val == current_val
    }

    pub fn find_matching(&self, cfg: &Config) -> Option<String> {
        self.presets
            .keys()
            .find(|name| self.matches_config(name, cfg))
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DisplayMode;

    #[test]
    fn saves_loads_and_deletes_presets() {
        let dir = std::env::temp_dir().join(format!("kr-presets-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("presets.json");

        let mut store = PresetStore::default();
        let cfg = Config {
            mode: DisplayMode::Typewriter,
            scale: 1.25,
            column_custom: true,
            column_x: 0.2,
            column_y: 0.7,
            column_width: 0.5,
            ..Default::default()
        };
        store.save_preset("Cinema", &cfg).unwrap();
        store.save_atomic(&path).unwrap();

        let mut loaded = PresetStore::load(&path);
        assert_eq!(loaded.names(), vec!["Cinema".to_owned()]);
        let applied = loaded.get_config("Cinema").unwrap();
        assert_eq!(applied.mode, DisplayMode::Typewriter);
        assert!((applied.scale - 1.25).abs() < 0.001);
        assert!(applied.column_custom);
        assert!((applied.column_y - 0.7).abs() < 0.001);

        assert!(loaded.delete("Cinema"));
        assert!(loaded.names().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn matches_and_renames_presets() {
        let mut store = PresetStore::default();
        let cfg = Config {
            mode: DisplayMode::Classic,
            scale: 1.15,
            ..Default::default()
        };
        store.save_preset("Alpha", &cfg).unwrap();
        store.save_preset("Beta", &Config::default()).unwrap();

        assert!(store.matches_config("Alpha", &cfg));
        assert_eq!(store.find_matching(&cfg).as_deref(), Some("Alpha"));

        let mut modified = cfg.clone();
        modified.scale = 1.4;
        assert!(!store.matches_config("Alpha", &modified));
        assert_eq!(store.find_matching(&modified), None);

        assert!(store.rename("Alpha", "Beta").is_err());
        assert!(store.rename("Alpha", "   ").is_err());
        assert_eq!(store.rename("Alpha", "Gamma").unwrap(), "Gamma");
        assert!(store.matches_config("Gamma", &cfg));
        assert!(!store.presets.contains_key("Alpha"));
    }

    #[test]
    fn presets_ignore_llm_connection_fields() {
        let mut store = PresetStore::default();
        let mut cfg = Config::default();
        cfg.translation.llm_endpoint = "https://example.com/v1".to_owned();
        cfg.translation.llm_mode = LlmApiMode::Responses;
        cfg.translation.llm_model = "my-model".to_owned();
        cfg.translation.llm_key_rev = 4;
        store.save_preset("Main", &cfg).unwrap();

        let loaded = store.get_config("Main").unwrap();
        assert!(loaded.translation.llm_endpoint.is_empty());
        assert_eq!(loaded.translation.llm_mode, LlmApiMode::Auto);
        assert!(loaded.translation.llm_model.is_empty());

        let mut other = cfg.clone();
        other.translation.llm_endpoint = "https://other.example/v1".to_owned();
        other.translation.llm_model = "other-model".to_owned();
        assert!(store.matches_config("Main", &other));
    }
}
