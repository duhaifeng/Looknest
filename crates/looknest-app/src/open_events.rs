//! 接收系统发来的打开、显示请求。
//!
//! 其他应用「打开所在文件夹」时，若 Looknest 是默认文件浏览器，会收到
//! `misc/mvis`；用「打开方式」打开文件夹时会收到 `aevt/odoc`。

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub enum OpenRequest {
    /// 打开这些路径：文件夹进入自身，文件则打开所在文件夹。
    Open(Vec<PathBuf>),
    /// 在所在文件夹中选中这些项目。
    Reveal(Vec<PathBuf>),
}

static TX: OnceLock<Sender<OpenRequest>> = OnceLock::new();

pub fn start() -> Receiver<OpenRequest> {
    let (tx, rx) = mpsc::channel();
    let _ = TX.set(tx);
    #[cfg(target_os = "macos")]
    macos::install();
    rx
}

pub fn reinstall() {
    #[cfg(target_os = "macos")]
    macos::reinstall();
}

fn emit(request: OpenRequest) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(request);
    }
}

/// 把外部给的路径收成「打开哪个文件夹、选中哪些项」。
pub fn group_reveal(paths: &[PathBuf]) -> Vec<(PathBuf, Vec<PathBuf>)> {
    let mut groups: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for path in paths {
        if path.as_os_str().is_empty() {
            continue;
        }
        let (folder, select) = if path.is_dir() {
            (path.clone(), Vec::new())
        } else if let Some(parent) = path.parent() {
            (parent.to_path_buf(), vec![path.clone()])
        } else {
            (path.clone(), Vec::new())
        };
        if let Some((_, items)) = groups.iter_mut().find(|(existing, _)| existing == &folder) {
            for item in select {
                if !items.contains(&item) {
                    items.push(item);
                }
            }
        } else {
            groups.push((folder, select));
        }
    }
    groups
}

#[cfg(target_os = "macos")]
mod macos {
    use super::{emit, OpenRequest};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, NSObject, NSObjectProtocol};
    use objc2::rc::Allocated;
    use objc2::{
        declare_class, msg_send, msg_send_id, mutability, sel, ClassType, DeclaredClass,
    };
    use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSString};
    use std::path::PathBuf;
    use std::sync::OnceLock;

    const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

    struct Shared(Retained<Handler>);
    unsafe impl Send for Shared {}
    unsafe impl Sync for Shared {}
    static HANDLER: OnceLock<Shared> = OnceLock::new();

    declare_class!(
        struct Handler;

        unsafe impl ClassType for Handler {
            type Super = NSObject;
            type Mutability = mutability::InteriorMutable;
            const NAME: &'static str = "LooknestViewerEventHandler";
        }

        impl DeclaredClass for Handler {}

        unsafe impl Handler {
            #[method_id(init)]
            fn init(this: Allocated<Self>) -> Option<Retained<Self>> {
                let this = this.set_ivars(());
                unsafe { msg_send_id![super(this), init] }
            }

            #[method(handleOpen:withReply:)]
            fn handle_open(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
                emit(OpenRequest::Open(paths_from_event(event)));
            }

            #[method(handleReveal:withReply:)]
            fn handle_reveal(
                &self,
                event: &NSAppleEventDescriptor,
                _reply: &NSAppleEventDescriptor,
            ) {
                emit(OpenRequest::Reveal(paths_from_event(event)));
            }

            #[method(willFinishLaunching:)]
            fn will_finish_launching(&self, _note: &AnyObject) {
                register(self);
            }
        }

        unsafe impl NSObjectProtocol for Handler {}
    );

    impl Handler {
        fn new() -> Retained<Self> {
            unsafe { msg_send_id![Self::alloc(), init] }
        }
    }

    pub fn install() {
        if HANDLER.get().is_some() {
            reinstall();
            return;
        }
        let handler = Handler::new();
        register(&handler);
        observe_launch(&handler);
        let _ = HANDLER.set(Shared(handler));
    }

    pub fn reinstall() {
        if let Some(Shared(handler)) = HANDLER.get() {
            register(handler);
        }
    }

    fn register(handler: &Handler) {
        let manager = unsafe { NSAppleEventManager::sharedAppleEventManager() };
        unsafe {
            let _: () = msg_send![
                &*manager,
                setEventHandler: handler,
                andSelector: sel!(handleOpen:withReply:),
                forEventClass: u32::from_be_bytes(*b"aevt"),
                andEventID: u32::from_be_bytes(*b"odoc")
            ];
            let _: () = msg_send![
                &*manager,
                setEventHandler: handler,
                andSelector: sel!(handleReveal:withReply:),
                forEventClass: u32::from_be_bytes(*b"misc"),
                andEventID: u32::from_be_bytes(*b"mvis")
            ];
        }
    }

    fn observe_launch(handler: &Handler) {
        let Some(center_class) = AnyClass::get("NSNotificationCenter") else {
            return;
        };
        let name = NSString::from_str("NSApplicationWillFinishLaunchingNotification");
        unsafe {
            let center: *mut AnyObject = msg_send![center_class, defaultCenter];
            if center.is_null() {
                return;
            }
            let _: () = msg_send![
                center,
                addObserver: handler,
                selector: sel!(willFinishLaunching:),
                name: &*name,
                object: std::ptr::null::<AnyObject>()
            ];
        }
    }

    fn paths_from_event(event: &NSAppleEventDescriptor) -> Vec<PathBuf> {
        let list: Option<Retained<NSAppleEventDescriptor>> =
            unsafe { msg_send_id![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
        let Some(list) = list else {
            return path_from_descriptor(event).into_iter().collect();
        };
        let mut out = Vec::new();
        let count = unsafe { list.numberOfItems() };
        if count == 0 {
            if let Some(path) = path_from_descriptor(&list) {
                out.push(path);
            }
        } else {
            for index in 1..=count {
                if let Some(item) = unsafe { list.descriptorAtIndex(index) } {
                    if let Some(path) = path_from_descriptor(&item) {
                        out.push(path);
                    }
                }
            }
        }
        out
    }

    fn path_from_descriptor(descriptor: &NSAppleEventDescriptor) -> Option<PathBuf> {
        if let Some(url) = unsafe { descriptor.fileURLValue() } {
            if let Some(path) = unsafe { url.path() } {
                return Some(PathBuf::from(path.to_string()));
            }
        }
        let text = unsafe { descriptor.stringValue()? }.to_string();
        if let Some(rest) = text.strip_prefix("file://") {
            let decoded = percent_decode(rest);
            return Some(PathBuf::from(decoded));
        }
        if text.starts_with('/') {
            return Some(PathBuf::from(text));
        }
        None
    }

    fn percent_decode(input: &str) -> String {
        let bytes = input.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                if let (Some(hi), Some(lo)) = (from_hex(bytes[i + 1]), from_hex(bytes[i + 2])) {
                    out.push((hi << 4) | lo);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    fn from_hex(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reveal_groups_files_in_the_same_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder");
        fs::create_dir(&folder).unwrap();
        let a = folder.join("a.txt");
        let b = folder.join("b.txt");
        fs::write(&a, b"a").unwrap();
        fs::write(&b, b"b").unwrap();

        let groups = group_reveal(&[a.clone(), b.clone(), folder.clone()]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].0, folder);
        assert_eq!(groups[0].1, vec![a, b]);
    }
}
