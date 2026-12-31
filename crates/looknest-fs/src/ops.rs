//! 复制、移动、粘贴和移到废纸篓。

use crate::FsError;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// 把 `sources` 粘贴到 `dest_dir`。`cut` 为真时移动，否则复制。
/// 目标已存在时按 Finder 的方式改名为 “name copy”、“name copy 2”。
pub fn paste_into(
    dest_dir: &Path,
    sources: &[PathBuf],
    cut: bool,
) -> Result<Vec<PathBuf>, FsError> {
    if !dest_dir.is_dir() {
        return Err(FsError::NotDirectory(dest_dir.to_path_buf()));
    }

    let mut pasted = Vec::new();
    for source in sources {
        if !source.exists() {
            return Err(FsError::NotFound(source.clone()));
        }
        if dest_dir.starts_with(source) {
            return Err(FsError::Message(format!(
                "不能把 {} 粘贴到它自己里面",
                display_name(source)
            )));
        }

        let dest = unique_dest(dest_dir, source)?;
        if cut {
            if source.parent() == Some(dest_dir) {
                pasted.push(source.clone());
                continue;
            }
            move_path(source, &dest)?;
        } else {
            copy_path(source, &dest)?;
        }
        pasted.push(dest);
    }
    Ok(pasted)
}

pub fn trash_paths(paths: &[PathBuf]) -> Result<(), FsError> {
    for path in paths {
        trash_path(path)?;
    }
    Ok(())
}

fn copy_path(source: &Path, dest: &Path) -> Result<(), FsError> {
    copy_recursive(source, dest).map_err(|source_err| FsError::Io {
        path: source.to_path_buf(),
        source: source_err,
    })
}

fn move_path(source: &Path, dest: &Path) -> Result<(), FsError> {
    match fs::rename(source, dest) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::CrossesDevices => {
            copy_path(source, dest)?;
            remove_path(source)
        }
        Err(source_err) => Err(FsError::Io {
            path: source.to_path_buf(),
            source: source_err,
        }),
    }
}

fn remove_path(path: &Path) -> Result<(), FsError> {
    let result = if path.is_dir() && !is_symlink(path) {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    result.map_err(|source| FsError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn copy_recursive(source: &Path, dest: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(source)?;
    if meta.file_type().is_symlink() {
        let target = fs::read_link(source)?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, dest)?;
        #[cfg(not(unix))]
        fs::copy(source, dest)?;
        return Ok(());
    }
    if meta.is_dir() {
        fs::create_dir(dest)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dest.join(entry.file_name()))?;
        }
        return Ok(());
    }
    fs::copy(source, dest)?;
    Ok(())
}

fn unique_dest(dest_dir: &Path, source: &Path) -> Result<PathBuf, FsError> {
    let name = source
        .file_name()
        .ok_or_else(|| FsError::Message(format!("无效路径: {}", source.display())))?;
    let candidate = dest_dir.join(name);
    if !candidate.exists() {
        return Ok(candidate);
    }

    let is_dir = source.is_dir() && !is_symlink(source);
    let name = name.to_string_lossy();
    for index in 1..10_000 {
        let next = dest_dir.join(copy_name(&name, is_dir, index));
        if !next.exists() {
            return Ok(next);
        }
    }
    Err(FsError::Message(format!(
        "无法为 {} 生成不冲突的名称",
        source.display()
    )))
}

fn copy_name(name: &str, is_dir: bool, index: u32) -> String {
    let (stem, ext) = split_name(name, is_dir);
    if index == 1 {
        format!("{stem} copy{ext}")
    } else {
        format!("{stem} copy {index}{ext}")
    }
}

