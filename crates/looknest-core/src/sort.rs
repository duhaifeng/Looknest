use looknest_fs::DirEntry;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SortKey {
    Name,
    Size,
    Modified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SortDir {
    Asc,
    Desc,
}

impl SortDir {
    pub fn toggle(self) -> Self {
        match self {
            Self::Asc => Self::Desc,
            Self::Desc => Self::Asc,
        }
    }
}

pub fn prepare_entries(
    entries: &[DirEntry],
    show_hidden: bool,
    key: SortKey,
    dir: SortDir,
) -> Vec<DirEntry> {
    let mut visible: Vec<DirEntry> = entries
        .iter()
        .filter(|entry| show_hidden || !entry.hidden)
        .cloned()
        .collect();
    sort_entries(&mut visible, key, dir);
    visible
}

pub fn sort_entries(entries: &mut [DirEntry], key: SortKey, dir: SortDir) {
    entries.sort_by(|left, right| compare_entries(left, right, key, dir));
}

fn compare_entries(left: &DirEntry, right: &DirEntry, key: SortKey, dir: SortDir) -> Ordering {
    match (left.is_dir(), right.is_dir()) {
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        _ => {}
    }

    let ordering = match key {
        SortKey::Name => compare_name(&left.name, &right.name),
        SortKey::Size => left
            .size
            .cmp(&right.size)
            .then_with(|| compare_name(&left.name, &right.name)),
        SortKey::Modified => left
            .modified
            .cmp(&right.modified)
            .then_with(|| compare_name(&left.name, &right.name)),
    };

    match dir {
        SortDir::Asc => ordering,
        SortDir::Desc => ordering.reverse(),
    }
}

fn compare_name(left: &str, right: &str) -> Ordering {
    left.to_lowercase()
        .cmp(&right.to_lowercase())
        .then_with(|| left.cmp(right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use looknest_fs::EntryKind;
    use std::path::PathBuf;
    use std::time::{Duration, UNIX_EPOCH};

    fn entry(name: &str, is_dir: bool, size: u64, secs: u64, hidden: bool) -> DirEntry {
        DirEntry {
            name: name.to_string(),
            path: PathBuf::from(name),
            kind: if is_dir {
                EntryKind::Directory
            } else {
                EntryKind::File
            },
            is_symlink: false,
            size,
            modified: Some(UNIX_EPOCH + Duration::from_secs(secs)),
            hidden,
        }
    }

    #[test]
    fn folders_stay_ahead_when_sorting_by_name() {
        let mut entries = vec![
            entry("zeta.txt", false, 10, 1, false),
            entry("beta", true, 0, 1, false),
            entry("alpha.txt", false, 20, 1, false),
            entry("alpha", true, 0, 1, false),
        ];
        sort_entries(&mut entries, SortKey::Name, SortDir::Asc);
        let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "beta", "alpha.txt", "zeta.txt"]);
    }

    #[test]
    fn descending_size_keeps_folders_first() {
        let mut entries = vec![
            entry("small.txt", false, 1, 1, false),
            entry("folder", true, 0, 1, false),
            entry("large.txt", false, 99, 1, false),
        ];
        sort_entries(&mut entries, SortKey::Size, SortDir::Desc);
        let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec!["folder", "large.txt", "small.txt"]);
    }

    #[test]
    fn hidden_entries_are_filtered_by_default() {
        let entries = vec![
            entry(".secret", false, 1, 1, true),
            entry("visible.txt", false, 1, 1, false),
        ];
        let visible = prepare_entries(&entries, false, SortKey::Name, SortDir::Asc);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].name, "visible.txt");
    }
}
