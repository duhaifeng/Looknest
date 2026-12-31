use looknest_fs::{file_info, show_finder_info};
use std::fs;

#[test]
fn file_info_reports_size_and_times() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("notes.txt");
    fs::write(&file, b"hello").unwrap();

    let info = file_info(&file).unwrap();
    assert_eq!(info.name, "notes.txt");
    assert!(!info.is_symlink);
    assert_eq!(info.size, 5);
    assert!(info.modified.is_some());
    assert!(info.child_count.is_none());
}

#[test]
fn folder_info_counts_children_and_nested_size() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("docs");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("a.txt"), b"ab").unwrap();
    fs::create_dir(folder.join("nested")).unwrap();
    fs::write(folder.join("nested").join("b.txt"), b"cde").unwrap();

    let info = file_info(&folder).unwrap();
    assert!(info.kind == looknest_fs::EntryKind::Directory);
    assert_eq!(info.child_count, Some(2));
    assert_eq!(info.size, 5);
}

#[test]
fn missing_path_returns_error() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("gone.txt");
    let err = file_info(&missing).unwrap_err();
    assert!(err.to_string().contains("路径不存在"));
}

#[test]
fn finder_info_rejects_missing_path() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("gone.txt");
    let err = show_finder_info(&[missing]).unwrap_err();
    assert!(err.to_string().contains("路径不存在"));
}