fn split_name(name: &str, is_dir: bool) -> (&str, &str) {
    if is_dir {
        return (name, "");
    }
    match name.rfind('.') {
        Some(index) if index > 0 => (&name[..index], &name[index..]),
        _ => (name, ""),
    }
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false)
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn trash_path(path: &Path) -> Result<(), FsError> {
    if !path.exists() {
        return Err(FsError::NotFound(path.to_path_buf()));
    }
    platform::trash(path)
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use objc2_foundation::{NSFileManager, NSString, NSURL};

    pub fn trash(path: &Path) -> Result<(), FsError> {
        let Some(text) = path.to_str() else {
            return Err(FsError::Message(format!("无效路径: {}", path.display())));
        };
        unsafe {
            let url = NSURL::fileURLWithPath(&NSString::from_str(text));
            NSFileManager::defaultManager()
                .trashItemAtURL_resultingItemURL_error(&url, None)
                .map_err(|err| {
                    FsError::Message(format!("无法移到废纸篓 {}: {err}", path.display()))
                })
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    pub fn trash(path: &Path) -> Result<(), FsError> {
        let trash = trash_root()?;
        let files = trash.join("files");
        let info = trash.join("info");
        fs::create_dir_all(&files).map_err(|source| FsError::Io {
            path: files.clone(),
            source,
        })?;
        fs::create_dir_all(&info).map_err(|source| FsError::Io {
            path: info.clone(),
            source,
        })?;

        let name = path
            .file_name()
            .ok_or_else(|| FsError::Message(format!("无效路径: {}", path.display())))?;
        let mut dest = files.join(name);
        let mut index = 1;
        while dest.exists() {
            dest = files.join(format!("{}.{}", name.to_string_lossy(), index));
            index += 1;
        }

        move_path(path, &dest)?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let info_path = info.join(format!(
            "{}.trashinfo",
            dest.file_name().unwrap().to_string_lossy()
        ));
        let body = format!(
            "[Trash Info]\nPath={}\nDeletionDate={stamp}\n",
            path.display()
        );
        fs::write(&info_path, body).map_err(|source| FsError::Io {
            path: info_path,
            source,
        })
    }

    fn trash_root() -> Result<PathBuf, FsError> {
        if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
            return Ok(PathBuf::from(data).join("Trash"));
        }
        let home = std::env::var_os("HOME")
            .ok_or_else(|| FsError::Message("找不到家目录，无法移到废纸篓".into()))?;
        Ok(PathBuf::from(home).join(".local/share/Trash"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_and_cut_paste_into_another_folder() {
        let dir = tempfile::tempdir().unwrap();
        let source_dir = dir.path().join("from");
        let dest_dir = dir.path().join("to");
        fs::create_dir(&source_dir).unwrap();
        fs::create_dir(&dest_dir).unwrap();
        let file = source_dir.join("notes.txt");
        fs::write(&file, b"hello").unwrap();

        let copied = paste_into(&dest_dir, &[file.clone()], false).unwrap();
        assert_eq!(copied, vec![dest_dir.join("notes.txt")]);
        assert_eq!(fs::read(dest_dir.join("notes.txt")).unwrap(), b"hello");
        assert!(file.exists());

        let moved = paste_into(&dest_dir, &[file.clone()], true).unwrap();
        assert_eq!(moved, vec![dest_dir.join("notes copy.txt")]);
        assert!(!file.exists());
        assert_eq!(fs::read(dest_dir.join("notes copy.txt")).unwrap(), b"hello");
    }

    #[test]
    fn copying_into_the_same_folder_creates_a_copy_name() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), b"a").unwrap();
        fs::create_dir(dir.path().join("folder")).unwrap();

        paste_into(dir.path(), &[dir.path().join("a.txt")], false).unwrap();
        paste_into(dir.path(), &[dir.path().join("folder")], false).unwrap();
        assert!(dir.path().join("a copy.txt").exists());
        assert!(dir.path().join("folder copy").is_dir());
    }

    #[test]
    fn refuses_to_paste_a_folder_into_itself() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder");
        fs::create_dir(&folder).unwrap();
        let err = paste_into(&folder, &[folder.clone()], false).unwrap_err();
        assert!(err.to_string().contains("自己里面"));
    }
}
