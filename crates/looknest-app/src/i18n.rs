//! 界面语言：默认跟随系统，也可用 LOOKNEST_LANG=zh 或 en 覆盖。

use looknest_fs::Place;
use std::env;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    Zh,
    En,
}

static LANGUAGE: AtomicU8 = AtomicU8::new(0);

pub fn init() {
    set_language(detect_language());
}

pub fn set_language(language: Language) {
    LANGUAGE.store(
        match language {
            Language::Zh => 0,
            Language::En => 1,
        },
        Ordering::Relaxed,
    );
}

pub fn language() -> Language {
    match LANGUAGE.load(Ordering::Relaxed) {
        1 => Language::En,
        _ => Language::Zh,
    }
}

pub fn t(key: Key) -> &'static str {
    match language() {
        Language::Zh => key.zh(),
        Language::En => key.en(),
    }
}

pub fn place_label(place: &Place) -> String {
    match place.id.as_str() {
        "home" => t(Key::Home).to_string(),
        "desktop" => t(Key::Desktop).to_string(),
        "documents" => t(Key::Documents).to_string(),
        "downloads" => t(Key::Downloads).to_string(),
        "applications" => t(Key::Applications).to_string(),
        _ => place.label.clone(),
    }
}

pub fn folders_count(count: usize) -> String {
    match language() {
        Language::Zh => format!("{count} 个文件夹"),
        Language::En => {
            if count == 1 {
                "1 folder".to_string()
            } else {
                format!("{count} folders")
            }
        }
    }
}

pub fn items_count(count: usize) -> String {
    match language() {
        Language::Zh => format!("{count} 项"),
        Language::En => {
            if count == 1 {
                "1 item".to_string()
            } else {
                format!("{count} items")
            }
        }
    }
}

pub fn selected_count(selected: usize, total: usize) -> String {
    match language() {
        Language::Zh => format!("已选 {selected} 项（共 {total} 项）"),
        Language::En => format!("{selected} of {total} selected"),
    }
}

pub fn search_truncated(limit: usize) -> String {
    match language() {
        Language::Zh => format!("只显示前 {limit} 项搜索结果"),
        Language::En => format!("Showing the first {limit} search results"),
    }
}

pub fn skipped_unreadable(count: usize) -> String {
    match language() {
        Language::Zh => format!("已跳过 {count} 个无法读取的项目"),
        Language::En => format!("Skipped {count} unreadable items"),
    }
}

pub fn cut_count(count: usize) -> String {
    match language() {
        Language::Zh => format!("已剪切 {count} 项"),
        Language::En => format!("Cut {count} items"),
    }
}

pub fn copied_count(count: usize) -> String {
    match language() {
        Language::Zh => format!("已拷贝 {count} 项"),
        Language::En => format!("Copied {count} items"),
    }
}

pub fn pasted_count(count: usize) -> String {
    match language() {
        Language::Zh => format!("已粘贴 {count} 项"),
        Language::En => format!("Pasted {count} items"),
    }
}

pub fn moved_count(count: usize) -> String {
    match language() {
        Language::Zh => format!("已移动 {count} 项"),
        Language::En => format!("Moved {count} items"),
    }
}

pub fn trashed_count(count: usize) -> String {
    match language() {
        Language::Zh => format!("已移到废纸篓（{count} 项）"),
        Language::En => format!("Moved {count} items to Trash"),
    }
}

pub fn undone() -> String {
    match language() {
        Language::Zh => "已撤销".to_string(),
        Language::En => "Undone".to_string(),
    }
}

pub fn redone() -> String {
    match language() {
        Language::Zh => "已重做".to_string(),
        Language::En => "Redone".to_string(),
    }
}

pub fn nothing_to_undo() -> String {
    match language() {
        Language::Zh => "没有可撤销的操作".to_string(),
        Language::En => "Nothing to undo".to_string(),
    }
}

pub fn nothing_to_redo() -> String {
    match language() {
        Language::Zh => "没有可重做的操作".to_string(),
        Language::En => "Nothing to redo".to_string(),
    }
}

pub fn already_exists(name: &str) -> String {
    match language() {
        Language::Zh => format!("“{name}”已经存在"),
        Language::En => format!("\"{name}\" already exists"),
    }
}

pub fn replace_hint(folder: &str) -> String {
    match language() {
        Language::Zh => format!("“{folder}”里已有同名项目。替换后，原有项目会移到废纸篓。"),
        Language::En => format!(
            "“{folder}” already has an item with this name. Replacing moves the existing item to the Trash."
        ),
    }
}

