//! 读取「显示简介」需要的文件元数据。

use crate::list::EntryKind;
use crate::FsError;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub struct FileInfo {
    pub name: String,
    pub path: PathBuf,
    pub kind: EntryKind,
    pub is_symlink: bool,
    pub symlink_target: Option<PathBuf>,
    pub size: u64,
    pub created: Option<SystemTime>,
    pub modified: Option<SystemTime>,
    pub accessed: Option<SystemTime>,
    pub readonly: bool,
    pub mode: Option<u32>,
    pub child_count: Option<usize>,
}

pub fn file_info(path: &Path) -> Result<FileInfo, FsError> {
    let symlink_meta = fs::symlink_metadata(path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            FsError::NotFound(path.to_path_buf())
        } else {
            FsError::Io {
                path: path.to_path_buf(),
                source,
            }
        }
    })?;
    let is_symlink = symlink_meta.file_type().is_symlink();
    let symlink_target = if is_symlink {
        fs::read_link(path).ok()
    } else {
        None
    };
    let meta = if is_symlink {
        fs::metadata(path).unwrap_or(symlink_meta)
    } else {
        symlink_meta
    };
    let kind = if meta.is_dir() {
        EntryKind::Directory
    } else {
        EntryKind::File
    };
    let is_dir = kind == EntryKind::Directory;
    let size = if is_dir { tree_size(path) } else { meta.len() };
    let child_count = if is_dir {
        fs::read_dir(path).ok().map(|reader| reader.count())
    } else {
        None
    };

    Ok(FileInfo {
        name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned()),
        path: path.to_path_buf(),
        kind,
        is_symlink,
        symlink_target,
        size,
        created: meta.created().ok(),
        modified: meta.modified().ok(),
        accessed: meta.accessed().ok(),
        readonly: meta.permissions().readonly(),
        mode: unix_mode(&meta),
        child_count,
    })
}

fn tree_size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() || meta.is_file() {
        return meta.len();
    }
    let mut total = 0u64;
    if let Ok(reader) = fs::read_dir(path) {
        for item in reader.flatten() {
            total = total.saturating_add(tree_size(&item.path()));
        }
    }
    total
}

fn unix_mode(meta: &fs::Metadata) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Some(meta.permissions().mode())
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        None
    }
}
