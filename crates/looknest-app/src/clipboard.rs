//! 文件剪贴板。macOS 上写入 Finder 能识别的文件列表，剪切状态只在本应用内有效。

use std::path::PathBuf;

pub fn write_files(paths: &[PathBuf], cut: bool) {
    platform::write_files(paths, cut);
}

pub fn read_files() -> Option<(Vec<PathBuf>, bool)> {
    platform::read_files()
}

pub fn read_text() -> Option<String> {
    platform::read_text()
}

fn existing_paths(paths: impl IntoIterator<Item = PathBuf>) -> Option<Vec<PathBuf>> {
    let paths: Vec<PathBuf> = paths.into_iter().filter(|path| path.exists()).collect();
    if paths.is_empty() {
        None
    } else {
        Some(paths)
    }
}

fn paths_from_text(text: &str) -> Option<Vec<PathBuf>> {
    existing_paths(text.lines().filter_map(|line| {
        let line = line.trim();
        if line.is_empty() {
            None
        } else {
            let path = PathBuf::from(line);
            path.is_absolute().then_some(path)
        }
    }))
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::{
        NSFilenamesPboardType, NSPasteboard, NSPasteboardItem, NSPasteboardTypeFileURL,
        NSPasteboardTypeString, NSPasteboardWriting,
    };
    use objc2_foundation::{NSArray, NSString, NSURL};

    const CUT_TYPE: &str = "dev.looknest.cut";

    pub fn write_files(paths: &[PathBuf], cut: bool) {
        let strings: Vec<_> = paths
            .iter()
            .filter_map(|path| path.to_str().map(NSString::from_str))
            .collect();
        if strings.is_empty() {
            return;
        }
        let text = paths
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join("\n");

        unsafe {
            let pasteboard = NSPasteboard::generalPasteboard();
            pasteboard.clearContents();

            let items: Vec<_> = paths
                .iter()
                .filter_map(|path| {
                    let text = path.to_str()?;
                    let item = NSPasteboardItem::new();
                    let url = NSURL::fileURLWithPath(&NSString::from_str(text));
                    if let Some(abs) = url.absoluteString() {
                        item.setString_forType(&abs, NSPasteboardTypeFileURL);
                    }
                    Some(ProtocolObject::<dyn NSPasteboardWriting>::from_retained(
                        item,
                    ))
                })
                .collect();
            if !items.is_empty() {
                pasteboard.writeObjects(&NSArray::from_vec(items));
            }

            let filenames = NSArray::from_vec(strings);
            pasteboard.setPropertyList_forType(&filenames, NSFilenamesPboardType);
            pasteboard.setString_forType(&NSString::from_str(&text), NSPasteboardTypeString);
            if cut {
                pasteboard
                    .setString_forType(&NSString::from_str("cut"), &NSString::from_str(CUT_TYPE));
            }
        }
    }

    pub fn read_files() -> Option<(Vec<PathBuf>, bool)> {
        unsafe {
            let pasteboard = NSPasteboard::generalPasteboard();
            let cut = pasteboard
                .stringForType(&NSString::from_str(CUT_TYPE))
                .is_some();
            if let Some(paths) = file_urls(&pasteboard) {
                return Some((paths, cut));
            }
            let text = pasteboard
                .stringForType(NSPasteboardTypeString)
                .map(|text| text.to_string())?;
            paths_from_text(&text).map(|paths| (paths, cut))
        }
    }

    pub fn read_text() -> Option<String> {
        unsafe {
            NSPasteboard::generalPasteboard()
                .stringForType(NSPasteboardTypeString)
                .map(|text| text.to_string())
        }
    }

    unsafe fn file_urls(pasteboard: &NSPasteboard) -> Option<Vec<PathBuf>> {
        let items = pasteboard.pasteboardItems()?;
        let mut paths = Vec::new();
        for index in 0..items.len() {
            let item = items.objectAtIndex(index);
            let Some(text) = item.stringForType(NSPasteboardTypeFileURL) else {
                continue;
            };
            let Some(url) = NSURL::URLWithString(&text) else {
                continue;
            };
            if let Some(path) = url.path() {
                paths.push(PathBuf::from(path.to_string()));
            }
        }
        existing_paths(paths)
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::*;
    use std::sync::Mutex;

    static CUT: Mutex<bool> = Mutex::new(false);
    static TEXT: Mutex<String> = Mutex::new(String::new());

    pub fn write_files(paths: &[PathBuf], cut: bool) {
        let text = paths
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        *CUT.lock().unwrap() = cut;
        *TEXT.lock().unwrap() = text;
    }

    pub fn read_files() -> Option<(Vec<PathBuf>, bool)> {
        let text = TEXT.lock().unwrap().clone();
        let cut = *CUT.lock().unwrap();
        paths_from_text(&text).map(|paths| (paths, cut))
    }

    pub fn read_text() -> Option<String> {
        let text = TEXT.lock().unwrap().clone();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }
}