pub fn added_favorites(count: usize) -> String {
    match language() {
        Language::Zh if count == 1 => "已加入个人收藏".to_string(),
        Language::Zh => format!("已加入 {count} 个文件夹"),
        Language::En if count == 1 => "Added to Favorites".to_string(),
        Language::En => format!("Added {count} folders to Favorites"),
    }
}

pub fn installed_apps(count: usize) -> String {
    match language() {
        Language::Zh if count == 1 => "已安装到应用程序".to_string(),
        Language::Zh => format!("已安装 {count} 个应用"),
        Language::En if count == 1 => "Installed to Applications".to_string(),
        Language::En => format!("Installed {count} apps"),
    }
}

pub fn cannot_create_menu(err: impl std::fmt::Display) -> String {
    match language() {
        Language::Zh => format!("无法创建菜单: {err}"),
        Language::En => format!("Cannot create menu: {err}"),
    }
}

#[cfg_attr(test, allow(dead_code))]
pub fn cannot_save_favorites(err: impl std::fmt::Display) -> String {
    match language() {
        Language::Zh => format!("无法保存个人收藏: {err}"),
        Language::En => format!("Cannot save Favorites: {err}"),
    }
}

#[cfg_attr(test, allow(dead_code))]
pub fn cannot_save_settings(err: impl std::fmt::Display) -> String {
    match language() {
        Language::Zh => format!("无法保存设置: {err}"),
        Language::En => format!("Cannot save settings: {err}"),
    }
}

#[cfg_attr(test, allow(dead_code))]
pub fn cannot_save_session(err: impl std::fmt::Display) -> String {
    match language() {
        Language::Zh => format!("无法保存上次打开的标签页: {err}"),
        Language::En => format!("Cannot save the last session: {err}"),
    }
}

pub fn cannot_set_default_browser(err: impl std::fmt::Display) -> String {
    match language() {
        Language::Zh => format!("无法更改默认文件浏览器: {err}"),
        Language::En => format!("Cannot change the default file browser: {err}"),
    }
}

pub fn bytes(size: u64) -> String {
    match language() {
        Language::Zh => format!("{size} 字节"),
        Language::En => {
            if size == 1 {
                "1 byte".to_string()
            } else {
                format!("{size} bytes")
            }
        }
    }
}

pub fn today(time: &str) -> String {
    match language() {
        Language::Zh => format!("今天 {time}"),
        Language::En => format!("Today {time}"),
    }
}

pub fn yesterday(time: &str) -> String {
    match language() {
        Language::Zh => format!("昨天 {time}"),
        Language::En => format!("Yesterday {time}"),
    }
}

pub fn date_time(year: i32, month: u32, day: u32, time: &str) -> String {
    match language() {
        Language::Zh => format!("{year}年{month}月{day}日 {time}"),
        Language::En => format!("{year}-{month:02}-{day:02} {time}"),
    }
}

pub fn localize_error(message: &str) -> String {
    if language() == Language::Zh {
        return message.to_string();
    }
    const PREFIXES: &[(&str, &str)] = &[
        ("无法读取 ", "Cannot read "),
        ("无法打开 ", "Cannot open "),
        ("路径不存在: ", "Path does not exist: "),
        ("不是目录: ", "Not a directory: "),
        ("无法操作 ", "Cannot operate on "),
        ("无法启动目录监视: ", "Cannot start directory watch: "),
        ("无法监视 ", "Cannot watch "),
        ("无效路径: ", "Invalid path: "),
        ("无法移到废纸篓 ", "Cannot move to Trash "),
        ("无法打开简介: ", "Cannot open Info: "),
        ("系统打开失败: ", "System open failed: "),
        ("无法打开: ", "Cannot open: "),
        ("无法拷贝 ", "Cannot copy "),
        ("无法还原 ", "Cannot restore "),
    ];
    for (zh, en) in PREFIXES {
        if let Some(rest) = message.strip_prefix(zh) {
            return format!("{en}{rest}");
        }
    }
    if let Some(rest) = message.strip_prefix("不能把 ") {
        if let Some(path) = rest.strip_suffix(" 粘贴到它自己里面") {
            return format!("Cannot paste {path} into itself");
        }
    }
    if let Some(rest) = message.strip_prefix("无法为 ") {
        if let Some(path) = rest.strip_suffix(" 生成不冲突的名称") {
            return format!("Cannot create a unique name for {path}");
        }
    }
    if let Some(rest) = message.strip_prefix("无法替换 ") {
        if let Some(path) = rest.strip_suffix("，要移动的项目就在它里面") {
            return format!("Cannot replace {path}, the item being moved is inside it");
        }
    }
    if let Some(rest) = message.strip_prefix("无法还原 ") {
        if let Some(path) = rest.strip_suffix("，目标位置已有同名项目") {
            return format!("Cannot restore {path}, an item with that name is already there");
        }
    }
    if message == "找不到家目录，无法移到废纸篓" {
        return "Cannot find the home folder, cannot move to Trash".to_string();
    }
    if message == "当前系统无法打开 Finder 简介" {
        return "Finder Info is not available on this system".to_string();
    }
    message.to_string()
}

