use crate::script::default_demo_script;
use crate::theme::ThemeId;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TextAlignMode {
    Left,
    #[default]
    Center,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub wpm: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub column_width_pct: f32,
    pub focus_y_ratio: f32,
    pub focus_band_height: f32,
    pub focus_dim_amount: f32,
    pub show_focus_band: bool,
    pub show_eyeline_arrows: bool,
    pub show_cues: bool,
    pub show_notes: bool,
    pub countdown_secs: u8,
    pub mirror_horizontal: bool,
    pub mirror_vertical: bool,
    pub opacity: f32,
    pub always_on_top: bool,
    pub exclude_from_capture: bool,
    pub voice_scroll_enabled: bool,
    pub mic_threshold_db: f32,
    pub mic_hold_ms: u32,
    pub selected_mic: Option<String>,
    pub theme: ThemeId,
    pub text_align: TextAlignMode,
    pub auto_save: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            // Ideal French YouTube voice-over cadence: 135 WPM
            wpm: 135.0,
            font_size: 40.0,
            line_height: 1.55,
            column_width_pct: 74.0,
            focus_y_ratio: 0.34,
            focus_band_height: 120.0,
            focus_dim_amount: 0.52,
            show_focus_band: true,
            show_eyeline_arrows: true,
            show_cues: true,
            show_notes: true,
            countdown_secs: 3,
            mirror_horizontal: false,
            mirror_vertical: false,
            opacity: 1.0,
            always_on_top: false,
            exclude_from_capture: false,
            voice_scroll_enabled: false,
            mic_threshold_db: -38.0,
            mic_hold_ms: 320,
            selected_mic: None,
            theme: ThemeId::ObsidianStudio,
            text_align: TextAlignMode::Left,
            auto_save: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptItem {
    pub id: u64,
    pub title: String,
    pub content: String,
    pub updated_at_epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppStateData {
    pub settings: AppSettings,
    pub scripts: Vec<ScriptItem>,
    pub active_script_id: u64,
    pub next_script_id: u64,
}

impl Default for AppStateData {
    fn default() -> Self {
        let now = unix_now_secs();
        let demo = ScriptItem {
            id: 1,
            title: "Démo — Voix Off YouTube".to_string(),
            content: default_demo_script(),
            updated_at_epoch: now,
        };
        let template = ScriptItem {
            id: 2,
            title: "Modèle vierge — Nouvelle vidéo".to_string(),
            content: "# HOOK\n\n[PAUSE]\n\nÉcrivez ici votre accroche percutante.\n\n---\n\n# DÉVELOPPEMENT\n\n// Note : garder une énergie constante\n\nCollez ou importez votre script Markdown ou TXT depuis la barre latérale.\n\n---\n\n# CONCLUSION & APPEL À L'ACTION\n\n[SOURIRE]\n\nMerci d'avoir regardé, à très vite !\n".to_string(),
            updated_at_epoch: now,
        };
        Self {
            settings: AppSettings::default(),
            scripts: vec![demo, template],
            active_script_id: 1,
            next_script_id: 3,
        }
    }
}

impl AppStateData {
    pub fn active_script(&self) -> Option<&ScriptItem> {
        self.scripts.iter().find(|s| s.id == self.active_script_id)
    }

    pub fn active_script_mut(&mut self) -> Option<&mut ScriptItem> {
        let id = self.active_script_id;
        self.scripts.iter_mut().find(|s| s.id == id)
    }

    pub fn create_script(&mut self, title: String, content: String) -> u64 {
        let id = self.next_script_id;
        self.next_script_id += 1;
        self.scripts.push(ScriptItem {
            id,
            title,
            content,
            updated_at_epoch: unix_now_secs(),
        });
        self.active_script_id = id;
        id
    }

    pub fn duplicate_active(&mut self) -> Option<u64> {
        let current = self.active_script()?.clone();
        let new_title = format!("{} (copie)", current.title);
        Some(self.create_script(new_title, current.content))
    }

    pub fn delete_script(&mut self, id: u64) -> bool {
        if self.scripts.len() <= 1 {
            return false;
        }
        let before = self.scripts.len();
        self.scripts.retain(|s| s.id != id);
        if self.scripts.len() == before {
            return false;
        }
        if !self.scripts.iter().any(|s| s.id == self.active_script_id) {
            self.active_script_id = self.scripts[0].id;
        }
        true
    }
}

pub fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn state_file_path() -> Option<PathBuf> {
    ProjectDirs::from("com", "voxprompt", "VoxPrompt")
        .map(|dirs| dirs.config_dir().join("state.json"))
}

pub fn load_state() -> AppStateData {
    let Some(path) = state_file_path() else {
        return AppStateData::default();
    };
    let Ok(bytes) = fs::read_to_string(&path) else {
        return AppStateData::default();
    };
    serde_json::from_str::<AppStateData>(&bytes)
        .ok()
        .filter(|s| !s.scripts.is_empty())
        .unwrap_or_default()
}

pub fn save_state(state: &AppStateData) -> Result<PathBuf, String> {
    let path = state_file_path().ok_or_else(|| "Dossier de configuration introuvable".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_serialization_preserves_state() {
        let mut state = AppStateData::default();
        state.settings.wpm = 148.0;
        state.settings.exclude_from_capture = true;
        state.settings.theme = ThemeId::AmberNight;
        let id = state.create_script("Test".to_string(), "Bonjour monde".to_string());

        let json = serde_json::to_string(&state).unwrap();
        let restored: AppStateData = serde_json::from_str(&json).unwrap();

        assert_eq!(restored.settings.wpm, 148.0);
        assert!(restored.settings.exclude_from_capture);
        assert_eq!(restored.settings.theme, ThemeId::AmberNight);
        assert_eq!(restored.active_script_id, id);
        assert_eq!(restored.active_script().unwrap().title, "Test");
    }

    #[test]
    fn delete_keeps_at_least_one_script() {
        let mut state = AppStateData::default();
        assert!(state.delete_script(2));
        assert!(!state.delete_script(1));
        assert_eq!(state.scripts.len(), 1);
    }
}
