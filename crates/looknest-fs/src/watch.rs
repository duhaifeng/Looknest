use crate::FsError;
use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

pub struct DirWatcher {
    watcher: RecommendedWatcher,
    rx: Receiver<notify::Result<Event>>,
    watched: Vec<PathBuf>,
    pending: bool,
    last_event: Option<Instant>,
    changed: Vec<PathBuf>,
}

impl DirWatcher {
    pub fn new() -> Result<Self, FsError> {
        let (tx, rx) = mpsc::channel();
        let watcher = RecommendedWatcher::new(
            move |result| {
                let _ = tx.send(result);
            },
            Config::default(),
        )
        .map_err(|err| FsError::Message(format!("无法启动目录监视: {err}")))?;

        Ok(Self {
            watcher,
            rx,
            watched: Vec::new(),
            pending: false,
            last_event: None,
            changed: Vec::new(),
        })
    }

    pub fn set_paths(&mut self, paths: &[PathBuf]) -> Result<(), FsError> {
        let mut next: Vec<PathBuf> = paths.to_vec();
        next.sort();
        next.dedup();
        if next == self.watched {
            return Ok(());
        }

        for path in &self.watched {
            let _ = self.watcher.unwatch(path);
        }
        self.watched.clear();

        for path in next {
            if path.is_dir() {
                self.watcher
                    .watch(&path, RecursiveMode::NonRecursive)
                    .map_err(|err| {
                        FsError::Message(format!("无法监视 {}: {err}", path.display()))
                    })?;
                self.watched.push(path);
            }
        }
        Ok(())
    }

    pub fn poll_changed(&mut self) -> Vec<PathBuf> {
        loop {
            match self.rx.try_recv() {
                Ok(Ok(event)) => {
                    self.pending = true;
                    self.last_event = Some(Instant::now());
                    for path in event.paths {
                        if let Some(parent) = watched_parent(&path, &self.watched) {
                            if !self.changed.contains(&parent) {
                                self.changed.push(parent);
                            }
                        }
                    }
                }
                Ok(Err(_)) => {
                    self.pending = true;
                    self.last_event = Some(Instant::now());
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }

        if self.pending {
            if let Some(last) = self.last_event {
                if last.elapsed() >= Duration::from_millis(180) {
                    self.pending = false;
                    let changed = if self.changed.is_empty() {
                        self.watched.clone()
                    } else {
                        std::mem::take(&mut self.changed)
                    };
                    return changed;
                }
            }
        }

        Vec::new()
    }

    pub fn has_pending(&self) -> bool {
        self.pending
    }
}

fn watched_parent(path: &Path, watched: &[PathBuf]) -> Option<PathBuf> {
    if let Some(found) = watched.iter().find(|item| same_path(item, path)) {
        return Some(found.clone());
    }
    path.parent()
        .and_then(|parent| watched.iter().find(|item| same_path(item, parent)).cloned())
}

fn same_path(left: &Path, right: &Path) -> bool {
    if left == right {
        return true;
    }
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}
