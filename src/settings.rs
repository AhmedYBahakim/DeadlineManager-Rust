use crate::database::default_db_path;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: String,
    pub default_view: String,
    pub categories_raw: String,
    pub critical_hours: i64,
    pub soon_days: i64,
    pub window_days: i64,
    pub tray_hint_shown: bool,
    pub window_width: f32,
    pub window_height: f32,
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "Light".to_string(),
            default_view: "Timeline".to_string(),
            categories_raw: String::new(),
            critical_hours: 24,
            soon_days: 3,
            window_days: 7,
            tray_hint_shown: false,
            window_width: 1220.0,
            window_height: 800.0,
            window_x: None,
            window_y: None,
        }
    }
}

pub fn settings_json_path() -> PathBuf {
    default_db_path()
        .parent()
        .map(|p| p.join("settings.json"))
        .unwrap_or_else(|| PathBuf::from("settings.json"))
}

#[cfg(target_os = "windows")]
const SETTINGS_ROOT: &str = r"Software\DeadlineManager\DeadlineManager";

#[cfg(target_os = "windows")]
fn read_reg_str(subkey: &str, name: &str) -> Option<String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = if subkey.is_empty() {
        SETTINGS_ROOT.to_string()
    } else {
        format!(r"{}\{}", SETTINGS_ROOT, subkey)
    };
    let key = hkcu.open_subkey_with_flags(&path, KEY_READ).ok()?;
    key.get_value::<String, _>(name)
        .ok()
        .or_else(|| key.get_value::<u32, _>(name).ok().map(|v| v.to_string()))
}

impl AppSettings {
    pub fn load() -> Self {
        let path = settings_json_path();
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<AppSettings>(&text) {
                parsed.critical_hours = parsed.critical_hours.clamp(1, 168);
                parsed.soon_days = parsed.soon_days.clamp(1, 30);
                parsed.window_days = parsed.window_days.clamp(1, 60);
                parsed.window_width = parsed.window_width.max(640.0);
                parsed.window_height = parsed.window_height.max(480.0);
                return parsed;
            }
        }

        // One-time migration from Windows Registry if settings.json does not exist yet
        let migrated = Self::load_from_registry();
        migrated.save();
        migrated
    }

    #[cfg(target_os = "windows")]
    fn load_from_registry() -> Self {
        let mut s = Self::default();
        if let Some(theme) = read_reg_str("appearance", "theme") {
            if theme == "Light" || theme == "Dark" {
                s.theme = theme;
            }
        }
        if let Some(view) = read_reg_str("general", "default_view") {
            if matches!(view.as_str(), "Timeline" | "Calendar" | "Notes") {
                s.default_view = view;
            }
        }
        if let Some(cats) = read_reg_str("workflow", "categories") {
            s.categories_raw = cats;
        }
        if let Some(v) = read_reg_str("workflow", "critical_hours").and_then(|x| x.parse::<i64>().ok())
        {
            s.critical_hours = v.clamp(1, 168);
        }
        if let Some(v) = read_reg_str("workflow", "soon_days").and_then(|x| x.parse::<i64>().ok()) {
            s.soon_days = v.clamp(1, 30);
        }
        if let Some(v) = read_reg_str("workflow", "window_days").and_then(|x| x.parse::<i64>().ok())
        {
            s.window_days = v.clamp(1, 60);
        }
        if let Some(v) = read_reg_str("ui", "tray_hint_shown") {
            s.tray_hint_shown = matches!(v.to_lowercase().as_str(), "true" | "1");
        }
        if let Some(w) = read_reg_str("window", "rust_width").and_then(|x| x.parse::<f32>().ok()) {
            if w >= 640.0 {
                s.window_width = w;
            }
        }
        if let Some(h) = read_reg_str("window", "rust_height").and_then(|x| x.parse::<f32>().ok())
        {
            if h >= 480.0 {
                s.window_height = h;
            }
        }
        s.window_x = read_reg_str("window", "rust_x").and_then(|x| x.parse::<f32>().ok());
        s.window_y = read_reg_str("window", "rust_y").and_then(|x| x.parse::<f32>().ok());
        s
    }

    #[cfg(not(target_os = "windows"))]
    fn load_from_registry() -> Self {
        Self::default()
    }

    pub fn save(&self) {
        let path = settings_json_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn parsed_categories(&self) -> Vec<(String, String)> {
        parse_categories_text(&self.categories_raw)
    }
}

pub fn parse_categories_text(raw: &str) -> Vec<(String, String)> {
    let mut parsed = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        let Some((name_raw, color_raw)) = trimmed.split_once(':') else {
            continue;
        };
        let name = name_raw.trim();
        let color = color_raw.trim();
        if !name.is_empty()
            && color.starts_with('#')
            && (color.len() == 4 || color.len() == 7)
            && color[1..].chars().all(|c| c.is_ascii_hexdigit())
        {
            if let Some((_, existing)) = parsed
                .iter_mut()
                .find(|(n, _): &&mut (String, String)| n == name)
            {
                *existing = color.to_string();
            } else {
                parsed.push((name.to_string(), color.to_string()));
            }
        }
    }
    parsed
}
