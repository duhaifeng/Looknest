use std::env;
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Place {
    pub id: &'static str,
    pub label: &'static str,
    pub path: PathBuf,
}

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn sidebar_places() -> Vec<Place> {
    let home = home_dir();
    vec![
        Place {
            id: "home",
            label: "家目录",
            path: home.clone(),
        },
        Place {
            id: "desktop",
            label: "桌面",
            path: home.join("Desktop"),
        },
        Place {
            id: "documents",
            label: "文稿",
            path: home.join("Documents"),
        },
        Place {
            id: "downloads",
            label: "下载",
            path: home.join("Downloads"),
        },
    ]
}

pub fn expand_user_path(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed == "~" {
        return home_dir();
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return home_dir().join(rest);
    }
    PathBuf::from(trimmed)
}
