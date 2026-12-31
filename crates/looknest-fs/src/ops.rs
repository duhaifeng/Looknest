//! 复制、移动、粘贴和移到废纸篓。

use crate::FsError;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// 一次粘贴或拖放落到磁盘上的结果，用来撤销。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Transfer {
    pub from: PathBuf,
    pub to: PathBuf,
    /// 跨磁盘时是拷贝，原件还在。
    pub copied: bool,
    /// 被替换掉的原有项目，以及它在废纸篓里的位置。
    pub replaced: Option<(PathBuf, PathBuf)>,
}

/// 把 `sources` 粘贴到 `dest_dir`。`cut` 为真时移动，否则复制。
/// 目标已存在时按 Finder 的方式改名为 “name copy”、“name copy 2”。
pub fn paste_into(
    dest_dir: &Path,
    sources: &[PathBuf],
    cut: bool,
) -> Result<Vec<Transfer>, FsError> {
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
                pasted.push(Transfer {
                    from: source.clone(),
                    to: source.clone(),
                    copied: false,
                    replaced: None,
                });
                continue;
            }
            move_path(source, &dest)?;
            pasted.push(Transfer {
                from: source.clone(),
                to: dest,
                copied: false,
                replaced: None,
            });
        } else {
            copy_path(source, &dest)?;
            pasted.push(Transfer {
                from: source.clone(),
                to: dest,
                copied: true,
                replaced: None,
            });
        }
    }
    Ok(pasted)
}

pub fn trash_paths(paths: &[PathBuf]) -> Result<Vec<PathBuf>, FsError> {
    let mut trashed = Vec::new();
    for path in paths {
        trashed.push(trash_path(path)?);
    }
    Ok(trashed)
}

/// 同名项的处理方式。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Conflict {
    KeepBoth,
    /// 原有项目先移到废纸篓。
    Replace,
}

/// 拖进 `dest_dir` 时会撞名、需要先询问的来源。
pub fn conflicting(dest_dir: &Path, sources: &[PathBuf]) -> Vec<PathBuf> {
    sources
        .iter()
        .filter(|source| {
            source.file_name().is_some_and(|name| {
                let dest = dest_dir.join(name);
                exists(&dest) && !crate::same_place(source, &dest)
            })
        })
        .cloned()
        .collect()
}

/// 按 Finder 拖放的规则放进 `dest_dir`：同一磁盘移动，跨磁盘（如 DMG）拷贝。
/// 没有指定处理方式的同名项一律保留两者。返回实际放进去的项目。
pub fn drop_into(
    dest_dir: &Path,
    items: &[(PathBuf, Conflict)],
    discard: fn(&Path) -> Result<PathBuf, FsError>,
) -> Result<Vec<Transfer>, FsError> {
    if !dest_dir.is_dir() {
        return Err(FsError::NotDirectory(dest_dir.to_path_buf()));
    }
    let real_dest = fs::canonicalize(dest_dir).unwrap_or_else(|_| dest_dir.to_path_buf());

    let mut placed: Vec<Transfer> = Vec::new();
    for (source, conflict) in items {
        if !exists(source) {
            return Err(FsError::NotFound(source.clone()));
        }
        let name = source
            .file_name()
            .ok_or_else(|| FsError::Message(format!("无效路径: {}", source.display())))?;
        // 只解析父目录：拖的是符号链接时，移动链接本身而不是它指向的内容。
        let real_source = source
            .parent()
            .and_then(|parent| fs::canonicalize(parent).ok())
            .map(|parent| parent.join(name))
            .unwrap_or_else(|| source.clone());
        if !is_symlink(source) && real_dest.starts_with(&real_source) {
            return Err(FsError::Message(format!(
                "不能把 {} 粘贴到它自己里面",
                display_name(source)
            )));
        }
        let mut dest = dest_dir.join(name);
        if real_source.parent() == Some(real_dest.as_path()) || crate::same_place(source, &dest) {
            continue;
        }
        let mut replaced = None;
        if exists(&dest) {
            // 同一批里的同名项不能互相替换。
            let conflict = if placed.iter().any(|item| item.to == dest) {
                Conflict::KeepBoth
            } else {
                *conflict
            };
            match conflict {
                Conflict::KeepBoth => dest = unique_dest(dest_dir, source)?,
                Conflict::Replace => {
                    let real_existing = real_dest.join(name);
                    if real_source.starts_with(&real_existing) {
                        return Err(FsError::Message(format!(
                            "无法替换 {}，要移动的项目就在它里面",
                            display_name(&dest)
                        )));
                    }
                    let trashed = discard(&dest)?;
                    replaced = Some((dest.clone(), trashed));
                }
            }
        }
        let copied = !same_volume(source, dest_dir);
        if copied {
            duplicate(source, &dest)?;
        } else {
            move_path(source, &dest)?;
        }
        placed.push(Transfer {
            from: source.clone(),
            to: dest,
            copied,
            replaced,
        });
    }
    Ok(placed)
}

