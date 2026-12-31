//! 用户设置：主题、是否作为默认文件浏览器、启动时是否恢复上次会话。保存在应用配置目录。

use eframe::egui::{self, ThemePreference};
use looknest_fs::config_dir;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        ctx.set_theme(match self {
            Self::System => ThemePreference::System,
            Self::Light => ThemePreference::Light,
            Self::Dark => ThemePreference::Dark,
        });
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub default_browser: bool,
    /// 启动时恢复上次打开的标签页和目录。
    pub restore_session: bool,
    /// 打开默认文件浏览器之前，系统原来的文件夹打开方式。关掉时还回去。
    pub previous_folder_handler: Option<String>,
}

impl Settings {
    pub fn load() -> Self {
        Self::load_from(&settings_file())
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut settings = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key.trim() {
                "theme" => {
                    if let Some(theme) = ThemeChoice::parse(value) {
                        settings.theme = theme;
                    }
                }
                "default_browser" => {
                    settings.default_browser = matches!(value.trim(), "1" | "true" | "yes");
                }
                "restore_session" => {
                    settings.restore_session = matches!(value.trim(), "1" | "true" | "yes");
                }
                "previous_folder_handler" => {
                    let value = value.trim();
                    if !value.is_empty() {
                        settings.previous_folder_handler = Some(value.to_string());
                    }
                }
                _ => {}
            }
        }
        settings
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&settings_file())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        let mut text = format!(
            "theme={}\ndefault_browser={}\nrestore_session={}\n",
            self.theme.as_str(),
            if self.default_browser { "1" } else { "0" },
            if self.restore_session { "1" } else { "0" }
        );
        if let Some(handler) = &self.previous_folder_handler {
            text.push_str("previous_folder_handler=");
            text.push_str(handler);
            text.push('\n');
        }
        fs::write(path, text).map_err(|err| err.to_string())
    }
}

pub fn settings_file() -> PathBuf {
    config_dir().join("settings")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_settings_file_uses_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings::load_from(&dir.path().join("missing"));
        assert_eq!(settings, Settings::default());
        assert_eq!(settings.theme, ThemeChoice::System);
        assert!(!settings.default_browser);
        assert!(!settings.restore_session);
    }

    #[test]
    fn settings_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings");
        let saved = Settings {
            theme: ThemeChoice::Dark,
            default_browser: true,
            restore_session: true,
            previous_folder_handler: Some("org.gnome.Nautilus.desktop".into()),
        };
        saved.save_to(&file).unwrap();
        assert_eq!(Settings::load_from(&file), saved);
    }
}
