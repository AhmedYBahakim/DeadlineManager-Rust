#[derive(Debug, Clone)]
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

#[cfg(target_os = "windows")]
const SETTINGS_ROOT: &str = r"Software\DeadlineManager\DeadlineManager";

#[cfg(target_os = "windows")]
fn read_str(subkey: &str, name: &str) -> Option<String> {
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

#[cfg(target_os = "windows")]
fn write_str(subkey: &str, name: &str, value: &str) {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = if subkey.is_empty() {
        SETTINGS_ROOT.to_string()
    } else {
        format!(r"{}\{}", SETTINGS_ROOT, subkey)
    };
    if let Ok((key, _)) = hkcu.create_subkey(&path) {
        let _ = key.set_value(name, &value);
    }
}

impl AppSettings {
    #[cfg(target_os = "windows")]
    pub fn load() -> Self {
        let mut s = Self::default();
        if let Some(theme) = read_str("appearance", "theme") {
            if theme == "Light" || theme == "Dark" {
                s.theme = theme;
            }
        }
        if let Some(view) = read_str("general", "default_view") {
            if matches!(view.as_str(), "Timeline" | "Calendar" | "Notes") {
                s.default_view = view;
            }
        }
        if let Some(cats) = read_str("workflow", "categories") {
            s.categories_raw = cats;
        }
        if let Some(v) = read_str("workflow", "critical_hours").and_then(|x| x.parse::<i64>().ok())
        {
            s.critical_hours = v.clamp(1, 168);
        }
        if let Some(v) = read_str("workflow", "soon_days").and_then(|x| x.parse::<i64>().ok()) {
            s.soon_days = v.clamp(1, 30);
        }
        if let Some(v) = read_str("workflow", "window_days").and_then(|x| x.parse::<i64>().ok()) {
            s.window_days = v.clamp(1, 60);
        }
        if let Some(v) = read_str("ui", "tray_hint_shown") {
            s.tray_hint_shown = matches!(v.to_lowercase().as_str(), "true" | "1");
        }
        if let Some(w) = read_str("window", "rust_width").and_then(|x| x.parse::<f32>().ok()) {
            if w >= 640.0 {
                s.window_width = w;
            }
        }
        if let Some(h) = read_str("window", "rust_height").and_then(|x| x.parse::<f32>().ok()) {
            if h >= 480.0 {
                s.window_height = h;
            }
        }
        s.window_x = read_str("window", "rust_x").and_then(|x| x.parse::<f32>().ok());
        s.window_y = read_str("window", "rust_y").and_then(|x| x.parse::<f32>().ok());
        s
    }

    #[cfg(not(target_os = "windows"))]
    pub fn load() -> Self {
        Self::default()
    }

    #[cfg(target_os = "windows")]
    pub fn save(&self) {
        write_str("appearance", "theme", &self.theme);
        write_str("general", "default_view", &self.default_view);
        if !self.categories_raw.is_empty() {
            write_str("workflow", "categories", &self.categories_raw);
        }
        write_str(
            "workflow",
            "critical_hours",
            &self.critical_hours.to_string(),
        );
        write_str("workflow", "soon_days", &self.soon_days.to_string());
        write_str("workflow", "window_days", &self.window_days.to_string());
        write_str(
            "ui",
            "tray_hint_shown",
            if self.tray_hint_shown { "true" } else { "false" },
        );
        write_str(
            "window",
            "rust_width",
            &format!("{:.0}", self.window_width.max(640.0)),
        );
        write_str(
            "window",
            "rust_height",
            &format!("{:.0}", self.window_height.max(480.0)),
        );
        if let (Some(x), Some(y)) = (self.window_x, self.window_y) {
            write_str("window", "rust_x", &format!("{:.0}", x));
            write_str("window", "rust_y", &format!("{:.0}", y));
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub fn save(&self) {}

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
            if let Some((_, existing)) = parsed.iter_mut().find(|(n, _): &&mut (String, String)| n == name) {
                *existing = color.to_string();
            } else {
                parsed.push((name.to_string(), color.to_string()));
            }
        }
    }
    parsed
}