/// 把项目从 `from` 移到 `to`。`to` 已存在时失败，避免覆盖。
pub fn move_item(from: &Path, to: &Path) -> Result<(), FsError> {
    if !exists(from) {
        return Err(FsError::NotFound(from.to_path_buf()));
    }
    if exists(to) {
        return Err(FsError::Message(format!(
            "无法还原 {}，目标位置已有同名项目",
            display_name(to)
        )));
    }
    if let Some(parent) = to.parent() {
        if !parent.as_os_str().is_empty() && !parent.is_dir() {
            return Err(FsError::NotDirectory(parent.to_path_buf()));
        }
    }
    move_path(from, to)
}

/// 把 `source` 再拷一份到 `dest`。`dest` 已存在时失败。
pub fn copy_item(source: &Path, dest: &Path) -> Result<(), FsError> {
    if !exists(source) {
        return Err(FsError::NotFound(source.to_path_buf()));
    }
    if exists(dest) {
        return Err(FsError::Message(format!(
            "无法还原 {}，目标位置已有同名项目",
            display_name(dest)
        )));
    }
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() && !parent.is_dir() {
            return Err(FsError::NotDirectory(parent.to_path_buf()));
        }
    }
    duplicate(source, dest)
}

/// 把废纸篓里的项目放回原来的位置。原位置被占用时改用不冲突的名称。
pub fn restore_trashed(trashed: &Path, original: &Path) -> Result<PathBuf, FsError> {
    if !exists(trashed) {
        return Err(FsError::NotFound(trashed.to_path_buf()));
    }
    let parent = original
        .parent()
        .ok_or_else(|| FsError::Message(format!("无效路径: {}", original.display())))?;
    if !parent.as_os_str().is_empty() && !parent.is_dir() {
        return Err(FsError::NotDirectory(parent.to_path_buf()));
    }
    let dest = if exists(original) {
        unique_dest(parent, original)?
    } else {
        original.to_path_buf()
    };
    move_path(trashed, &dest)?;
    forget_trashinfo(trashed);
    Ok(dest)
}

/// 目标处有东西，包括失效的符号链接。
fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn same_volume(source: &Path, dest_dir: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (fs::symlink_metadata(source), fs::metadata(dest_dir)) {
            (Ok(source), Ok(dest)) => source.dev() == dest.dev(),
            _ => true,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (source, dest_dir);
        true
    }
}

