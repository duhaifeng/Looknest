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

/// 打开 Finder 的「显示简介」窗口。多个路径会各开一扇。
pub fn show_finder_info(paths: &[PathBuf]) -> Result<(), FsError> {
    if paths.is_empty() {
        return Ok(());
    }
    for path in paths {
        if !path.exists() {
            return Err(FsError::NotFound(path.clone()));
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        return Err(FsError::Message(
            "当前系统无法打开 Finder 简介".to_string(),
        ));
    }
    #[cfg(target_os = "macos")]
    {
        let mut command = Command::new("osascript");
        command.args([
            "-e",
            "on run argv",
            "-e",
            "repeat with p in argv",
            "-e",
            "set aFile to (POSIX file (p as text)) as alias",
            "-e",
            "tell application \"Finder\" to open information window of aFile",
            "-e",
            "end repeat",
            "-e",
            "end run",
            "--",
        ]);
        for path in paths {
            command.arg(path);
        }
        let output = command.output().map_err(|source| FsError::Open {
            path: paths[0].clone(),
            source,
        })?;
        if output.status.success() {
            Ok(())
        } else {
            let detail = String::from_utf8_lossy(&output.stderr);
            Err(FsError::Message(format!(
                "无法打开简介: {}",
                detail.trim()
            )))
        }
    }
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
    let program = if cfg!(target_os = "macos") && args[0] == "open" {
        "/usr/bin/open"
    } else {
        args[0]
    };
    let status = Command::new(program)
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
