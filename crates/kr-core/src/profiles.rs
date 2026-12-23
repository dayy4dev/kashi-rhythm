//! Game profiles and forbidden HUD zones (`profiles.json`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::write_atomic;
use crate::stage::RectF;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForbiddenZone {
    #[serde(default, alias = "nom")]
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub l: f32,
    pub h: f32,
}

impl ForbiddenZone {
    pub fn to_rect(&self, screen_w: f32, screen_h: f32) -> RectF {
        RectF::new(
            self.x * screen_w,
            self.y * screen_h,
            self.l * screen_w,
            self.h * screen_h,
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GameProfile {
    #[serde(default, alias = "nom")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub autres_exe: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub titre_contient: String,
    #[serde(default)]
    pub zones_interdites: Vec<ForbiddenZone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conseil_plein_ecran: Option<String>,
}

impl GameProfile {
    pub fn zone_rects(&self, screen_w: f32, screen_h: f32) -> Vec<(String, RectF)> {
        self.zones_interdites
            .iter()
            .map(|z| (z.name.clone(), z.to_rect(screen_w, screen_h)))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileStore {
    #[serde(default)]
    pub _aide: String,
    #[serde(default)]
    pub jeux: BTreeMap<String, GameProfile>,
    #[serde(default)]
    pub jeu_inconnu: GameProfile,
    #[serde(default)]
    pub bureau: GameProfile,
}

fn zone(name: &str, x: f32, y: f32, l: f32, h: f32) -> ForbiddenZone {
    ForbiddenZone {
        name: name.to_owned(),
        x,
        y,
        l,
        h,
    }
}

impl Default for ProfileStore {
    fn default() -> Self {
        let mut jeux = BTreeMap::new();
        jeux.insert(
            "League of Legends.exe".to_owned(),
            GameProfile {
                name: "League of Legends".to_owned(),
                zones_interdites: vec![
                    zone("Combat (center)", 0.26, 0.13, 0.48, 0.65),
                    zone("Abilities, HP, items", 0.24, 0.78, 0.52, 0.22),
                    zone("Minimap", 0.76, 0.64, 0.24, 0.36),
                    zone("Score, KDA, time", 0.68, 0.0, 0.32, 0.07),
                    zone("Chat", 0.0, 0.66, 0.27, 0.34),
                    zone("Announcements", 0.32, 0.04, 0.36, 0.11),
                    zone("Allies / kill feed", 0.88, 0.07, 0.12, 0.57),
                ],
                ..Default::default()
            },
        );
        jeux.insert(
            "Cyberpunk2077.exe".to_owned(),
            GameProfile {
                name: "Cyberpunk 2077".to_owned(),
                zones_interdites: vec![
                    zone("HP, level, effects", 0.0, 0.0, 0.30, 0.16),
                    zone("Holocall", 0.0, 0.16, 0.22, 0.18),
                    zone("Minimap", 0.80, 0.0, 0.20, 0.30),
                    zone("Quest objective", 0.72, 0.28, 0.28, 0.17),
                    zone("Crosshair / combat", 0.33, 0.30, 0.34, 0.40),
                    zone("Dialogue", 0.55, 0.44, 0.30, 0.32),
                    zone("Subtitles", 0.18, 0.78, 0.64, 0.16),
                    zone("Weapons, ammo", 0.74, 0.76, 0.26, 0.24),
                    zone("Notifications", 0.0, 0.68, 0.26, 0.32),
                ],
                ..Default::default()
            },
        );
        jeux.insert(
            "Wow.exe".to_owned(),
            GameProfile {
                name: "World of Warcraft".to_owned(),
                autres_exe: vec![
                    "WowClassic.exe".to_owned(),
                    "WowClassicT.exe".to_owned(),
                    "WowT.exe".to_owned(),
                    "WowB.exe".to_owned(),
                    "Wow-64.exe".to_owned(),
                ],
                zones_interdites: vec![
                    zone("Player / target frames", 0.0, 0.0, 0.30, 0.16),
                    zone("Party / raid", 0.0, 0.16, 0.14, 0.40),
                    zone("Minimap, buffs", 0.70, 0.0, 0.30, 0.22),
                    zone("Quest tracker", 0.80, 0.22, 0.20, 0.38),
                    zone("Zone messages", 0.34, 0.16, 0.32, 0.08),
                    zone("Character / combat", 0.30, 0.24, 0.40, 0.34),
                    zone("Modern portraits", 0.24, 0.58, 0.52, 0.14),
                    zone("Cast bar", 0.38, 0.72, 0.24, 0.08),
                    zone("Action bars", 0.25, 0.82, 0.50, 0.18),
                    zone("Chat", 0.0, 0.62, 0.30, 0.38),
                    zone("Bags, menu", 0.78, 0.80, 0.22, 0.20),
                ],
                ..Default::default()
            },
        );
        jeux.insert(
            "VALORANT-Win64-Shipping.exe".to_owned(),
            GameProfile {
                name: "Valorant".to_owned(),
                zones_interdites: vec![
                    zone("Minimap", 0.0, 0.0, 0.22, 0.36),
                    zone("Score, agents, time", 0.27, 0.0, 0.46, 0.10),
                    zone("Kill feed", 0.76, 0.06, 0.24, 0.22),
                    zone("Crosshair / combat", 0.30, 0.22, 0.40, 0.50),
                    zone("HP, abilities, ammo", 0.22, 0.84, 0.56, 0.16),
                    zone("Chat", 0.0, 0.70, 0.24, 0.22),
                ],
                ..Default::default()
            },
        );
        jeux.insert(
            "FortniteClient-Win64-Shipping.exe".to_owned(),
            GameProfile {
                name: "Fortnite".to_owned(),
                autres_exe: vec![
                    "FortniteClient-Win64-Shipping_EAC_EOS.exe".to_owned(),
                    "FortniteClient-Win64-Shipping_BE.exe".to_owned(),
                ],
                zones_interdites: vec![
                    zone("Minimap", 0.80, 0.0, 0.20, 0.30),
                    zone("Quests", 0.80, 0.30, 0.20, 0.18),
                    zone("Compass", 0.30, 0.0, 0.40, 0.08),
                    zone("Squad", 0.0, 0.03, 0.20, 0.20),
                    zone("Crosshair / combat", 0.32, 0.25, 0.36, 0.45),
                    zone("Kill feed", 0.0, 0.58, 0.24, 0.22),
                    zone("HP, shield", 0.0, 0.84, 0.30, 0.16),
                    zone("Inventory", 0.68, 0.78, 0.32, 0.22),
                ],
                ..Default::default()
            },
        );
        jeux.insert(
            "javaw.exe".to_owned(),
            GameProfile {
                name: "Minecraft".to_owned(),
                autres_exe: vec!["Minecraft.Windows.exe".to_owned(), "java.exe".to_owned()],
                titre_contient: "Minecraft".to_owned(),
                zones_interdites: vec![
                    zone("Hotbar, HP", 0.28, 0.82, 0.44, 0.18),
                    zone("Crosshair", 0.38, 0.32, 0.24, 0.36),
                    zone("Chat", 0.0, 0.55, 0.34, 0.30),
                    zone("Boss bar", 0.30, 0.0, 0.40, 0.08),
                    zone("Effects", 0.88, 0.0, 0.12, 0.14),
                    zone("Scoreboard", 0.84, 0.30, 0.16, 0.36),
                ],
                ..Default::default()
            },
        );
        jeux.insert(
            "GTA5.exe".to_owned(),
            GameProfile {
                name: "GTA V".to_owned(),
                autres_exe: vec![
                    "GTA5_Enhanced.exe".to_owned(),
                    "FiveM_GTAProcess.exe".to_owned(),
                ],
                zones_interdites: vec![
                    zone("Radar", 0.0, 0.74, 0.20, 0.26),
                    zone("Notifications", 0.0, 0.48, 0.20, 0.26),
                    zone("Help", 0.0, 0.0, 0.26, 0.16),
                    zone("Money, weapon, stars", 0.80, 0.0, 0.20, 0.20),
                    zone("Crosshair / action", 0.34, 0.28, 0.32, 0.44),
                    zone("Subtitles", 0.22, 0.84, 0.56, 0.16),
                ],
                ..Default::default()
            },
        );
        jeux.insert(
            "RobloxPlayerBeta.exe".to_owned(),
            GameProfile {
                name: "Roblox".to_owned(),
                zones_interdites: vec![
                    zone("Menu, chat", 0.0, 0.0, 0.30, 0.34),
                    zone("Player list", 0.80, 0.0, 0.20, 0.36),
                    zone("Character / action", 0.32, 0.25, 0.36, 0.45),
                    zone("Hotbar", 0.30, 0.86, 0.40, 0.14),
                ],
                ..Default::default()
            },
        );

        Self {
            _aide: "Zones as screen fractions (0..1): x,y = top-left, l,h = width,height. Press Ctrl+Alt+Z to preview zones.".to_owned(),
            jeux,
            jeu_inconnu: GameProfile {
                name: "Unknown game (fullscreen)".to_owned(),
                zones_interdites: vec![
                    zone("Center", 0.28, 0.22, 0.44, 0.56),
                    zone("Bottom center (HUD)", 0.26, 0.80, 0.48, 0.20),
                    zone("Top center", 0.34, 0.0, 0.32, 0.08),
                ],
                ..Default::default()
            },
            bureau: GameProfile {
                name: "Desktop".to_owned(),
                zones_interdites: Vec::new(),
                ..Default::default()
            },
        }
    }
}

impl ProfileStore {
    pub fn load_or_create(path: &Path) -> Self {
        if !path.exists() {
            let defaults = Self::default();
            let _ = defaults.save_atomic(path);
            return defaults;
        }
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Self>(&text).ok())
            .unwrap_or_default()
    }

    pub fn save_atomic(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        write_atomic(path, json.as_bytes())
    }

    pub fn current_profile<'a>(
        &'a self,
        exe_name: &str,
        window_title: &str,
        fullscreen: bool,
    ) -> (&'a str, &'a GameProfile) {
        let exe_low = exe_name.to_lowercase();
        let title_low = window_title.to_lowercase();
        if !exe_low.is_empty() {
            for (name, prof) in &self.jeux {
                let matched = name.eq_ignore_ascii_case(exe_name)
                    || prof
                        .autres_exe
                        .iter()
                        .any(|alt| alt.eq_ignore_ascii_case(exe_name));
                if !matched {
                    continue;
                }
                if !prof.titre_contient.is_empty()
                    && !title_low.contains(&prof.titre_contient.to_lowercase())
                {
                    continue;
                }
                return (name.as_str(), prof);
            }
        }
        if fullscreen {
            ("jeu_inconnu", &self.jeu_inconnu)
        } else {
            ("bureau", &self.bureau)
        }
    }
}

pub fn captures_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("captures")
}

pub fn capture_path(data_dir: &Path, key: &str) -> PathBuf {
    let raw = if key.is_empty() { "aucun" } else { key };
    let safe: String = raw
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || " ._-".contains(ch) {
                ch
            } else {
                '_'
            }
        })
        .collect();
    captures_dir(data_dir).join(format!("{safe}.jpg"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_known_game_and_alt_exe_and_title_filter() {
        let store = ProfileStore::default();
        let (key, prof) = store.current_profile("VALORANT-Win64-Shipping.exe", "VALORANT", true);
        assert_eq!(key, "VALORANT-Win64-Shipping.exe");
        assert!(!prof.zones_interdites.is_empty());

        let (key_alt, _) = store.current_profile("WowClassic.exe", "World of Warcraft", true);
        assert_eq!(key_alt, "Wow.exe");

        let (mc_ok, _) = store.current_profile("javaw.exe", "Minecraft 1.21", false);
        assert_eq!(mc_ok, "javaw.exe");

        let (mc_miss, _) = store.current_profile("javaw.exe", "IntelliJ IDEA", false);
        assert_eq!(mc_miss, "bureau");

        let (unk, _) = store.current_profile("RandomGame.exe", "Game", true);
        assert_eq!(unk, "jeu_inconnu");
    }

    #[test]
    fn round_trips_profiles_json() {
        let store = ProfileStore::default();
        let json = serde_json::to_string(&store).expect("serialize");
        let parsed: ProfileStore = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed.jeux.len(), store.jeux.len());
        assert_eq!(parsed.jeu_inconnu.zones_interdites.len(), 3);
    }
}
