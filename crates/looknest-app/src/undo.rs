//! 文件操作的撤销和重做。

use looknest_fs::{copy_item, move_item, restore_trashed, FsError, Transfer};
use std::path::{Path, PathBuf};

const LIMIT: usize = 50;

#[derive(Clone, Debug)]
pub enum Edit {
    Trash {
        items: Vec<TrashItem>,
    },
    Transfer {
        items: Vec<Transfer>,
        /// 撤销拷贝时，副本进废纸篓后的位置，重做时再放回来。
        copy_trash: Vec<Option<PathBuf>>,
    },
}

#[derive(Clone, Debug)]
pub struct TrashItem {
    pub original: PathBuf,
    pub trashed: PathBuf,
    pub restored: PathBuf,
}

impl Edit {
    pub fn trash(originals: Vec<PathBuf>, trashed: Vec<PathBuf>) -> Self {
        let items = originals
            .into_iter()
            .zip(trashed)
            .map(|(original, trashed)| TrashItem {
                restored: original.clone(),
                original,
                trashed,
            })
            .collect();
        Self::Trash { items }
    }

    pub fn transfer(items: Vec<Transfer>) -> Self {
        let copy_trash = vec![None; items.len()];
        Self::Transfer { items, copy_trash }
    }

    fn undo(
        &mut self,
        trash: fn(&Path) -> Result<PathBuf, FsError>,
    ) -> Result<Vec<PathBuf>, FsError> {
        match self {
            Self::Trash { items } => {
                let mut restored = Vec::new();
                for item in items.iter_mut().rev() {
                    item.restored = restore_trashed(&item.trashed, &item.original)?;
                    restored.push(item.restored.clone());
                }
                restored.reverse();
                Ok(restored)
            }
            Self::Transfer { items, copy_trash } => {
                let mut selected = Vec::new();
                for (index, item) in items.iter().enumerate().rev() {
                    if item.copied {
                        copy_trash[index] = Some(trash(&item.to)?);
                    } else if item.from != item.to {
                        move_item(&item.to, &item.from)?;
                        selected.push(item.from.clone());
                    }
                    if let Some((original, trashed)) = &item.replaced {
                        restore_trashed(trashed, original)?;
                    }
                }
                if selected.is_empty() {
                    selected = items.iter().map(|item| item.from.clone()).collect();
                }
                Ok(selected)
            }
        }
    }

    fn redo(
        &mut self,
        trash: fn(&Path) -> Result<PathBuf, FsError>,
    ) -> Result<Vec<PathBuf>, FsError> {
        match self {
            Self::Trash { items } => {
                let mut trashed = Vec::new();
                for item in items.iter_mut() {
                    item.trashed = trash(&item.restored)?;
                    trashed.push(item.trashed.clone());
                }
                Ok(trashed)
            }
            Self::Transfer { items, copy_trash } => {
                let mut selected = Vec::new();
                for (index, item) in items.iter_mut().enumerate() {
                    if let Some((original, _)) = item.replaced.clone() {
                        let trashed = trash(&original)?;
                        item.replaced = Some((original, trashed));
                    }
                    if item.copied {
                        if let Some(trashed) = copy_trash[index].take() {
                            if trashed.exists() {
                                move_item(&trashed, &item.to)?;
                            } else {
                                copy_item(&item.from, &item.to)?;
                            }
                        } else {
                            copy_item(&item.from, &item.to)?;
                        }
                    } else if item.from != item.to {
                        move_item(&item.from, &item.to)?;
                    }
                    selected.push(item.to.clone());
                }
                Ok(selected)
            }
        }
    }

    pub fn touched_paths(&self) -> Vec<PathBuf> {
        match self {
            Self::Trash { items } => items
                .iter()
                .flat_map(|item| {
                    [
                        item.original.clone(),
                        item.trashed.clone(),
                        item.restored.clone(),
                    ]
                })
                .collect(),
            Self::Transfer { items, copy_trash } => items
                .iter()
                .enumerate()
                .flat_map(|(index, item)| {
                    let mut paths = vec![item.from.clone(), item.to.clone()];
                    if let Some((original, trashed)) = &item.replaced {
                        paths.push(original.clone());
                        paths.push(trashed.clone());
                    }
                    if let Some(trashed) = &copy_trash[index] {
                        paths.push(trashed.clone());
                    }
                    paths
                })
                .collect(),
        }
    }
}

#[derive(Default)]
pub struct UndoStack {
    undo: Vec<Edit>,
    redo: Vec<Edit>,
}

impl UndoStack {
    pub fn push(&mut self, edit: Edit) {
        self.undo.push(edit);
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(
        &mut self,
        trash: fn(&Path) -> Result<PathBuf, FsError>,
    ) -> Result<Option<(Vec<PathBuf>, Vec<PathBuf>)>, FsError> {
        let Some(mut edit) = self.undo.pop() else {
            return Ok(None);
        };
        match edit.undo(trash) {
            Ok(selected) => {
                let touched = edit.touched_paths();
                self.redo.push(edit);
                Ok(Some((selected, touched)))
            }
            Err(err) => {
                self.undo.push(edit);
                Err(err)
            }
        }
    }

    pub fn redo(
        &mut self,
        trash: fn(&Path) -> Result<PathBuf, FsError>,
    ) -> Result<Option<(Vec<PathBuf>, Vec<PathBuf>)>, FsError> {
        let Some(mut edit) = self.redo.pop() else {
            return Ok(None);
        };
        match edit.redo(trash) {
            Ok(selected) => {
                let touched = edit.touched_paths();
                self.undo.push(edit);
                Ok(Some((selected, touched)))
            }
            Err(err) => {
                self.redo.push(edit);
                Err(err)
            }
        }
    }
}