fn detect_language() -> Language {
    if let Ok(value) = env::var("LOOKNEST_LANG") {
        if let Some(language) = parse_language(&value) {
            return language;
        }
    }
    #[cfg(test)]
    {
        Language::Zh
    }
    #[cfg(not(test))]
    {
        if let Some(language) = system_language() {
            return language;
        }
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(value) = env::var(key) {
                if let Some(language) = parse_language(&value) {
                    return language;
                }
            }
        }
        Language::En
    }
}

fn parse_language(value: &str) -> Option<Language> {
    let value = value.trim().to_ascii_lowercase();
    if value.is_empty() || value == "c" || value == "posix" {
        return None;
    }
    if value.starts_with("zh") || value.contains("zh-") || value.contains("zh_") {
        Some(Language::Zh)
    } else if value.starts_with("en") || value.contains("en-") || value.contains("en_") {
        Some(Language::En)
    } else {
        None
    }
}

#[cfg(all(not(test), target_os = "macos"))]
fn system_language() -> Option<Language> {
    let output = std::process::Command::new("defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines()
        .map(|line| {
            line.trim()
                .trim_matches(|c| c == '"' || c == ',' || c == '(' || c == ')')
        })
        .find(|line| !line.is_empty())
        .and_then(parse_language)
}

#[cfg(all(not(test), not(target_os = "macos")))]
fn system_language() -> Option<Language> {
    None
}

#[derive(Clone, Copy)]
pub enum Key {
    Favorites,
    Home,
    Desktop,
    Documents,
    Downloads,
    Applications,
    RemoveFromFavorites,
    OpenInNewTab,
    Open,
    Back,
    Forward,
    Parent,
    BackMenu,
    ForwardMenu,
    ParentMenu,
    OpenTerminalHere,
    NewTab,
    HideHidden,
    ShowHidden,
    Sort,
    Name,
    Modified,
    Size,
    Loading,
    Search,
    SearchHint,
    Searching,
    NoSearchResults,
    ShowInEnclosingFolder,
    EditPathHint,
    NewTabMenu,
    OpenInTerminal,
    Paste,
    CopyPath,
    Copy,
    Cut,
    Undo,
    Redo,
    GetInfo,
    MoveToTrash,
    PermissionDenied,
    CannotOpenFolder,
    CopiedPath,
    SelectItemsFirst,
    ClipboardEmpty,
    SelectDeleteFirst,
    FoldersOnly,
    AppsInstallHint,
    RemovedFromFavorites,
    Stop,
    KeepBoth,
    Replace,
    ApplyToAll,
    AppMenu,
    About,
    HideApp,
    HideOthers,
    ShowAll,
    Quit,
    FileMenu,
    OpenMenu,
    CloseTab,
    EditMenu,
    SelectAll,
    ViewMenu,
    ToggleHidden,
    SortByName,
    SortByModified,
    SortBySize,
    GoMenu,
    GoToFolder,
    Settings,
    SettingsMenu,
    Theme,
    ThemeSystem,
    ThemeLight,
    ThemeDark,
    DefaultBrowser,
    DefaultBrowserHint,
    DefaultBrowserRestartHint,
    DefaultBrowserNeedsBundle,
    RestoreSession,
    RestoreSessionHint,
    General,
    Close,
}

impl Key {
    fn zh(self) -> &'static str {
        match self {
            Key::Favorites => "个人收藏",
            Key::Home => "家目录",
            Key::Desktop => "桌面",
            Key::Documents => "文稿",
            Key::Downloads => "下载",
            Key::Applications => "应用程序",
            Key::RemoveFromFavorites => "从个人收藏中移除",
            Key::OpenInNewTab => "在新标签页中打开",
            Key::Open => "打开",
            Key::Back => "后退 ⌘[",
            Key::Forward => "前进 ⌘]",
            Key::Parent => "上层文件夹 ⌘↑",
            Key::BackMenu => "后退",
            Key::ForwardMenu => "前进",
            Key::ParentMenu => "上层文件夹",
            Key::OpenTerminalHere => "在终端打开当前文件夹",
            Key::NewTab => "新建标签页 ⌘T",
            Key::HideHidden => "不显示隐藏文件 ⇧⌘.",
            Key::ShowHidden => "显示隐藏文件 ⇧⌘.",
            Key::Sort => "排序",
            Key::Name => "名称",
            Key::Modified => "修改日期",
            Key::Size => "大小",
            Key::Loading => "正在读取…",
            Key::Search => "搜索",
            Key::SearchHint => "在当前文件夹及子文件夹中搜索 ⌘F",
            Key::Searching => "正在搜索…",
            Key::NoSearchResults => "没有找到匹配的项目",
            Key::ShowInEnclosingFolder => "在文件夹中显示",
            Key::EditPathHint => "点击空白处可直接输入路径 ⌘L",
            Key::NewTabMenu => "新建标签页",
            Key::OpenInTerminal => "在终端打开",
            Key::Paste => "粘贴",
            Key::CopyPath => "复制路径",
            Key::Copy => "拷贝",
            Key::Cut => "剪切",
            Key::Undo => "撤销",
            Key::Redo => "重做",
            Key::GetInfo => "显示简介",
            Key::MoveToTrash => "移到废纸篓",
            Key::PermissionDenied => "没有权限查看此文件夹",
            Key::CannotOpenFolder => "无法打开此文件夹",
            Key::CopiedPath => "已复制路径",
            Key::SelectItemsFirst => "先选择要操作的项目",
            Key::ClipboardEmpty => "剪贴板里没有文件",
            Key::SelectDeleteFirst => "先选择要删除的项目",
            Key::FoldersOnly => "只能将文件夹加入个人收藏",
            Key::AppsInstallHint => "把应用拖到「应用程序」即可安装",
            Key::RemovedFromFavorites => "已从个人收藏移除",
            Key::Stop => "停止",
            Key::KeepBoth => "保留两者",
            Key::Replace => "替换",
            Key::ApplyToAll => "应用到全部",
            Key::AppMenu => "Looknest",
            Key::About => "关于 Looknest",
            Key::HideApp => "隐藏 Looknest",
            Key::HideOthers => "隐藏其他",
            Key::ShowAll => "全部显示",
            Key::Quit => "退出 Looknest",
            Key::FileMenu => "文件",
            Key::OpenMenu => "打开",
            Key::CloseTab => "关闭标签页",
            Key::EditMenu => "编辑",
            Key::SelectAll => "全选",
            Key::ViewMenu => "显示",
            Key::ToggleHidden => "显示/隐藏隐藏文件",
            Key::SortByName => "按名称排序",
            Key::SortByModified => "按修改日期排序",
            Key::SortBySize => "按大小排序",
            Key::GoMenu => "前往",
            Key::GoToFolder => "前往文件夹…",
            Key::General => "通用",
            Key::Close => "关闭",
            Key::Settings => "设置",
            Key::SettingsMenu => "设置…",
            Key::Theme => "主题",
            Key::ThemeSystem => "跟随系统",
            Key::ThemeLight => "浅色",
            Key::ThemeDark => "深色",
            Key::DefaultBrowser => "设为默认文件浏览器",
            Key::DefaultBrowserHint => {
                "开启后，其他应用打开所在文件夹，以及在终端用 open 打开文件夹，都会交给 Looknest。"
            }
            Key::DefaultBrowserRestartHint => "已经打开的应用需要重新启动后，才会改用 Looknest。",
            Key::DefaultBrowserNeedsBundle => "请从 Looknest 应用打开后再开启这项设置。",
            Key::RestoreSession => "启动时恢复上次打开的标签页",
            Key::RestoreSessionHint => "下次启动时重新打开上次的标签页和目录。",
        }
    }

    fn en(self) -> &'static str {
        match self {
            Key::Favorites => "Favorites",
            Key::Home => "Home",
            Key::Desktop => "Desktop",
            Key::Documents => "Documents",
            Key::Downloads => "Downloads",
            Key::Applications => "Applications",
            Key::RemoveFromFavorites => "Remove from Favorites",
            Key::OpenInNewTab => "Open in New Tab",
            Key::Open => "Open",
            Key::Back => "Back ⌘[",
            Key::Forward => "Forward ⌘]",
            Key::Parent => "Enclosing Folder ⌘↑",
            Key::BackMenu => "Back",
            Key::ForwardMenu => "Forward",
            Key::ParentMenu => "Enclosing Folder",
            Key::OpenTerminalHere => "Open Current Folder in Terminal",
            Key::NewTab => "New Tab ⌘T",
            Key::HideHidden => "Hide Hidden Files ⇧⌘.",
            Key::ShowHidden => "Show Hidden Files ⇧⌘.",
            Key::Sort => "Sort",
            Key::Name => "Name",
            Key::Modified => "Date Modified",
            Key::Size => "Size",
            Key::Loading => "Loading…",
            Key::Search => "Search",
            Key::SearchHint => "Search this folder and its subfolders ⌘F",
            Key::Searching => "Searching…",
            Key::NoSearchResults => "No matching items",
            Key::ShowInEnclosingFolder => "Show in Enclosing Folder",
            Key::EditPathHint => "Click empty space to type a path ⌘L",
            Key::NewTabMenu => "New Tab",
            Key::OpenInTerminal => "Open in Terminal",
            Key::Paste => "Paste",
            Key::CopyPath => "Copy Path",
            Key::Copy => "Copy",
            Key::Cut => "Cut",
            Key::Undo => "Undo",
            Key::Redo => "Redo",
            Key::GetInfo => "Get Info",
            Key::MoveToTrash => "Move to Trash",
            Key::PermissionDenied => "You don’t have permission to view this folder",
            Key::CannotOpenFolder => "Cannot open this folder",
            Key::CopiedPath => "Path copied",
            Key::SelectItemsFirst => "Select items first",
            Key::ClipboardEmpty => "The clipboard has no files",
            Key::SelectDeleteFirst => "Select items to delete first",
            Key::FoldersOnly => "Only folders can be added to Favorites",
            Key::AppsInstallHint => "Drag apps onto Applications to install them",
            Key::RemovedFromFavorites => "Removed from Favorites",
            Key::Stop => "Stop",
            Key::KeepBoth => "Keep Both",
            Key::Replace => "Replace",
            Key::ApplyToAll => "Apply to All",
            Key::AppMenu => "Looknest",
            Key::About => "About Looknest",
            Key::HideApp => "Hide Looknest",
            Key::HideOthers => "Hide Others",
            Key::ShowAll => "Show All",
            Key::Quit => "Quit Looknest",
            Key::FileMenu => "File",
            Key::OpenMenu => "Open",
            Key::CloseTab => "Close Tab",
            Key::EditMenu => "Edit",
            Key::SelectAll => "Select All",
            Key::ViewMenu => "View",
            Key::ToggleHidden => "Show/Hide Hidden Files",
            Key::SortByName => "Sort by Name",
            Key::SortByModified => "Sort by Date Modified",
            Key::SortBySize => "Sort by Size",
            Key::GoMenu => "Go",
            Key::GoToFolder => "Go to Folder…",
            Key::General => "General",
            Key::Close => "Close",
            Key::Settings => "Settings",
            Key::SettingsMenu => "Settings…",
            Key::Theme => "Theme",
            Key::ThemeSystem => "System",
            Key::ThemeLight => "Light",
            Key::ThemeDark => "Dark",
            Key::DefaultBrowser => "Use as Default File Browser",
            Key::DefaultBrowserHint => {
                "Other apps and the terminal open command will open folders in Looknest."
            }
            Key::DefaultBrowserRestartHint => "Restart already-open apps before they use Looknest.",
            Key::DefaultBrowserNeedsBundle => "Open Looknest as an app before turning this on.",
            Key::RestoreSession => "Restore Tabs on Launch",
            Key::RestoreSessionHint => "Reopen the tabs and folders from the last session.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_and_chinese_labels_differ() {
        set_language(Language::Zh);
        assert_eq!(t(Key::OpenInNewTab), "在新标签页中打开");
        set_language(Language::En);
        assert_eq!(t(Key::OpenInNewTab), "Open in New Tab");
        set_language(Language::Zh);
    }
}
