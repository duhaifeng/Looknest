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

pub fn applications_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        PathBuf::from("/Applications")
    }
    #[cfg(not(target_os = "macos"))]
    {
        home_dir().join("Applications")
    }
}

/// macOS 应用包：目录且扩展名为 `.app`。
pub fn is_app_bundle(path: &Path) -> bool {
    path.is_dir()
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
}

pub fn sidebar_places() -> Vec<Place> {
    let home = home_dir();
    let mut places = vec![builtin("home", "家目录", home.clone())];
    if let Some(apps) = applications_place() {
        places.push(apps);
    }
    places.extend([
        builtin("desktop", "桌面", home.join("Desktop")),
        builtin("documents", "文稿", home.join("Documents")),
        builtin("downloads", "下载", home.join("Downloads")),
    ]);
    places
}

fn applications_place() -> Option<Place> {
    let path = applications_dir();
    path.is_dir()
        .then(|| builtin("applications", "应用程序", path))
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
    let path = favorites_file();
    let mut places = load_favorites_from(&path);
    migrate_applications_favorite(&path, &mut places);
    places
}

/// 旧收藏没有「应用程序」时补上一次；之后用户仍可把它移出侧栏。
fn migrate_applications_favorite(favorites_path: &Path, places: &mut Vec<Place>) {
    migrate_once(
        favorites_path,
        places,
        "favorites-applications",
        insert_applications_favorite,
    );
    migrate_once(
        favorites_path,
        places,
        "favorites-applications-order",
        place_applications_above_desktop,
    );
}

fn migrate_once(
    favorites_path: &Path,
    places: &mut Vec<Place>,
    marker_name: &str,
    migrate: fn(&mut Vec<Place>) -> bool,
) {
    let marker = config_dir().join(marker_name);
    if marker.exists() {
        return;
    }
    if favorites_path.exists() && migrate(places) {
        let _ = save_favorites(places);
    }
    let _ = fs::create_dir_all(config_dir());
    let _ = fs::write(&marker, b"1");
}

fn insert_applications_favorite(places: &mut Vec<Place>) -> bool {
    if places.is_empty() {
        return false;
    }
    let Some(apps) = applications_place() else {
        return false;
    };
    if places
        .iter()
        .any(|place| place.id == "applications" || same_place(&place.path, &apps.path))
    {
        return false;
    }
    places.insert(applications_insert_index(places), apps);
    true
}

fn place_applications_above_desktop(places: &mut Vec<Place>) -> bool {
    let Some(from) = places.iter().position(|place| {
        place.id == "applications" || same_place(&place.path, &applications_dir())
    }) else {
        return false;
    };
    let to = applications_insert_index(places);
    if from == to || from + 1 == to {
        return false;
    }
    let place = places.remove(from);
    let to = if from < to { to - 1 } else { to };
    places.insert(to, place);
    true
}

fn applications_insert_index(places: &[Place]) -> usize {
    places
        .iter()
        .position(|place| place.id == "desktop")
        .or_else(|| {
            places
                .iter()
                .position(|place| place.id == "home")
                .map(|index| index + 1)
        })
        .unwrap_or(0)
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

    #[test]
    fn default_sidebar_includes_applications_when_present() {
        let places = sidebar_places();
        if applications_dir().is_dir() {
            let apps = places
                .iter()
                .position(|place| place.id == "applications")
                .unwrap();
            let desktop = places
                .iter()
                .position(|place| place.id == "desktop")
                .unwrap();
            assert_eq!(places[apps].path, applications_dir());
            assert_eq!(apps + 1, desktop);
        }
    }

    #[test]
    fn missing_applications_is_inserted_above_desktop() {
        if applications_place().is_none() {
            return;
        }
        let mut places = vec![
            sidebar_places()[0].clone(),
            sidebar_places()
                .iter()
                .find(|place| place.id == "desktop")
                .unwrap()
                .clone(),
        ];
        assert!(insert_applications_favorite(&mut places));
        assert_eq!(places[1].id, "applications");
        assert_eq!(places[2].id, "desktop");
        assert!(!insert_applications_favorite(&mut places));
    }

    #[test]
    fn existing_applications_moves_above_desktop() {
        if applications_place().is_none() {
            return;
        }
        let mut places = vec![
            sidebar_places()[0].clone(),
            sidebar_places()
                .iter()
                .find(|place| place.id == "desktop")
                .unwrap()
                .clone(),
            applications_place().unwrap(),
        ];
        assert!(place_applications_above_desktop(&mut places));
        assert_eq!(places[1].id, "applications");
        assert_eq!(places[2].id, "desktop");
        assert!(!place_applications_above_desktop(&mut places));
    }

    #[test]
    fn app_bundle_is_a_directory_with_app_extension() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Demo.app");
        fs::create_dir(&app).unwrap();
        fs::create_dir(dir.path().join("folder")).unwrap();
        fs::write(dir.path().join("notes.app"), b"not a bundle").unwrap();
        assert!(is_app_bundle(&app));
        assert!(!is_app_bundle(&dir.path().join("folder")));
        assert!(!is_app_bundle(&dir.path().join("notes.app")));
    }
}
