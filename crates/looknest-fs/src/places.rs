use crate::FsError;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Place {
    pub id: String,
    pub label: String,
    pub path: PathBuf,
}

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn sidebar_places() -> Vec<Place> {
    let home = home_dir();
    vec![
        builtin("home", "家目录", home.clone()),
        builtin("desktop", "桌面", home.join("Desktop")),
        builtin("documents", "文稿", home.join("Documents")),
        builtin("downloads", "下载", home.join("Downloads")),
    ]
}

pub fn expand_user_path(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed == "~" {
        return home_dir();
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return home_dir().join(rest);
    }
    PathBuf::from(trimmed)
}

/// 把路径变成侧栏项：内置目录沿用中文名，其余用文件夹名。
pub fn place_for_path(path: PathBuf) -> Place {
    if let Some(place) = sidebar_places()
        .into_iter()
        .find(|place| same_place(&place.path, &path))
    {
        return place;
    }
    let label = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    Place {
        id: path.to_string_lossy().into_owned(),
        label,
        path,
    }
}

pub fn same_place(left: &Path, right: &Path) -> bool {
    if left == right {
        return true;
    }
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

pub fn favorites_file() -> PathBuf {
    config_dir().join("favorites")
}

/// 没有保存过时返回内置收藏；保存过空列表则侧栏为空。
pub fn load_favorites() -> Vec<Place> {
    load_favorites_from(&favorites_file())
}

pub fn load_favorites_from(path: &Path) -> Vec<Place> {
    let Ok(text) = fs::read_to_string(path) else {
        return sidebar_places();
    };
    let mut places: Vec<Place> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let folder = PathBuf::from(line);
        if places.iter().any(|place| same_place(&place.path, &folder)) {
            continue;
        }
        places.push(place_for_path(folder));
    }
    places
}

pub fn save_favorites(places: &[Place]) -> Result<(), FsError> {
    save_favorites_to(&favorites_file(), places)
}

pub fn save_favorites_to(path: &Path, places: &[Place]) -> Result<(), FsError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| FsError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let mut text = String::new();
    for place in places {
        text.push_str(&place.path.to_string_lossy());
        text.push('\n');
    }
    fs::write(path, text).map_err(|source| FsError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn builtin(id: &str, label: &str, path: PathBuf) -> Place {
    Place {
        id: id.to_string(),
        label: label.to_string(),
        path,
    }
}

pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        home_dir().join("Library/Application Support/Looknest")
    }
    #[cfg(not(target_os = "macos"))]
    {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".config"))
            .join("looknest")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_favorites_file_uses_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let places = load_favorites_from(&dir.path().join("missing"));
        assert_eq!(places, sidebar_places());
    }

    #[test]
    fn saved_favorites_round_trip_and_keep_custom_folder() {
        let dir = tempfile::tempdir().unwrap();
        let custom = dir.path().join("Projects");
        fs::create_dir(&custom).unwrap();
        let file = dir.path().join("favorites");
        let saved = vec![sidebar_places()[0].clone(), place_for_path(custom.clone())];
        save_favorites_to(&file, &saved).unwrap();

        let loaded = load_favorites_from(&file);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].id, "home");
        assert_eq!(loaded[1].label, "Projects");
        assert_eq!(loaded[1].path, custom);
    }

    #[test]
    fn empty_favorites_file_means_sidebar_was_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("favorites");
        save_favorites_to(&file, &[]).unwrap();
        assert!(load_favorites_from(&file).is_empty());
    }
}
