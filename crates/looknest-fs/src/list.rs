use crate::FsError;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryKind {
    Directory,
    File,
}

#[derive(Clone, Debug)]
pub struct DirEntry {
    pub name: String,
    pub path: PathBuf,
    pub kind: EntryKind,
    pub is_symlink: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub hidden: bool,
}

impl DirEntry {
    pub fn is_dir(&self) -> bool {
        self.kind == EntryKind::Directory
    }
}

#[derive(Clone, Debug, Default)]
pub struct ListOutcome {
    pub entries: Vec<DirEntry>,
    pub skipped: usize,
}

pub fn list_dir(path: &Path) -> Result<ListOutcome, FsError> {
    let reader = fs::read_dir(path).map_err(|source| FsError::ReadDir {
        path: path.to_path_buf(),
        source,
    })?;

    let mut outcome = ListOutcome::default();
    for item in reader {
        let item = match item {
            Ok(item) => item,
            Err(_) => {
                outcome.skipped += 1;
                continue;
            }
        };

        match read_entry(&item.path()) {
            Ok(entry) => outcome.entries.push(entry),
            Err(_) => outcome.skipped += 1,
        }
    }

    Ok(outcome)
}

pub(crate) fn read_entry(path: &Path) -> Result<DirEntry, std::io::Error> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    let hidden = name.starts_with('.');
    let symlink_meta = fs::symlink_metadata(path)?;
    let is_symlink = symlink_meta.file_type().is_symlink();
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
    let size = if meta.is_dir() { 0 } else { meta.len() };

    Ok(DirEntry {
        name,
        path: path.to_path_buf(),
        kind,
        is_symlink,
        size,
        modified: meta.modified().ok(),
        hidden,
    })
}
