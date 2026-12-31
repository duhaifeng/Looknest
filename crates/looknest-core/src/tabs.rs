use crate::history::History;
use crate::path::{display_name, normalize_path};
use crate::selection::Selection;
use crate::sort::{SortDir, SortKey};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TabId(pub u64);

#[derive(Clone, Debug)]
pub struct Tab {
    pub id: TabId,
    pub history: History,
    pub sort_key: SortKey,
    pub sort_dir: SortDir,
    pub show_hidden: bool,
    pub selection: Selection,
}

impl Tab {
    fn new(id: TabId, path: PathBuf) -> Self {
        Self {
            id,
            history: History::new(path),
            sort_key: SortKey::Name,
            sort_dir: SortDir::Asc,
            show_hidden: false,
            selection: Selection::default(),
        }
    }

    pub fn path(&self) -> &Path {
        self.history.current()
    }

    pub fn title(&self) -> String {
        display_name(self.path())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenTabResult {
    FocusedExisting(TabId),
    OpenedNew(TabId),
    Navigated(TabId),
}

#[derive(Clone, Debug)]
pub struct TabSet {
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
}

impl TabSet {
    pub fn new(path: PathBuf) -> Self {
        let tab = Tab::new(TabId(1), path);
        Self {
            tabs: vec![tab],
            active: 0,
            next_id: 2,
        }
    }

    /// 按保存的顺序恢复标签。路径为空时返回 `None`。
    pub fn restore(paths: Vec<PathBuf>, active: usize) -> Option<Self> {
        if paths.is_empty() {
            return None;
        }
        let tabs: Vec<Tab> = paths
            .into_iter()
            .enumerate()
            .map(|(index, path)| Tab::new(TabId(index as u64 + 1), path))
            .collect();
        let active = active.min(tabs.len() - 1);
        let next_id = tabs.len() as u64 + 1;
        Some(Self {
            tabs,
            active,
            next_id,
        })
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active(&self) -> &Tab {
        &self.tabs[self.active]
    }

    pub fn active_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    pub fn get(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    pub fn get_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    pub fn activate(&mut self, id: TabId) -> bool {
        if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
            self.active = index;
            true
        } else {
            false
        }
    }

    /// 侧栏和路径栏：同一路径已打开则前置该标签，否则在当前标签进入该路径。
    pub fn open_or_focus(&mut self, path: PathBuf) -> OpenTabResult {
        let normalized = normalize_path(&path);
        if let Some(index) = self.tabs.iter().position(|tab| tab.path() == normalized) {
            self.active = index;
            return OpenTabResult::FocusedExisting(self.tabs[index].id);
        }

        self.active_mut().history.navigate(normalized);
        self.active_mut().selection.clear();
        OpenTabResult::Navigated(self.active().id)
    }

    /// 启动参数和二次启动：同一路径已打开则前置该标签，否则新开标签。
    pub fn open_path_in_new_tab_or_focus(&mut self, path: PathBuf) -> OpenTabResult {
        let normalized = normalize_path(&path);
        if let Some(index) = self.tabs.iter().position(|tab| tab.path() == normalized) {
            self.active = index;
            OpenTabResult::FocusedExisting(self.tabs[index].id)
        } else {
            let id = self.push_tab(normalized);
            OpenTabResult::OpenedNew(id)
        }
    }

    pub fn new_tab(&mut self, path: PathBuf) -> TabId {
        self.push_tab(normalize_path(&path))
    }

    pub fn close_active(&mut self) -> CloseTabResult {
        if self.tabs.len() == 1 {
            return CloseTabResult::CloseWindow;
        }
        let removed = self.tabs.remove(self.active);
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        CloseTabResult::Closed(removed.id)
    }

    /// 关闭指定标签；关掉后台标签时，当前标签保持不变。
    pub fn close(&mut self, id: TabId) -> CloseTabResult {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return CloseTabResult::Closed(id);
        };
        if index == self.active {
            return self.close_active();
        }
        self.tabs.remove(index);
        if index < self.active {
            self.active -= 1;
        }
        CloseTabResult::Closed(id)
    }

    fn push_tab(&mut self, path: PathBuf) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        self.tabs.push(Tab::new(id, path));
        self.active = self.tabs.len() - 1;
        id
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CloseTabResult {
    Closed(TabId),
    CloseWindow,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn opening_same_path_focuses_existing_tab() {
        let dir = tempfile::tempdir().unwrap();
        let downloads = dir.path().join("Downloads");
        let documents = dir.path().join("Documents");
        fs::create_dir(&downloads).unwrap();
        fs::create_dir(&documents).unwrap();

        let mut tabs = TabSet::new(downloads.clone());
        tabs.new_tab(documents.clone());
        assert_eq!(tabs.tabs().len(), 2);

        let result = tabs.open_path_in_new_tab_or_focus(downloads.clone());
        assert!(matches!(result, OpenTabResult::FocusedExisting(_)));
        assert_eq!(tabs.tabs().len(), 2);
        assert_eq!(tabs.active().path(), fs::canonicalize(&downloads).unwrap());
    }

    #[test]
    fn new_tab_can_duplicate_current_path() {
        let dir = tempfile::tempdir().unwrap();
        let mut tabs = TabSet::new(dir.path().to_path_buf());
        tabs.new_tab(dir.path().to_path_buf());
        assert_eq!(tabs.tabs().len(), 2);
    }

    #[test]
    fn closing_last_tab_requests_window_close() {
        let dir = tempfile::tempdir().unwrap();
        let mut tabs = TabSet::new(dir.path().to_path_buf());
        assert_eq!(tabs.close_active(), CloseTabResult::CloseWindow);
    }

    #[test]
    fn restore_keeps_tab_order_and_active_index() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("one");
        let second = dir.path().join("two");
        fs::create_dir(&first).unwrap();
        fs::create_dir(&second).unwrap();
        let tabs = TabSet::restore(vec![first.clone(), second.clone()], 1).unwrap();
        assert_eq!(tabs.tabs().len(), 2);
        assert_eq!(tabs.active_index(), 1);
        assert_eq!(tabs.tabs()[0].path(), fs::canonicalize(&first).unwrap());
        assert_eq!(tabs.active().path(), fs::canonicalize(&second).unwrap());
        assert!(TabSet::restore(Vec::new(), 0).is_none());
    }
}
