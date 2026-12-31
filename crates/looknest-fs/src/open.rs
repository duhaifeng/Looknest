use crate::FsError;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn open_path(path: &Path) -> Result<(), FsError> {
    if !path.exists() {
        return Err(FsError::NotFound(path.to_path_buf()));
    }
    run_open(path, &["open", &path.to_string_lossy()])
}

pub fn open_in_terminal(path: &Path) -> Result<(), FsError> {
    let directory = terminal_directory(path)?;
    run_open(
        &directory,
        &["open", "-a", "Terminal", &directory.to_string_lossy()],
    )
}

pub fn terminal_directory(path: &Path) -> Result<PathBuf, FsError> {
    if !path.exists() {
        return Err(FsError::NotFound(path.to_path_buf()));
    }
    if path.is_dir() {
        Ok(path.to_path_buf())
    } else {
        path.parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| FsError::NotDirectory(path.to_path_buf()))
    }
}

fn run_open(path: &Path, args: &[&str]) -> Result<(), FsError> {
    let status = Command::new(args[0])
        .args(&args[1..])
        .status()
        .map_err(|source| FsError::Open {
            path: path.to_path_buf(),
            source,
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(FsError::Message(format!(
            "系统打开失败: {} ({status})",
            path.display()
        )))
    }
}
