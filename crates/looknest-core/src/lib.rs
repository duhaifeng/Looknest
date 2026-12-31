mod history;
mod path;
mod selection;
mod sort;
mod tabs;

pub use history::History;
pub use looknest_fs::{DirEntry, EntryKind};
pub use path::{display_name, normalize_path, resolve_open_target};
pub use selection::Selection;
pub use sort::{prepare_entries, SortDir, SortKey};
pub use tabs::{CloseTabResult, OpenTabResult, Tab, TabId, TabSet};

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("{0}")]
    Message(String),
}
