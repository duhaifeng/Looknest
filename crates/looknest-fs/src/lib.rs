mod list;
mod open;
mod places;
mod watch;

pub use list::{list_dir, DirEntry, EntryKind, ListOutcome};
pub use open::{open_in_terminal, open_path, terminal_directory};
pub use places::{expand_user_path, home_dir, sidebar_places, Place};
pub use watch::DirWatcher;

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum FsError {
    #[error("无法读取 {path}: {source}")]
    ReadDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("无法打开 {path}: {source}")]
    Open {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("路径不存在: {0}")]
    NotFound(PathBuf),
    #[error("不是目录: {0}")]
    NotDirectory(PathBuf),
    #[error("{0}")]
    Message(String),
}
