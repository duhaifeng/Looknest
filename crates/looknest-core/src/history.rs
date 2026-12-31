use crate::path::normalize_path;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct History {
    back: Vec<PathBuf>,
    current: PathBuf,
    forward: Vec<PathBuf>,
}

impl History {
    pub fn new(path: PathBuf) -> Self {
        Self {
            back: Vec::new(),
            current: normalize_path(&path),
            forward: Vec::new(),
        }
    }

    pub fn current(&self) -> &Path {
        &self.current
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    pub fn navigate(&mut self, path: PathBuf) -> bool {
        let next = normalize_path(&path);
        if next == self.current {
            return false;
        }
        self.back.push(self.current.clone());
        self.current = next;
        self.forward.clear();
        true
    }

    pub fn go_back(&mut self) -> Option<PathBuf> {
        let previous = self.back.pop()?;
        self.forward.push(self.current.clone());
        self.current = previous;
        Some(self.current.clone())
    }

    pub fn go_forward(&mut self) -> Option<PathBuf> {
        let next = self.forward.pop()?;
        self.back.push(self.current.clone());
        self.current = next;
        Some(self.current.clone())
    }

    pub fn go_parent(&mut self) -> Option<PathBuf> {
        let parent = self.current.parent()?.to_path_buf();
        if parent.as_os_str().is_empty() || parent == self.current {
            return None;
        }
        self.navigate(parent);
        Some(self.current.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn back_and_forward_restore_paths() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();

        let mut history = History::new(a.clone());
        assert!(history.navigate(b.clone()));
        assert_eq!(history.current(), fs::canonicalize(&b).unwrap());
        history.go_back();
        assert_eq!(history.current(), fs::canonicalize(&a).unwrap());
        history.go_forward();
        assert_eq!(history.current(), fs::canonicalize(&b).unwrap());
    }

    #[test]
    fn navigating_after_back_clears_forward() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        let c = dir.path().join("c");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        fs::create_dir(&c).unwrap();

        let mut history = History::new(a);
        history.navigate(b);
        history.go_back();
        history.navigate(c.clone());
        assert!(!history.can_go_forward());
        assert_eq!(history.current(), fs::canonicalize(&c).unwrap());
    }
}
