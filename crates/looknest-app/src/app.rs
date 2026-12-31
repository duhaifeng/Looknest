//! 应用状态和所有操作。界面、快捷键、菜单只产生 `Action`，在一帧末尾统一执行。

use crate::default_browser;
use crate::i18n;
use crate::icons::Icons;
use crate::open_events::{self, OpenRequest};
use crate::settings::{Settings, ThemeChoice};
use eframe::egui::{self, Key};
use looknest_core::{
    normalize_path, prepare_entries, resolve_open_target, CloseTabResult, SortDir, SortKey, TabId,
    TabSet,
};
#[cfg(not(test))]
use looknest_fs::load_favorites;
use looknest_fs::{
    list_dir, open_in_terminal, open_path, paste_into, place_for_path, same_place, save_favorites,
    show_finder_info, sidebar_places, trash_paths, DirEntry, DirWatcher, ListOutcome, Place,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

pub enum Action {
    Back,
    Forward,
    Parent,
    NewTab,
    /// `None` 表示当前标签。
    CloseTab(Option<TabId>),
    ActivateTab(TabId),
    Navigate(PathBuf),
    Place(String),
    EditPath,
    Sort(SortKey),
    ToggleHidden,
    Click {
        index: usize,
        command: bool,
        shift: bool,
    },
    ClearSelection,
    SelectAll,
    MoveFocus {
        delta: isize,
        extend: bool,
    },
    Open(DirEntry),
    OpenSelected,
    OpenInNewTab(PathBuf),
    OpenSelectedInNewTab,
    Terminal(PathBuf),
    TerminalSelected,
    Copy(Vec<PathBuf>),
    CopySelected,
    CopyFiles,
    CutFiles,
    PasteFiles,
    TrashSelected,
    ShowInfo,
    ShowInfoFor(Vec<PathBuf>),
    AddFavorites {
        paths: Vec<PathBuf>,
        index: Option<usize>,
    },
    MoveFavorite {
        path: PathBuf,
        index: usize,
    },
    RemoveFavorite(PathBuf),
    ToggleSettings,
    CloseSettings,
    SetTheme(ThemeChoice),
    SetDefaultBrowser(bool),
}

struct ListJob {
    tab_id: TabId,
    generation: u64,
    path: PathBuf,
}

struct ListDone {
    tab_id: TabId,
    generation: u64,
    result: Result<ListOutcome, String>,
}

#[derive(Default)]
pub struct TabView {
    path: PathBuf,
    raw: Vec<DirEntry>,
    pub visible: Vec<DirEntry>,
    generation: u64,
    pub loading: bool,
    pub error: Option<String>,
}

impl TabView {
    fn visible_paths(&self) -> Vec<PathBuf> {
        self.visible
            .iter()
            .map(|entry| entry.path.clone())
            .collect()
    }
}

pub struct LooknestApp {
    pub tabs: TabSet,
    pub views: HashMap<TabId, TabView>,
    pub places: Vec<Place>,
    pub icons: Icons,
    pub status: String,
    pub path_edit: String,
    pub path_editing: bool,
    pub focus_path: bool,
    /// 键盘移动焦点后，让列表滚到这一行。
    pub scroll_to: Option<usize>,
    /// 剪切后尚未粘贴的路径，用来让这些行变淡。
    pub cut_paths: HashSet<PathBuf>,
    #[cfg(test)]
    pub last_info_paths: Vec<PathBuf>,
    /// 侧栏整块区域，用来判断收藏项是否被拖出去。
    pub sidebar_rect: egui::Rect,
    /// 「个人收藏」可投放区域。
    pub favorites_rect: egui::Rect,
    /// 拖到收藏列表时的插入位置。
    pub favorite_drop_index: Option<usize>,
    pub sidebar_item_rects: Vec<(PathBuf, egui::Rect)>,
    #[cfg(test)]
    pub row_rects: Vec<egui::Rect>,
    job_tx: Sender<ListJob>,
    done_rx: Receiver<ListDone>,
    watcher: Option<DirWatcher>,
    ipc_rx: Option<Receiver<PathBuf>>,
    open_rx: Option<Receiver<OpenRequest>>,
    window_title: String,
    pub settings: Settings,
    pub settings_open: bool,
    /// 设置弹窗里显示的错误。
    pub settings_error: Option<String>,
    /// 打开目录后要选中的项目，等列表读完再应用。
    pending_select: HashMap<TabId, Vec<PathBuf>>,
    open_events_ready: bool,
    #[cfg(target_os = "macos")]
    menu: Option<crate::menu::NativeMenu>,
}

impl LooknestApp {
    pub fn new(
        start: PathBuf,
        ipc_rx: Option<Receiver<PathBuf>>,
        open_rx: Option<Receiver<OpenRequest>>,
        settings: Settings,
    ) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<ListJob>();
        let (done_tx, done_rx) = mpsc::channel::<ListDone>();
        thread::spawn(move || {
            while let Ok(job) = job_rx.recv() {
                let result = list_dir(&job.path).map_err(|err| err.to_string());
                let _ = done_tx.send(ListDone {
                    tab_id: job.tab_id,
                    generation: job.generation,
                    result,
                });
            }
        });

        let mut app = Self {
            tabs: TabSet::new(normalize_path(&start)),
            views: HashMap::new(),
            places: load_sidebar_places(),
            icons: Icons::default(),
            status: String::new(),
            path_edit: String::new(),
            path_editing: false,
            focus_path: false,
            scroll_to: None,
            cut_paths: HashSet::new(),
            #[cfg(test)]
            last_info_paths: Vec::new(),
            sidebar_rect: egui::Rect::NOTHING,
            favorites_rect: egui::Rect::NOTHING,
            favorite_drop_index: None,
            sidebar_item_rects: Vec::new(),
            #[cfg(test)]
            row_rects: Vec::new(),
            job_tx,
            done_rx,
            watcher: DirWatcher::new().ok(),
            ipc_rx,
            open_rx,
            window_title: String::new(),
            settings,
            settings_open: false,
            settings_error: None,
            pending_select: HashMap::new(),
            open_events_ready: false,
            #[cfg(target_os = "macos")]
            menu: None,
        };
        let id = app.tabs.active().id;
        app.reload_tab(id);
        app.sync_watcher();
        app
    }

    #[cfg(target_os = "macos")]
    pub fn install_menu(&mut self, ctx: &egui::Context) {
        match crate::menu::NativeMenu::install(ctx) {
            Ok(menu) => self.menu = Some(menu),
            Err(err) => self.status = i18n::cannot_create_menu(err),
        }
    }

    /// 文件夹的显示名：内置收藏用当前语言的名称，和 Finder 一致。
    pub fn folder_name(&self, path: &Path) -> String {
        if let Some(place) = self
            .places
            .iter()
            .find(|place| place.id != "home" && same_place(&place.path, path))
        {
            return i18n::place_label(place);
        }
        if let Some(place) = sidebar_places()
            .into_iter()
            .find(|place| place.id != "home" && same_place(&place.path, path))
        {
            return i18n::place_label(&place);
        }
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Macintosh HD".to_string())
    }

    fn reload_tab(&mut self, id: TabId) {
        let Some(tab) = self.tabs.get(id) else {
            return;
        };
        let path = tab.path().to_path_buf();
        let view = self.views.entry(id).or_default();
        if view.path != path {
            view.path = path.clone();
            view.raw.clear();
            view.visible.clear();
            view.error = None;
        }
        view.generation = view.generation.wrapping_add(1);
        view.loading = true;
        let _ = self.job_tx.send(ListJob {
            tab_id: id,
            generation: view.generation,
            path,
        });
    }

    /// 当前标签换了目录之后调用。
    fn entered_directory(&mut self) {
        let id = self.tabs.active().id;
        self.tabs.active_mut().selection.clear();
        self.path_editing = false;
        self.status.clear();
        self.reload_tab(id);
        self.sync_watcher();
    }

    fn apply_listing(&mut self, done: ListDone) {
        let Some(tab) = self.tabs.get(done.tab_id) else {
            self.views.remove(&done.tab_id);
            return;
        };
        let (show_hidden, key, dir) = (tab.show_hidden, tab.sort_key, tab.sort_dir);
        let is_active = done.tab_id == self.tabs.active().id;
        let view = self.views.entry(done.tab_id).or_default();
        if view.generation != done.generation {
            return;
        }
        view.loading = false;
        match done.result {
            Ok(outcome) => {
                view.raw = outcome.entries;
                view.visible = prepare_entries(&view.raw, show_hidden, key, dir);
                view.error = None;
                if is_active && outcome.skipped > 0 {
                    self.status = i18n::skipped_unreadable(outcome.skipped);
                }
            }
            Err(err) => {
                view.raw.clear();
                view.visible.clear();
                view.error = Some(i18n::localize_error(&err));
            }
        }
        let pending = self.pending_select.remove(&done.tab_id);
        if let Some(select) = pending.as_ref() {
            if select.iter().any(|path| hidden_name(path)) {
                if let Some(tab) = self.tabs.get_mut(done.tab_id) {
                    tab.show_hidden = true;
                }
                let tab = self.tabs.get(done.tab_id);
                if let (Some(tab), Some(view)) = (tab, self.views.get_mut(&done.tab_id)) {
                    view.visible =
                        prepare_entries(&view.raw, tab.show_hidden, tab.sort_key, tab.sort_dir);
                }
            }
        }
        let paths = self
            .views
            .get(&done.tab_id)
            .map(TabView::visible_paths)
            .unwrap_or_default();
        if let Some(tab) = self.tabs.get_mut(done.tab_id) {
            if let Some(select) = pending {
                let wanted: Vec<PathBuf> = select
                    .iter()
                    .map(|path| looknest_core::normalize_path(path))
                    .collect();
                tab.selection.select_only(&wanted, &paths);
                if is_active {
                    self.scroll_to = tab.selection.focus_index();
                }
            } else {
                tab.selection.retain_existing(&paths);
            }
        }
    }

    fn refresh_visible(&mut self) {
        let tab = self.tabs.active_mut();
        let view = self.views.entry(tab.id).or_default();
        view.visible = prepare_entries(&view.raw, tab.show_hidden, tab.sort_key, tab.sort_dir);
        tab.selection.retain_existing(&view.visible_paths());
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        while let Ok(done) = self.done_rx.try_recv() {
            self.apply_listing(done);
        }

        let incoming: Vec<PathBuf> = self
            .ipc_rx
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for path in incoming {
            self.open_from_cli(path);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        if !self.open_events_ready {
            open_events::reinstall();
            self.open_events_ready = true;
        }
        let requests: Vec<OpenRequest> = self
            .open_rx
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for request in requests {
            match request {
                OpenRequest::Open(paths) | OpenRequest::Reveal(paths) => {
                    self.reveal_paths(&paths);
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        let Some(watcher) = &mut self.watcher else {
            return;
        };
        let changed = watcher.poll_changed();
        if watcher.has_pending() {
            ctx.request_repaint_after(std::time::Duration::from_millis(180));
        }
        let ids: Vec<TabId> = self
            .tabs
            .tabs()
            .iter()
            .filter(|tab| changed.iter().any(|path| path == tab.path()))
            .map(|tab| tab.id)
            .collect();
        for id in ids {
            self.reload_tab(id);
        }
    }

    fn sync_watcher(&mut self) {
        let paths: Vec<PathBuf> = self
            .tabs
            .tabs()
            .iter()
            .map(|tab| tab.path().to_path_buf())
            .collect();
        if let Some(watcher) = &mut self.watcher {
            if let Err(err) = watcher.set_paths(&paths) {
                self.status = i18n::localize_error(&err.to_string());
            }
        }
    }

    fn open_from_cli(&mut self, path: PathBuf) {
        self.reveal_paths(&[path]);
    }

    fn reveal_paths(&mut self, paths: &[PathBuf]) {
        let groups = open_events::group_reveal(paths);
        if groups.is_empty() {
            return;
        }
        for (folder, select) in groups {
            match resolve_open_target(&folder) {
                Ok(target) => {
                    self.tabs.open_path_in_new_tab_or_focus(target);
                    let id = self.tabs.active().id;
                    self.path_editing = false;
                    if !select.is_empty() {
                        self.pending_select.insert(id, select);
                    }
                    self.reload_tab(id);
                }
                Err(err) => self.status = i18n::localize_error(&err),
            }
        }
        self.sync_watcher();
    }

    /// 当前选中项；什么都没选时是当前目录。
    fn selected_or_current(&self) -> Vec<PathBuf> {
        let tab = self.tabs.active();
        if tab.selection.is_empty() {
            vec![tab.path().to_path_buf()]
        } else {
            tab.selection.selected_paths()
        }
    }

    fn open_entry(&mut self, entry: &DirEntry) {
        if entry.is_dir() {
            if self.tabs.active_mut().history.navigate(entry.path.clone()) {
                self.entered_directory();
            }
        } else if let Err(err) = open_path(&entry.path) {
            self.status = i18n::localize_error(&err.to_string());
        }
    }

    fn open_selected(&mut self) {
        let tab = self.tabs.active();
        let entries: Vec<DirEntry> = self
            .views
            .get(&tab.id)
            .map(|view| {
                view.visible
                    .iter()
                    .filter(|entry| tab.selection.is_selected(&entry.path))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if let [entry] = entries.as_slice() {
            self.open_entry(entry);
            return;
        }
        for entry in entries.iter().filter(|entry| !entry.is_dir()) {
            if let Err(err) = open_path(&entry.path) {
                self.status = i18n::localize_error(&err.to_string());
            }
        }
    }

    fn terminal(&mut self, path: &Path) {
        if let Err(err) = open_in_terminal(path) {
            self.status = i18n::localize_error(&err.to_string());
        }
    }

    fn copy(&mut self, ctx: &egui::Context, paths: &[PathBuf]) {
        let text: Vec<String> = paths
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        ctx.copy_text(text.join("\n"));
        self.status = i18n::t(i18n::Key::CopiedPath).to_string();
    }

    fn selected_files(&self) -> Vec<PathBuf> {
        self.tabs.active().selection.selected_paths()
    }

    fn put_files(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>, cut: bool) {
        if paths.is_empty() {
            self.status = i18n::t(i18n::Key::SelectItemsFirst).to_string();
            return;
        }
        crate::clipboard::write_files(&paths, cut);
        #[cfg(not(target_os = "macos"))]
        {
            let text = paths
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            ctx.copy_text(text);
        }
        #[cfg(target_os = "macos")]
        let _ = ctx;
        self.cut_paths = if cut {
            paths.iter().cloned().collect()
        } else {
            HashSet::new()
        };
        self.status = if cut {
            i18n::cut_count(paths.len())
        } else {
            i18n::copied_count(paths.len())
        };
    }

    fn paste_files(&mut self) {
        let Some((paths, cut)) = crate::clipboard::read_files() else {
            self.status = i18n::t(i18n::Key::ClipboardEmpty).to_string();
            return;
        };
        let dest = self.tabs.active().path().to_path_buf();
        match paste_into(&dest, &paths, cut) {
            Ok(pasted) => {
                if cut {
                    self.cut_paths.clear();
                }
                self.status = i18n::pasted_count(pasted.len());
                let id = self.tabs.active().id;
                self.reload_tab(id);
            }
            Err(err) => self.status = i18n::localize_error(&err.to_string()),
        }
    }

    fn trash_selected(&mut self) {
        let paths = self.selected_files();
        if paths.is_empty() {
            self.status = i18n::t(i18n::Key::SelectDeleteFirst).to_string();
            return;
        }
        match trash_paths(&paths) {
            Ok(()) => {
                self.cut_paths.retain(|path| !paths.contains(path));
                self.tabs.active_mut().selection.clear();
                self.status = i18n::trashed_count(paths.len());
                let id = self.tabs.active().id;
                self.reload_tab(id);
            }
            Err(err) => self.status = i18n::localize_error(&err.to_string()),
        }
    }

    pub fn apply(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Back => {
                if self.tabs.active_mut().history.go_back().is_some() {
                    self.entered_directory();
                }
            }
            Action::Forward => {
                if self.tabs.active_mut().history.go_forward().is_some() {
                    self.entered_directory();
                }
            }
            Action::Parent => {
                if self.tabs.active_mut().history.go_parent().is_some() {
                    self.entered_directory();
                }
            }
            Action::NewTab => {
                let path = self.tabs.active().path().to_path_buf();
                let id = self.tabs.new_tab(path);
                self.path_editing = false;
                self.reload_tab(id);
                self.sync_watcher();
            }
            Action::CloseTab(id) => {
                let result = match id {
                    Some(id) => self.tabs.close(id),
                    None => self.tabs.close_active(),
                };
                match result {
                    CloseTabResult::CloseWindow => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    CloseTabResult::Closed(closed) => {
                        self.views.remove(&closed);
                        self.path_editing = false;
                        self.sync_watcher();
                    }
                }
            }
            Action::ActivateTab(id) => {
                self.tabs.activate(id);
                self.path_editing = false;
                self.status.clear();
            }
            Action::Navigate(path) => match resolve_open_target(&path) {
                Ok(target) => {
                    self.tabs.open_or_focus(target);
                    let id = self.tabs.active().id;
                    self.path_editing = false;
                    self.status.clear();
                    self.reload_tab(id);
                    self.sync_watcher();
                }
                Err(err) => self.status = i18n::localize_error(&err),
            },
            Action::Place(name) => {
                // 从侧栏拿掉后，前往菜单仍能打开内置目录。
                let path = self
                    .places
                    .iter()
                    .find(|place| place.id == name)
                    .map(|place| place.path.clone())
                    .or_else(|| {
                        sidebar_places()
                            .into_iter()
                            .find(|place| place.id == name)
                            .map(|place| place.path)
                    });
                if let Some(path) = path {
                    self.apply(ctx, Action::Navigate(path));
                }
            }
            Action::EditPath => {
                self.path_edit = self.tabs.active().path().display().to_string();
                self.path_editing = true;
                self.focus_path = true;
            }
            Action::Sort(key) => {
                let tab = self.tabs.active_mut();
                if tab.sort_key == key {
                    tab.sort_dir = tab.sort_dir.toggle();
                } else {
                    tab.sort_key = key;
                    tab.sort_dir = SortDir::Asc;
                }
                self.refresh_visible();
            }
            Action::ToggleHidden => {
                let tab = self.tabs.active_mut();
                tab.show_hidden = !tab.show_hidden;
                self.refresh_visible();
            }
            Action::Click {
                index,
                command,
                shift,
            } => {
                let tab = self.tabs.active_mut();
                let Some(view) = self.views.get(&tab.id) else {
                    return;
                };
                let paths = view.visible_paths();
                if let Some(path) = paths.get(index) {
                    tab.selection.click(index, path, command, shift, &paths);
                }
            }
            Action::ClearSelection => self.tabs.active_mut().selection.clear(),
            Action::SelectAll => {
                let tab = self.tabs.active_mut();
                if let Some(view) = self.views.get(&tab.id) {
                    tab.selection.select_all(&view.visible_paths());
                }
            }
            Action::MoveFocus { delta, extend } => {
                let tab = self.tabs.active_mut();
                if let Some(view) = self.views.get(&tab.id) {
                    let paths = view.visible_paths();
                    if tab.selection.is_empty() && !paths.is_empty() {
                        tab.selection.click(0, &paths[0], false, false, &paths);
                    } else {
                        tab.selection.move_focus(delta, &paths, extend);
                    }
                    self.scroll_to = tab.selection.focus_index();
                }
            }
            Action::Open(entry) => self.open_entry(&entry),
            Action::OpenSelected => self.open_selected(),
            Action::OpenInNewTab(path) => self.open_in_new_tab(&path),
            Action::OpenSelectedInNewTab => self.open_selected_in_new_tab(),
            Action::Terminal(path) => self.terminal(&path),
            Action::TerminalSelected => {
                if let Some(path) = self.selected_or_current().first() {
                    self.terminal(&path.clone());
                }
            }
            Action::Copy(paths) => self.copy(ctx, &paths),
            Action::CopySelected => {
                let paths = self.selected_or_current();
                self.copy(ctx, &paths);
            }
            Action::CopyFiles => {
                let paths = self.selected_files();
                self.put_files(ctx, paths, false);
            }
            Action::CutFiles => {
                let paths = self.selected_files();
                self.put_files(ctx, paths, true);
            }
            Action::PasteFiles => self.paste_files(),
            Action::TrashSelected => self.trash_selected(),
            Action::ShowInfo => {
                let paths = self.selected_or_current();
                self.show_info(&paths);
            }
            Action::ShowInfoFor(paths) => self.show_info(&paths),
            Action::AddFavorites { paths, index } => self.add_favorites(paths, index),
            Action::MoveFavorite { path, index } => self.move_favorite(&path, index),
            Action::RemoveFavorite(path) => self.remove_favorite(&path),
            Action::ToggleSettings => {
                self.settings_open = !self.settings_open;
                if self.settings_open {
                    self.settings.default_browser = default_browser::is_enabled();
                }
            }
            Action::CloseSettings => {
                self.settings_open = false;
                self.settings_error = None;
            }
            Action::SetTheme(theme) => {
                self.settings.theme = theme;
                theme.apply(ctx);
                self.persist_settings();
            }
            Action::SetDefaultBrowser(enable) => self.set_default_browser(enable),
        }
    }

    fn set_default_browser(&mut self, enable: bool) {
        self.settings_error = None;
        if enable && default_browser::needs_app_bundle() {
            self.settings.default_browser = false;
            self.settings_error = Some(i18n::t(i18n::Key::DefaultBrowserNeedsBundle).to_string());
            return;
        }
        match default_browser::set_enabled(enable, self.settings.previous_folder_handler.as_deref())
        {
            Ok(previous) => {
                self.settings.default_browser = enable;
                if enable {
                    if previous.is_some() {
                        self.settings.previous_folder_handler = previous;
                    }
                } else {
                    self.settings.previous_folder_handler = None;
                }
                self.persist_settings();
            }
            Err(err) if err == "bundle" => {
                self.settings.default_browser = false;
                self.settings_error = Some(i18n::t(i18n::Key::DefaultBrowserNeedsBundle).to_string());
            }
            Err(err) => {
                self.settings.default_browser = default_browser::is_enabled();
                self.settings_error = Some(i18n::cannot_set_default_browser(err));
            }
        }
    }

    fn persist_settings(&mut self) {
        #[cfg(not(test))]
        if let Err(err) = self.settings.save() {
            self.settings_error = Some(i18n::cannot_save_settings(err));
        }
        #[cfg(test)]
        let _ = Settings::save;
    }

    fn open_in_new_tab(&mut self, path: &Path) {
        match resolve_open_target(path) {
            Ok(target) => {
                self.tabs.open_path_in_new_tab_or_focus(target);
                let id = self.tabs.active().id;
                self.path_editing = false;
                self.status.clear();
                self.reload_tab(id);
                self.sync_watcher();
            }
            Err(err) => self.status = i18n::localize_error(&err),
        }
    }

    fn open_selected_in_new_tab(&mut self) {
        let tab = self.tabs.active();
        let folders: Vec<PathBuf> = self
            .views
            .get(&tab.id)
            .map(|view| {
                view.visible
                    .iter()
                    .filter(|entry| entry.is_dir() && tab.selection.is_selected(&entry.path))
                    .map(|entry| entry.path.clone())
                    .collect()
            })
            .unwrap_or_default();
        if folders.is_empty() {
            let path = self.tabs.active().path().to_path_buf();
            self.open_in_new_tab(&path);
            return;
        }
        for path in folders {
            self.open_in_new_tab(&path);
        }
    }

    fn add_favorites(&mut self, paths: Vec<PathBuf>, index: Option<usize>) {
        let mut added = 0;
        let mut skipped_files = 0;
        let mut insert_at = index.unwrap_or(self.places.len()).min(self.places.len());
        for path in paths {
            let path = normalize_path(&path);
            if !path.is_dir() {
                skipped_files += 1;
                continue;
            }
            if let Some(existing) = self
                .places
                .iter()
                .position(|place| same_place(&place.path, &path))
            {
                self.move_favorite_at(existing, insert_at);
                insert_at = (insert_at + 1).min(self.places.len());
                continue;
            }
            self.places.insert(insert_at, place_for_path(path));
            insert_at += 1;
            added += 1;
        }
        if added > 0 {
            self.persist_places();
            self.status = i18n::added_favorites(added);
        } else if skipped_files > 0 {
            self.status = i18n::t(i18n::Key::FoldersOnly).to_string();
        } else if index.is_some() {
            self.persist_places();
        }
    }

    fn move_favorite(&mut self, path: &Path, index: usize) {
        let Some(from) = self
            .places
            .iter()
            .position(|place| same_place(&place.path, path))
        else {
            return;
        };
        if self.move_favorite_at(from, index) {
            self.persist_places();
        }
    }

    fn move_favorite_at(&mut self, from: usize, index: usize) -> bool {
        if from >= self.places.len() {
            return false;
        }
        let mut to = index.min(self.places.len());
        if from < to {
            to -= 1;
        }
        if from == to {
            return false;
        }
        let place = self.places.remove(from);
        self.places.insert(to.min(self.places.len()), place);
        true
    }

    fn remove_favorite(&mut self, path: &Path) {
        let before = self.places.len();
        self.places.retain(|place| !same_place(&place.path, path));
        if self.places.len() != before {
            self.persist_places();
            self.status = i18n::t(i18n::Key::RemovedFromFavorites).to_string();
        }
    }

    fn show_info(&mut self, paths: &[PathBuf]) {
        if paths.is_empty() {
            self.status = i18n::t(i18n::Key::SelectItemsFirst).to_string();
            return;
        }
        #[cfg(test)]
        {
            self.last_info_paths = paths.to_vec();
        }
        #[cfg(not(test))]
        if let Err(err) = show_finder_info(paths) {
            self.status = i18n::localize_error(&err.to_string());
        }
        #[cfg(test)]
        let _ = show_finder_info;
    }

    fn persist_places(&mut self) {
        #[cfg(not(test))]
        if let Err(err) = save_favorites(&self.places) {
            self.status = i18n::cannot_save_favorites(err);
        }
        #[cfg(test)]
        let _ = save_favorites;
    }

    /// 路径输入框打开时，编辑菜单的快捷键要交给输入框，而不是操作文件。
    fn text_edit_event(&self, ctx: &egui::Context, action: &Action) -> bool {
        if !self.path_editing {
            return false;
        }
        let event = match action {
            Action::CopyFiles | Action::CopySelected | Action::Copy(_) => Some(egui::Event::Copy),
            Action::CutFiles => Some(egui::Event::Cut),
            Action::PasteFiles => crate::clipboard::read_text().map(egui::Event::Paste),
            Action::SelectAll => Some(egui::Event::Key {
                key: Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }),
            _ => None,
        };
        if let Some(event) = event {
            ctx.input_mut(|input| input.events.push(event));
            true
        } else {
            false
        }
    }

    fn keyboard_actions(&self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if self.path_editing {
            return;
        }
        ctx.input(|input| {
            let command = input.modifiers.command;
            let shift = input.modifiers.shift;
            if command && input.key_pressed(Key::Comma) && cfg!(not(target_os = "macos")) {
                actions.push(Action::ToggleSettings);
            }
            if input.key_pressed(Key::Escape) && self.settings_open {
                actions.push(Action::CloseSettings);
            }
            if self.settings_open {
                return;
            }
            if command && input.key_pressed(Key::A) {
                actions.push(Action::SelectAll);
            }
            if input.key_pressed(Key::Enter) {
                actions.push(Action::OpenSelected);
            }
            if !command && input.key_pressed(Key::ArrowDown) {
                actions.push(Action::MoveFocus {
                    delta: 1,
                    extend: shift,
                });
            }
            if !command && input.key_pressed(Key::ArrowUp) {
                actions.push(Action::MoveFocus {
                    delta: -1,
                    extend: shift,
                });
            }
            if command && input.key_pressed(Key::ArrowDown) {
                actions.push(Action::OpenSelected);
            }
            for event in &input.events {
                match event {
                    egui::Event::Copy => actions.push(Action::CopyFiles),
                    egui::Event::Cut => actions.push(Action::CutFiles),
                    egui::Event::Paste(_) => actions.push(Action::PasteFiles),
                    _ => {}
                }
            }
            // ⌘⌫ 在 macOS 上由菜单处理。单独的删除键也移到废纸篓。
            if input.key_pressed(Key::Backspace) || input.key_pressed(Key::Delete) {
                if !command || cfg!(not(target_os = "macos")) {
                    actions.push(Action::TrashSelected);
                }
            }
            // macOS 上这些快捷键由原生菜单处理。
            if cfg!(not(target_os = "macos")) && command {
                for (key, action) in [
                    (Key::T, Action::NewTab),
                    (Key::W, Action::CloseTab(None)),
                    (Key::L, Action::EditPath),
                    (Key::I, Action::ShowInfo),
                    (Key::OpenBracket, Action::Back),
                    (Key::CloseBracket, Action::Forward),
                    (Key::ArrowUp, Action::Parent),
                    (Key::X, Action::CutFiles),
                    (Key::C, Action::CopyFiles),
                    (Key::V, Action::PasteFiles),
                ] {
                    if input.key_pressed(key) {
                        actions.push(action);
                    }
                }
            }
        });
    }

    pub fn frame(&mut self, ctx: &egui::Context) {
        self.settings.theme.apply(ctx);
        self.poll_background(ctx);

        let mut actions = Vec::new();
        #[cfg(target_os = "macos")]
        if let Some(menu) = &self.menu {
            for action in menu.actions() {
                if self.settings_open && !matches!(action, Action::ToggleSettings) {
                    continue;
                }
                if !self.text_edit_event(ctx, &action) {
                    actions.push(action);
                }
            }
        }
        self.keyboard_actions(ctx, &mut actions);
        self.draw(ctx, &mut actions);

        if !actions.is_empty() {
            ctx.request_repaint();
        }
        for action in actions {
            self.apply(ctx, action);
        }

        // 只在变化时发送：每帧发送会让界面一直重绘。
        let title = self.folder_name(self.tabs.active().path());
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }
}

fn load_sidebar_places() -> Vec<Place> {
    #[cfg(test)]
    {
        sidebar_places()
    }
    #[cfg(not(test))]
    {
        load_favorites()
    }
}

impl eframe::App for LooknestApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame(ctx);
        // 目录监视和二次启动的消息靠定时唤醒处理。
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n;
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
    use std::fs;

    struct Harness {
        ctx: egui::Context,
        app: LooknestApp,
        time: f64,
        root: PathBuf,
        _dir: tempfile::TempDir,
    }

    impl Harness {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            fs::create_dir(dir.path().join("folder")).unwrap();
            for name in ["a.txt", "b.txt", "c.txt"] {
                fs::write(dir.path().join(name), name).unwrap();
            }
            let root = normalize_path(dir.path());
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut harness = Self {
                ctx,
                app: LooknestApp::new(root.clone(), None, None, Settings::default()),
                time: 0.0,
                root,
                _dir: dir,
            };
            harness.settle();
            harness
        }

        fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
            self.time += 0.02;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 640.0))),
                time: Some(self.time),
                focused: true,
                modifiers,
                events,
                ..Default::default()
            };
            let app = &mut self.app;
            let _ = self.ctx.run(input, |ctx| app.frame(ctx));
        }

        fn settle(&mut self) {
            for _ in 0..200 {
                self.frame(Vec::new(), Modifiers::NONE);
                if !self.app.views.values().any(|view| view.loading) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            self.frame(Vec::new(), Modifiers::NONE);
            // 让上一次点击不会和下一次并成双击。
            self.time += 1.0;
        }

        fn press(&mut self, pos: Pos2, button: PointerButton, modifiers: Modifiers) {
            self.frame(vec![Event::PointerMoved(pos)], modifiers);
            for pressed in [true, false] {
                self.frame(
                    vec![Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        modifiers,
                    }],
                    modifiers,
                );
            }
        }

        fn click_row(&mut self, index: usize, modifiers: Modifiers) {
            let pos = self.app.row_rects[index].center();
            self.press(pos, PointerButton::Primary, modifiers);
            self.settle();
        }

        fn selected(&self) -> Vec<String> {
            let mut names: Vec<String> = self
                .app
                .tabs
                .active()
                .selection
                .selected_paths()
                .iter()
                .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    #[test]
    fn click_command_click_and_shift_click_select_rows() {
        let mut ui = Harness::new();
        ui.click_row(1, Modifiers::NONE);
        assert_eq!(ui.selected(), ["a.txt"]);
        ui.click_row(3, Modifiers::COMMAND);
        assert_eq!(ui.selected(), ["a.txt", "c.txt"]);
        ui.click_row(1, Modifiers::NONE);
        ui.click_row(3, Modifiers::SHIFT);
        assert_eq!(ui.selected(), ["a.txt", "b.txt", "c.txt"]);
    }

    #[test]
    fn clicking_empty_space_clears_selection() {
        let mut ui = Harness::new();
        ui.click_row(1, Modifiers::NONE);
        let below = ui.app.row_rects[3].center() + egui::vec2(0.0, 120.0);
        ui.press(below, PointerButton::Primary, Modifiers::NONE);
        ui.settle();
        assert!(ui.selected().is_empty());
    }

    #[test]
    fn right_click_selects_the_row() {
        let mut ui = Harness::new();
        let pos = ui.app.row_rects[2].center();
        ui.press(pos, PointerButton::Secondary, Modifiers::NONE);
        ui.settle();
        assert_eq!(ui.selected(), ["b.txt"]);
    }

    #[test]
    fn double_click_enters_folder_and_back_returns() {
        let mut ui = Harness::new();
        let pos = ui.app.row_rects[0].center();
        ui.press(pos, PointerButton::Primary, Modifiers::NONE);
        ui.press(pos, PointerButton::Primary, Modifiers::NONE);
        ui.settle();
        assert_eq!(ui.app.tabs.active().path(), ui.root.join("folder"));
        ui.app.apply(&ui.ctx.clone(), Action::Back);
        ui.settle();
        assert_eq!(ui.app.tabs.active().path(), ui.root);
    }

    #[test]
    fn closing_a_background_tab_keeps_the_current_one() {
        let mut ui = Harness::new();
        let ctx = ui.ctx.clone();
        let first = ui.app.tabs.active().id;
        ui.app.apply(&ctx, Action::NewTab);
        ui.app.apply(&ctx, Action::NewTab);
        let current = ui.app.tabs.active().id;
        ui.app.apply(&ctx, Action::CloseTab(Some(first)));
        ui.settle();
        assert_eq!(ui.app.tabs.active().id, current);
        assert_eq!(ui.app.tabs.tabs().len(), 2);
    }

    #[test]
    fn separated_tabs_support_switching_and_closing() {
        let mut ui = Harness::new();
        let ctx = ui.ctx.clone();
        let first = ui.app.tabs.active().id;
        ui.app.apply(&ctx, Action::NewTab);
        let second = ui.app.tabs.active().id;
        ui.app.apply(&ctx, Action::NewTab);
        ui.settle();
        let tab = |id: TabId| {
            ctx.read_response(egui::Id::new(("tab", id.0)))
                .unwrap()
                .rect
        };
        assert!(tab(first).right() < tab(second).left());
        ui.press(tab(first).center(), PointerButton::Primary, Modifiers::NONE);
        assert_eq!(ui.app.tabs.active().id, first);

        ui.frame(
            vec![Event::PointerMoved(tab(second).center())],
            Modifiers::NONE,
        );
        let close = ctx
            .read_response(egui::Id::new(("tab-close", second.0)))
            .unwrap();
        ui.press(close.rect.center(), PointerButton::Primary, Modifiers::NONE);
        assert!(ui.app.tabs.get(second).is_none());
        assert_eq!(ui.app.tabs.active().id, first);
        ui.settle();
        ui.press(tab(first).center(), PointerButton::Middle, Modifiers::NONE);
        assert_eq!(ui.app.tabs.tabs().len(), 1);
    }

    #[test]
    fn overflowing_tabs_reveal_the_active_tab() {
        let mut ui = Harness::new();
        let ctx = ui.ctx.clone();
        let first = ui.app.tabs.active().id;
        for _ in 0..10 {
            ui.app.apply(&ctx, Action::NewTab);
        }
        for id in [ui.app.tabs.active().id, first] {
            ui.app.apply(&ctx, Action::ActivateTab(id));
            ui.settle();
            // 让水平滚动动画走完。
            ui.frame(Vec::new(), Modifiers::NONE);
            ui.frame(Vec::new(), Modifiers::NONE);
            let tab = ctx.read_response(egui::Id::new(("tab", id.0))).unwrap();
            assert!(tab.rect.width() >= 100.0);
            assert!(tab.interact_rect.contains_rect(tab.rect));
        }
    }

    impl Harness {
        fn drag(&mut self, from: Pos2, to: Pos2) {
            self.frame(vec![Event::PointerMoved(from)], Modifiers::NONE);
            self.frame(
                vec![Event::PointerButton {
                    pos: from,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                }],
                Modifiers::NONE,
            );
            let mid = from + (to - from) * 0.5;
            self.frame(vec![Event::PointerMoved(mid)], Modifiers::NONE);
            self.frame(vec![Event::PointerMoved(to)], Modifiers::NONE);
            self.frame(
                vec![Event::PointerButton {
                    pos: to,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                }],
                Modifiers::NONE,
            );
            self.settle();
        }

        fn sidebar_item(&self, path: &Path) -> Rect {
            self.app
                .sidebar_item_rects
                .iter()
                .find(|(item, _)| item == path)
                .map(|(_, rect)| *rect)
                .unwrap()
        }
    }

    #[test]
    fn dragging_a_folder_into_favorites_adds_it() {
        let mut ui = Harness::new();
        let folder = ui.root.join("folder");
        let from = ui.app.row_rects[0].center();
        let to = ui.app.favorites_rect.center();
        ui.drag(from, to);
        assert!(ui
            .app
            .places
            .iter()
            .any(|place| same_place(&place.path, &folder)));
    }

    #[test]
    fn dragging_a_favorite_out_of_the_sidebar_removes_it() {
        let mut ui = Harness::new();
        let folder = ui.root.join("folder");
        ui.app.apply(
            &ui.ctx.clone(),
            Action::AddFavorites {
                paths: vec![folder.clone()],
                index: None,
            },
        );
        ui.settle();
        let from = ui.sidebar_item(&folder).center();
        let to = ui.app.row_rects[1].center();
        ui.drag(from, to);
        assert!(!ui
            .app
            .places
            .iter()
            .any(|place| same_place(&place.path, &folder)));
    }

    #[test]
    fn files_are_not_added_to_favorites() {
        let mut ui = Harness::new();
        let before = ui.app.places.len();
        ui.app.apply(
            &ui.ctx.clone(),
            Action::AddFavorites {
                paths: vec![ui.root.join("a.txt")],
                index: None,
            },
        );
        assert_eq!(ui.app.places.len(), before);
        assert_eq!(ui.app.status, i18n::t(i18n::Key::FoldersOnly));
    }

    #[test]
    fn dragging_a_favorite_reorders_to_the_drop_slot() {
        let mut ui = Harness::new();
        let home = ui.app.places[0].path.clone();
        let downloads = ui.app.places[3].path.clone();
        let from = ui.sidebar_item(&downloads).center();
        let to = ui.sidebar_item(&home).center() - egui::vec2(0.0, 10.0);
        ui.drag(from, to);
        assert!(same_place(&ui.app.places[0].path, &downloads));
    }

    #[test]
    fn open_in_new_tab_opens_the_selected_folder() {
        let mut ui = Harness::new();
        ui.click_row(0, Modifiers::NONE);
        ui.app.apply(&ui.ctx.clone(), Action::OpenSelectedInNewTab);
        ui.settle();
        assert_eq!(ui.app.tabs.tabs().len(), 2);
        assert_eq!(ui.app.tabs.active().path(), ui.root.join("folder"));
    }

    #[test]
    fn show_info_uses_the_selection_or_current_folder() {
        let mut ui = Harness::new();
        ui.app.apply(&ui.ctx.clone(), Action::ShowInfo);
        assert_eq!(ui.app.last_info_paths, vec![ui.root.clone()]);

        ui.click_row(1, Modifiers::NONE);
        ui.app.apply(&ui.ctx.clone(), Action::ShowInfo);
        assert_eq!(ui.app.last_info_paths, vec![ui.root.join("a.txt")]);
    }

    #[test]
    fn revealing_a_file_opens_its_folder_and_selects_it() {
        let mut ui = Harness::new();
        ui.app.reveal_paths(&[ui.root.join("b.txt")]);
        ui.settle();
        assert_eq!(ui.app.tabs.active().path(), ui.root);
        assert_eq!(ui.selected(), ["b.txt"]);
    }

    #[test]
    fn settings_dialog_picks_a_theme_blocks_the_list_and_closes() {
        let mut ui = Harness::new();
        let ctx = ui.ctx.clone();
        ui.app.apply(&ctx, Action::ToggleSettings);
        // 弹窗第一帧只量尺寸，下一帧才居中。
        ui.settle();
        ui.settle();
        let tile = ctx
            .read_response(egui::Id::new(("theme-tile", "light")))
            .unwrap()
            .rect;
        ui.press(tile.center(), PointerButton::Primary, Modifiers::NONE);
        ui.settle();
        assert_eq!(ui.app.settings.theme, ThemeChoice::Light);
        assert!(ui.app.settings_open);

        // 点遮罩只关闭弹窗，不会点到下面的文件。
        let row = ui.app.row_rects[1];
        ui.press(
            Pos2::new(row.left() + 5.0, row.center().y),
            PointerButton::Primary,
            Modifiers::NONE,
        );
        ui.settle();
        assert!(!ui.app.settings_open);
        assert!(ui.selected().is_empty());
    }
}

fn hidden_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.'))
}
