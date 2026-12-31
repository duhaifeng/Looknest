use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Selection {
    selected: BTreeSet<PathBuf>,
    anchor: Option<usize>,
    focus: Option<usize>,
}

impl Selection {
    pub fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
        self.focus = None;
    }

    pub fn click(
        &mut self,
        index: usize,
        path: &Path,
        command: bool,
        shift: bool,
        visible: &[PathBuf],
    ) {
        if shift {
            let anchor = self.anchor.unwrap_or(index);
            self.select_range(anchor, index, visible);
            self.focus = Some(index);
            if self.anchor.is_none() {
                self.anchor = Some(index);
            }
            return;
        }

        if command {
            if !self.selected.insert(path.to_path_buf()) {
                self.selected.remove(path);
            }
            self.anchor = Some(index);
            self.focus = Some(index);
            return;
        }

        self.selected.clear();
        self.selected.insert(path.to_path_buf());
        self.anchor = Some(index);
        self.focus = Some(index);
    }

    pub fn select_all(&mut self, visible: &[PathBuf]) {
        self.selected = visible.iter().cloned().collect();
        self.anchor = if visible.is_empty() { None } else { Some(0) };
        self.focus = visible.len().checked_sub(1);
    }

    /// 只选中这些路径里当前可见的项，焦点落在最后一项。
    pub fn select_only(&mut self, paths: &[PathBuf], visible: &[PathBuf]) {
        self.clear();
        for path in paths {
            if let Some(index) = visible.iter().position(|item| item == path) {
                self.selected.insert(path.clone());
                self.anchor = Some(index);
                self.focus = Some(index);
            }
        }
    }

    pub fn retain_existing(&mut self, visible: &[PathBuf]) {
        self.selected
            .retain(|path| visible.iter().any(|item| item == path));
        if let Some(index) = self.focus {
            if index >= visible.len() {
                self.focus = visible.len().checked_sub(1);
            }
        }
        if let Some(index) = self.anchor {
            if index >= visible.len() {
                self.anchor = visible.len().checked_sub(1);
            }
        }
    }

    pub fn is_selected(&self, path: &Path) -> bool {
        self.selected.contains(path)
    }

    pub fn selected_paths(&self) -> Vec<PathBuf> {
        self.selected.iter().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.selected.len()
    }

    pub fn is_empty(&self) -> bool {
        self.selected.is_empty()
    }

    pub fn focus_index(&self) -> Option<usize> {
        self.focus
    }

    pub fn move_focus(&mut self, delta: isize, visible: &[PathBuf], extend: bool) {
        if visible.is_empty() {
            self.clear();
            return;
        }
        let current = self.focus.unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, visible.len() as isize - 1) as usize;
        if extend {
            let anchor = self.anchor.unwrap_or(current as usize);
            self.select_range(anchor, next, visible);
            self.focus = Some(next);
        } else {
            self.click(next, &visible[next], false, false, visible);
        }
    }

    fn select_range(&mut self, start: usize, end: usize, visible: &[PathBuf]) {
        if visible.is_empty() {
            self.clear();
            return;
        }
        let (from, to) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        let to = to.min(visible.len() - 1);
        let from = from.min(to);
        self.selected.clear();
        for path in &visible[from..=to] {
            self.selected.insert(path.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths() -> Vec<PathBuf> {
        vec![
            PathBuf::from("a"),
            PathBuf::from("b"),
            PathBuf::from("c"),
            PathBuf::from("d"),
        ]
    }

    #[test]
    fn click_selects_single_item() {
        let visible = paths();
        let mut selection = Selection::default();
        selection.click(1, &visible[1], false, false, &visible);
        assert_eq!(selection.selected_paths(), vec![PathBuf::from("b")]);
    }

    #[test]
    fn command_click_toggles_items() {
        let visible = paths();
        let mut selection = Selection::default();
        selection.click(0, &visible[0], false, false, &visible);
        selection.click(2, &visible[2], true, false, &visible);
        assert_eq!(
            selection.selected_paths(),
            vec![PathBuf::from("a"), PathBuf::from("c")]
        );
        selection.click(0, &visible[0], true, false, &visible);
        assert_eq!(selection.selected_paths(), vec![PathBuf::from("c")]);
    }

    #[test]
    fn shift_click_selects_range() {
        let visible = paths();
        let mut selection = Selection::default();
        selection.click(1, &visible[1], false, false, &visible);
        selection.click(3, &visible[3], false, true, &visible);
        assert_eq!(
            selection.selected_paths(),
            vec![PathBuf::from("b"), PathBuf::from("c"), PathBuf::from("d")]
        );
    }
}
