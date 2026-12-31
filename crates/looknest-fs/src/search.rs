use crate::list::{read_entry, DirEntry};
use crate::places::is_app_bundle;
use crate::FsError;
use std::fs;
use std::path::Path;

/// 一次搜索最多返回的项目数，避免家目录这类大树把界面撑满。
pub const SEARCH_LIMIT: usize = 2000;
const BATCH_SIZE: usize = 40;

#[derive(Clone, Debug, Default)]
pub struct SearchStats {
    pub skipped: usize,
    pub truncated: bool,
}

/// 在 `root` 及其子文件夹中按文件名搜索。不跟随指向目录的符号链接，也不进入 `.app` 包。
pub fn search_dir(
    root: &Path,
    query: &str,
    show_hidden: bool,
    cancelled: &dyn Fn() -> bool,
    mut on_batch: impl FnMut(Vec<DirEntry>),
) -> Result<SearchStats, FsError> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(SearchStats::default());
    }
    if !root.is_dir() {
        return Err(FsError::ReadDir {
            path: root.to_path_buf(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "不是目录"),
        });
    }

    let needle = query.to_lowercase();
    let mut stats = SearchStats::default();
    let mut found = 0usize;
    let mut batch = Vec::new();
    let mut stack = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        if cancelled() {
            break;
        }
        let reader = match fs::read_dir(&dir) {
            Ok(reader) => reader,
            Err(source) => {
                if dir == root {
                    return Err(FsError::ReadDir {
                        path: root.to_path_buf(),
                        source,
                    });
                }
                stats.skipped += 1;
                continue;
            }
        };

        for item in reader {
            if cancelled() {
                break;
            }
            let item = match item {
                Ok(item) => item,
                Err(_) => {
                    stats.skipped += 1;
                    continue;
                }
            };
            let path = item.path();
            let entry = match read_entry(&path) {
                Ok(entry) => entry,
                Err(_) => {
                    stats.skipped += 1;
                    continue;
                }
            };
            if !show_hidden && entry.hidden {
                continue;
            }
            if name_matches(&entry.name, &needle) {
                batch.push(entry.clone());
                found += 1;
                if batch.len() >= BATCH_SIZE {
                    on_batch(std::mem::take(&mut batch));
                }
                if found >= SEARCH_LIMIT {
                    stats.truncated = true;
                    if !batch.is_empty() {
                        on_batch(batch);
                    }
                    return Ok(stats);
                }
            }
            if should_descend(&entry) {
                stack.push(path);
            }
        }
    }

    if !batch.is_empty() && !cancelled() {
        on_batch(batch);
    }
    Ok(stats)
}

fn name_matches(name: &str, needle: &str) -> bool {
    name.to_lowercase().contains(needle)
}

fn should_descend(entry: &DirEntry) -> bool {
    entry.is_dir() && !entry.is_symlink && !is_app_bundle(&entry.path)
}

/// 搜索结果相对当前文件夹的路径，用来区分不同子目录里的同名文件。
pub fn relative_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .ok()
        .filter(|relative| !relative.as_os_str().is_empty())
        .map(|relative| relative.to_string_lossy().into_owned())
        .unwrap_or_else(|| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string_lossy().into_owned())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn collect(root: &Path, query: &str, show_hidden: bool) -> (Vec<DirEntry>, SearchStats) {
        let mut entries = Vec::new();
        let stats = search_dir(root, query, show_hidden, &|| false, |batch| {
            entries.extend(batch);
        })
        .unwrap();
        (entries, stats)
    }

    #[test]
    fn finds_files_in_subfolders() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("nested")).unwrap();
        fs::write(dir.path().join("nested").join("report.txt"), b"ok").unwrap();
        fs::write(dir.path().join("other.txt"), b"no").unwrap();

        let (entries, stats) = collect(dir.path(), "report", false);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "report.txt");
        assert!(!stats.truncated);
        assert_eq!(
            relative_display(dir.path(), &entries[0].path),
            "nested/report.txt"
        );
    }

    #[test]
    fn match_is_case_insensitive() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("ReadMe.md"), b"ok").unwrap();
        let (entries, _) = collect(dir.path(), "readme", false);
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn hidden_files_are_skipped_by_default() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(".secret-report"), b"no").unwrap();
        fs::create_dir(dir.path().join(".hidden-dir")).unwrap();
        fs::write(dir.path().join(".hidden-dir").join("report.txt"), b"no").unwrap();
        fs::write(dir.path().join("report.txt"), b"ok").unwrap();

        let (hidden_off, _) = collect(dir.path(), "report", false);
        assert_eq!(hidden_off.len(), 1);
        assert_eq!(hidden_off[0].name, "report.txt");

        let (hidden_on, _) = collect(dir.path(), "report", true);
        let mut names: Vec<_> = hidden_on.iter().map(|entry| entry.name.as_str()).collect();
        names.sort();
        assert_eq!(names, vec![".secret-report", "report.txt", "report.txt"]);
    }

    #[test]
    fn does_not_follow_directory_symlinks() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("nested");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("report.txt"), b"ok").unwrap();
        symlink(&nested, dir.path().join("link")).unwrap();

        let (entries, _) = collect(dir.path(), "report", false);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, nested.join("report.txt"));
    }

    #[test]
    fn does_not_search_inside_app_bundles() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Demo.app");
        fs::create_dir(&app).unwrap();
        fs::write(app.join("report.txt"), b"inside").unwrap();
        fs::write(dir.path().join("report.txt"), b"outside").unwrap();

        let (entries, _) = collect(dir.path(), "report", false);
        let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec!["report.txt"]);
    }

    #[test]
    fn missing_directory_returns_error() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("no-such-dir");
        let err = search_dir(&missing, "a", false, &|| false, |_| {}).unwrap_err();
        assert!(err.to_string().contains("无法读取"));
    }
}