/// 跨磁盘拷贝。macOS 上用 ditto 保住应用包的签名和扩展属性。
fn duplicate(source: &Path, dest: &Path) -> Result<(), FsError> {
    #[cfg(target_os = "macos")]
    if !is_symlink(source) {
        let output = std::process::Command::new("/usr/bin/ditto")
            .arg(source)
            .arg(dest)
            .output()
            .map_err(|source_err| FsError::Io {
                path: source.to_path_buf(),
                source: source_err,
            })?;
        return if output.status.success() {
            Ok(())
        } else {
            let detail = String::from_utf8_lossy(&output.stderr);
            Err(FsError::Message(format!(
                "无法拷贝 {}: {}",
                display_name(source),
                detail.trim()
            )))
        };
    }
    copy_path(source, dest)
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
    if !exists(&candidate) {
        return Ok(candidate);
    }

    let is_dir = source.is_dir() && !is_symlink(source);
    let name = name.to_string_lossy();
    for index in 1..10_000 {
        let next = dest_dir.join(copy_name(&name, is_dir, index));
        if !exists(&next) {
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
    // 应用包要保住 `.app` 后缀，否则副本打不开。
    if is_dir && !name.to_ascii_lowercase().ends_with(".app") {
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

pub fn trash_path(path: &Path) -> Result<PathBuf, FsError> {
    if !exists(path) {
        return Err(FsError::NotFound(path.to_path_buf()));
    }
    platform::trash(path)
}

fn forget_trashinfo(trashed: &Path) {
    #[cfg(not(target_os = "macos"))]
    {
        let Some(files) = trashed.parent() else {
            return;
        };
        if files.file_name().and_then(|name| name.to_str()) != Some("files") {
            return;
        }
        let Some(trash) = files.parent() else {
            return;
        };
        let Some(name) = trashed.file_name() else {
            return;
        };
        let info = trash
            .join("info")
            .join(format!("{}.trashinfo", name.to_string_lossy()));
        let _ = fs::remove_file(info);
    }
    #[cfg(target_os = "macos")]
    let _ = trashed;
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use objc2_foundation::{NSFileManager, NSString, NSURL};

    pub fn trash(path: &Path) -> Result<PathBuf, FsError> {
        let Some(text) = path.to_str() else {
            return Err(FsError::Message(format!("无效路径: {}", path.display())));
        };
        unsafe {
            let url = NSURL::fileURLWithPath(&NSString::from_str(text));
            let mut resulting = None;
            NSFileManager::defaultManager()
                .trashItemAtURL_resultingItemURL_error(&url, Some(&mut resulting))
                .map_err(|err| {
                    FsError::Message(format!("无法移到废纸篓 {}: {err}", path.display()))
                })?;
            resulting
                .and_then(|url| url.path())
                .map(|path| PathBuf::from(path.to_string()))
                .ok_or_else(|| FsError::Message(format!("无法移到废纸篓 {}", path.display())))
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    pub fn trash(path: &Path) -> Result<PathBuf, FsError> {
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
        })?;
        Ok(dest)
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
        assert_eq!(copied[0].to, dest_dir.join("notes.txt"));
        assert!(copied[0].copied);
        assert_eq!(fs::read(dest_dir.join("notes.txt")).unwrap(), b"hello");
        assert!(file.exists());

        let moved = paste_into(&dest_dir, &[file.clone()], true).unwrap();
        assert_eq!(moved[0].to, dest_dir.join("notes copy.txt"));
        assert!(!moved[0].copied);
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

    /// 测试里不能碰真实废纸篓：改名留在原地。
    fn set_aside(path: &Path) -> Result<PathBuf, FsError> {
        let mut name = path.file_name().unwrap().to_os_string();
        name.push(".discarded");
        let dest = path.with_file_name(name);
        fs::rename(path, &dest).unwrap();
        Ok(dest)
    }

    fn two_folders() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("from");
        let to = dir.path().join("to");
        fs::create_dir(&from).unwrap();
        fs::create_dir(&to).unwrap();
        (dir, from, to)
    }

    #[test]
    fn drop_moves_an_app_on_the_same_volume() {
        let (_dir, from, to) = two_folders();
        let app = from.join("Demo.app");
        fs::create_dir(&app).unwrap();

        let placed = drop_into(&to, &[(app.clone(), Conflict::KeepBoth)], set_aside).unwrap();
        assert_eq!(placed[0].to, to.join("Demo.app"));
        assert_eq!(placed[0].from, app);
        assert!(!placed[0].copied);
        assert!(!app.exists());
    }

    #[test]
    fn drop_replaces_or_keeps_both_as_asked() {
        let (_dir, from, to) = two_folders();
        fs::write(to.join("a.txt"), b"old").unwrap();
        fs::write(from.join("a.txt"), b"new").unwrap();
        let source = from.join("a.txt");
        assert_eq!(conflicting(&to, &[source.clone()]), vec![source.clone()]);

        drop_into(&to, &[(source.clone(), Conflict::KeepBoth)], set_aside).unwrap();
        assert_eq!(fs::read(to.join("a.txt")).unwrap(), b"old");
        assert_eq!(fs::read(to.join("a copy.txt")).unwrap(), b"new");

        fs::write(&source, b"newer").unwrap();
        drop_into(&to, &[(source, Conflict::Replace)], set_aside).unwrap();
        assert_eq!(fs::read(to.join("a.txt")).unwrap(), b"newer");
        assert_eq!(fs::read(to.join("a.txt.discarded")).unwrap(), b"old");
    }

    #[test]
    fn keeping_both_apps_preserves_the_app_extension() {
        let (_dir, from, to) = two_folders();
        fs::create_dir(from.join("Demo.app")).unwrap();
        fs::create_dir(to.join("Demo.app")).unwrap();

        drop_into(
            &to,
            &[(from.join("Demo.app"), Conflict::KeepBoth)],
            set_aside,
        )
        .unwrap();
        assert!(to.join("Demo copy.app").is_dir());
    }

    #[test]
    fn dropping_where_it_already_is_does_nothing() {
        let (_dir, from, _to) = two_folders();
        let file = from.join("a.txt");
        fs::write(&file, b"a").unwrap();

        assert!(conflicting(&from, &[file.clone()]).is_empty());
        let placed = drop_into(&from, &[(file.clone(), Conflict::Replace)], set_aside).unwrap();
        assert!(placed.is_empty());
        assert!(file.exists());
    }

    #[test]
    fn replace_never_discards_the_folder_holding_the_source() {
        let (_dir, _from, to) = two_folders();
        let inner = to.join("x").join("x");
        fs::create_dir_all(&inner).unwrap();

        let err = drop_into(&to, &[(inner.clone(), Conflict::Replace)], set_aside).unwrap_err();
        assert!(err.to_string().contains("无法替换"));
        assert!(inner.exists());
    }

    #[cfg(unix)]
    #[test]
    fn dropping_a_symlink_moves_the_link_not_its_target() {
        let (_dir, from, to) = two_folders();
        let target = from.join("real.txt");
        fs::write(&target, b"real").unwrap();
        let link = from.join("link.txt");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        drop_into(&to, &[(link.clone(), Conflict::KeepBoth)], set_aside).unwrap();
        assert!(target.exists());
        assert!(is_symlink(&to.join("link.txt")));
    }

    #[test]
    fn restore_puts_a_trashed_file_back() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("notes.txt");
        fs::write(&original, b"hello").unwrap();
        let trashed = set_aside(&original).unwrap();
        assert!(!original.exists());

        let restored = restore_trashed(&trashed, &original).unwrap();
        assert_eq!(restored, original);
        assert_eq!(fs::read(&original).unwrap(), b"hello");
        assert!(!trashed.exists());
    }

    #[test]
    fn restore_renames_when_the_original_name_is_taken() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("notes.txt");
        fs::write(&original, b"old").unwrap();
        let trashed = set_aside(&original).unwrap();
        fs::write(&original, b"new").unwrap();

        let restored = restore_trashed(&trashed, &original).unwrap();
        assert_eq!(restored, dir.path().join("notes copy.txt"));
        assert_eq!(fs::read(&original).unwrap(), b"new");
        assert_eq!(fs::read(&restored).unwrap(), b"old");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn trash_then_restore_uses_the_system_trash() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("looknest-undo-probe.txt");
        fs::write(&original, b"probe").unwrap();
        let trashed = trash_path(&original).unwrap();
        assert!(!original.exists());
        assert!(trashed.exists());

        let restored = restore_trashed(&trashed, &original).unwrap();
        assert_eq!(restored, original);
        assert_eq!(fs::read(&original).unwrap(), b"probe");
        assert!(!trashed.exists());
    }
}
