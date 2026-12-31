//! 上次打开的标签页和目录。保存在应用配置目录，启动时按设置决定是否恢复。

use looknest_core::{resolve_open_target, TabSet};
use looknest_fs::config_dir;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Session {
    pub tabs: Vec<PathBuf>,
    pub active: usize,
}

impl Session {
    pub fn from_tabs(tabs: &TabSet) -> Self {
        Self {
            tabs: tabs
                .tabs()
                .iter()
                .map(|tab| tab.path().to_path_buf())
                .collect(),
            active: tabs.active_index(),
        }
    }

    pub fn load() -> Option<Self> {
        Self::load_from(&session_file())
    }

    pub fn load_from(path: &Path) -> Option<Self> {
        let text = fs::read_to_string(path).ok()?;
        let mut session = Self::default();
        let mut saved_active = 0usize;
        let mut kept_from = Vec::new();
        let mut saved_count = 0usize;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key.trim() {
                "active" => {
                    if let Ok(index) = value.trim().parse() {
                        saved_active = index;
                    }
                }
                "tab" => {
                    let index = saved_count;
                    saved_count += 1;
                    let raw = PathBuf::from(value);
                    if let Ok(target) = resolve_open_target(&raw) {
                        session.tabs.push(target);
                        kept_from.push(index);
                    }
                }
                _ => {}
            }
        }
        if saved_count == 0 || session.tabs.is_empty() {
            return None;
        }
        session.active = kept_from
            .iter()
            .position(|&index| index == saved_active)
            .or_else(|| kept_from.iter().rposition(|&index| index < saved_active))
            .unwrap_or(0);
        Some(session)
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&session_file())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        let mut text = format!("active={}\n", self.active);
        for tab in &self.tabs {
            let value = tab.to_string_lossy();
            if value.contains('\n') {
                continue;
            }
            text.push_str("tab=");
            text.push_str(&value);
            text.push('\n');
        }
        fs::write(path, text).map_err(|err| err.to_string())
    }
}

pub fn session_file() -> PathBuf {
    config_dir().join("session")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn missing_session_file_is_none() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Session::load_from(&dir.path().join("missing")).is_none());
    }

    #[test]
    fn session_round_trip_keeps_order_and_active_tab() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("one");
        let second = dir.path().join("two");
        fs::create_dir(&first).unwrap();
        fs::create_dir(&second).unwrap();
        let file = dir.path().join("session");
        let saved = Session {
            tabs: vec![
                fs::canonicalize(&first).unwrap(),
                fs::canonicalize(&second).unwrap(),
            ],
            active: 1,
        };
        saved.save_to(&file).unwrap();
        assert_eq!(Session::load_from(&file), Some(saved));
    }

    #[test]
    fn missing_folders_are_dropped_and_active_is_clamped() {
        let dir = tempfile::tempdir().unwrap();
        let kept = dir.path().join("kept");
        fs::create_dir(&kept).unwrap();
        let file = dir.path().join("session");
        fs::write(
            &file,
            format!(
                "active=2\ntab={}\ntab={}\ntab={}\n",
                dir.path().join("gone").display(),
                kept.display(),
                dir.path().join("also-gone").display()
            ),
        )
        .unwrap();
        let loaded = Session::load_from(&file).unwrap();
        assert_eq!(loaded.tabs, vec![fs::canonicalize(&kept).unwrap()]);
        assert_eq!(loaded.active, 0);
    }

    #[test]
    fn dropping_an_earlier_folder_keeps_the_same_active_tab() {
        let dir = tempfile::tempdir().unwrap();
        let kept = dir.path().join("kept");
        let active = dir.path().join("active");
        fs::create_dir(&kept).unwrap();
        fs::create_dir(&active).unwrap();
        let file = dir.path().join("session");
        fs::write(
            &file,
            format!(
                "active=2\ntab={}\ntab={}\ntab={}\n",
                kept.display(),
                dir.path().join("gone").display(),
                active.display()
            ),
        )
        .unwrap();
        let loaded = Session::load_from(&file).unwrap();
        assert_eq!(
            loaded.tabs,
            vec![
                fs::canonicalize(&kept).unwrap(),
                fs::canonicalize(&active).unwrap()
            ]
        );
        assert_eq!(loaded.active, 1);
    }
}
