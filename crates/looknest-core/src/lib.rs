mod history;
mod path;
mod selection;
mod sort;
mod tabs;
mod typeahead;

pub use history::History;
pub use looknest_fs::{DirEntry, EntryKind};
pub use path::{display_name, normalize_path, resolve_open_target};
pub use selection::Selection;
pub use sort::{prepare_entries, SortDir, SortKey};
pub use tabs::{CloseTabResult, OpenTabResult, Tab, TabId, TabSet};
pub use typeahead::{typeahead_index, TYPEAHEAD_TIMEOUT_SECS};

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("{0}")]
    Message(String),
}
