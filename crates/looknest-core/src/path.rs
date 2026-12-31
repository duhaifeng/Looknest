use looknest_fs::{expand_user_path, home_dir};
use std::fs;
use std::path::{Path, PathBuf};

pub fn normalize_path(path: &Path) -> PathBuf {
    let expanded = if path.as_os_str().is_empty() {
        home_dir()
    } else {
        expand_user_path(&path.to_string_lossy())
    };

    if let Ok(canonical) = fs::canonicalize(&expanded) {
        return canonical;
    }

    clean_path(&expanded)
}

pub fn resolve_open_target(path: &Path) -> Result<PathBuf, String> {
    let normalized = normalize_path(path);
    if !normalized.exists() {
        return Err(format!("路径不存在: {}", path.display()));
    }
    if normalized.is_dir() {
        Ok(normalized)
    } else {
        normalized
            .parent()
            .map(normalize_path)
            .ok_or_else(|| format!("无法打开: {}", path.display()))
    }
}

pub fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn clean_path(path: &Path) -> PathBuf {
    let mut cleaned = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                cleaned.pop();
            }
            other => cleaned.push(other.as_os_str()),
        }
    }
    if cleaned.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn canonicalize_existing_directory() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("a").join("..").join("a");
        fs::create_dir(dir.path().join("a")).unwrap();
        assert_eq!(
            normalize_path(&nested),
            fs::canonicalize(dir.path().join("a")).unwrap()
        );
    }

    #[test]
    fn file_target_opens_parent_directory() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("readme.txt");
        fs::write(&file, b"hi").unwrap();
        assert_eq!(
            resolve_open_target(&file).unwrap(),
            fs::canonicalize(dir.path()).unwrap()
        );
    }
}
