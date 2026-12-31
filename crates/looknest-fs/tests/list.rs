use looknest_fs::{expand_user_path, list_dir, terminal_directory};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

#[test]
fn lists_files_and_directories() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("folder")).unwrap();
    fs::write(dir.path().join("notes.txt"), b"hello").unwrap();
    fs::write(dir.path().join(".hidden"), b"secret").unwrap();

    let outcome = list_dir(dir.path()).unwrap();
    let mut names: Vec<_> = outcome
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    names.sort();
    assert_eq!(names, vec![".hidden", "folder", "notes.txt"]);
    assert_eq!(outcome.skipped, 0);

    let folder = outcome
        .entries
        .iter()
        .find(|entry| entry.name == "folder")
        .unwrap();
    assert!(folder.is_dir());
    assert!(!folder.hidden);

    let notes = outcome
        .entries
        .iter()
        .find(|entry| entry.name == "notes.txt")
        .unwrap();
    assert!(!notes.is_dir());
    assert_eq!(notes.size, 5);
    assert!(notes.modified.is_some());

    let hidden = outcome
        .entries
        .iter()
        .find(|entry| entry.name == ".hidden")
        .unwrap();
    assert!(hidden.hidden);
}

#[test]
fn missing_directory_returns_error() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no-such-dir");
    let err = list_dir(&missing).unwrap_err();
    let message = err.to_string();
    assert!(message.contains("无法读取"));
}

#[test]
fn unreadable_directory_returns_error() {
    let dir = tempfile::tempdir().unwrap();
    let locked = dir.path().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::write(locked.join("secret.txt"), b"nope").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

    let result = list_dir(&locked);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(result.is_err());
}

#[test]
fn skips_unreadable_child_without_failing_parent() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("visible.txt"), b"ok").unwrap();
    let locked = dir.path().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

    let outcome = list_dir(dir.path()).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    assert!(outcome
        .entries
        .iter()
        .any(|entry| entry.name == "visible.txt"));
    assert!(outcome.entries.iter().any(|entry| entry.name == "locked"));
}

#[test]
fn terminal_directory_uses_parent_for_files() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("readme.txt");
    fs::write(&file, b"hi").unwrap();

    assert_eq!(terminal_directory(dir.path()).unwrap(), dir.path());
    assert_eq!(terminal_directory(&file).unwrap(), dir.path());
}

#[test]
fn expand_user_path_resolves_tilde() {
    let home = looknest_fs::home_dir();
    assert_eq!(expand_user_path("~"), home);
    assert_eq!(expand_user_path("~/Downloads"), home.join("Downloads"));
    assert_eq!(
        expand_user_path("/tmp/looknest"),
        PathBuf::from("/tmp/looknest")
    );
}
