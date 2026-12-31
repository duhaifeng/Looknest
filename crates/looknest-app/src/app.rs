//! 应用状态和所有操作。界面、快捷键、菜单只产生 `Action`，在一帧末尾统一执行。

use crate::icons::Icons;
use eframe::egui::{self, Key};
use looknest_core::{
    normalize_path, prepare_entries, resolve_open_target, CloseTabResult, SortDir, SortKey, TabId,
    TabSet,
};
use looknest_fs::{
    list_dir, open_in_terminal, open_path, sidebar_places, DirEntry, DirWatcher, ListOutcome, Place,
};
use std::collections::HashMap;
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
    Terminal(PathBuf),
    TerminalSelected,
    Copy(Vec<PathBuf>),
    CopySelected,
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
        self.visible.iter().map(|entry| entry.path.clone()).collect()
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
    #[cfg(test)]
    pub row_rects: Vec<egui::Rect>,
    job_tx: Sender<ListJob>,
    done_rx: Receiver<ListDone>,
    watcher: Option<DirWatcher>,
    ipc_rx: Option<Receiver<PathBuf>>,
    window_title: String,
    #[cfg(target_os = "macos")]
    menu: Option<crate::menu::NativeMenu>,
}

impl LooknestApp {
    pub fn new(start: PathBuf, ipc_rx: Option<Receiver<PathBuf>>) -> Self {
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
            places: sidebar_places(),
            icons: Icons::default(),
            status: String::new(),
            path_edit: String::new(),
            path_editing: false,
            focus_path: false,
            scroll_to: None,
            #[cfg(test)]
            row_rects: Vec::new(),
            job_tx,
            done_rx,
            watcher: DirWatcher::new().ok(),
            ipc_rx,
            window_title: String::new(),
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
            Err(err) => self.status = format!("无法创建菜单: {err}"),
        }
    }

    /// 文件夹的显示名：收藏里的目录用中文名，和 Finder 一致。
    pub fn folder_name(&self, path: &Path) -> String {
        if let Some(place) = self
            .places
            .iter()
            .find(|place| place.id != "home" && place.path == path)
        {
            return place.label.to_string();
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
                    self.status = format!("已跳过 {} 个无法读取的项目", outcome.skipped);
                }
            }
            Err(err) => {
                view.raw.clear();
                view.visible.clear();
                view.error = Some(err);
            }
        }
        let paths = view.visible_paths();
        if let Some(tab) = self.tabs.get_mut(done.tab_id) {
            tab.selection.retain_existing(&paths);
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
                self.status = err.to_string();
            }
        }
    }

    fn open_from_cli(&mut self, path: PathBuf) {
        match resolve_open_target(&path) {
            Ok(target) => {
                self.tabs.open_path_in_new_tab_or_focus(target);
                let id = self.tabs.active().id;
                self.path_editing = false;
                self.reload_tab(id);
                self.sync_watcher();
            }
            Err(err) => self.status = err,
        }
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
            self.status = err.to_string();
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
                self.status = err.to_string();
            }
        }
    }

    fn terminal(&mut self, path: &Path) {
        if let Err(err) = open_in_terminal(path) {
            self.status = err.to_string();
        }
    }

    fn copy(&mut self, ctx: &egui::Context, paths: &[PathBuf]) {
        let text: Vec<String> = paths.iter().map(|path| path.display().to_string()).collect();
        ctx.copy_text(text.join("\n"));
        self.status = "已复制路径".to_string();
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
                Err(err) => self.status = err,
            },
            Action::Place(name) => {
                if let Some(place) = self.places.iter().find(|place| place.id == name) {
                    let path = place.path.clone();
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
        }
    }

    fn keyboard_actions(&self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if self.path_editing {
            return;
        }
        ctx.input(|input| {
            let command = input.modifiers.command;
            let shift = input.modifiers.shift;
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
            // macOS 上这些快捷键由原生菜单处理。
            if cfg!(not(target_os = "macos")) && command {
                for (key, action) in [
                    (Key::T, Action::NewTab),
                    (Key::W, Action::CloseTab(None)),
                    (Key::L, Action::EditPath),
                    (Key::OpenBracket, Action::Back),
                    (Key::CloseBracket, Action::Forward),
                    (Key::ArrowUp, Action::Parent),
                ] {
                    if input.key_pressed(key) {
                        actions.push(action);
                    }
                }
            }
        });
    }

    pub fn frame(&mut self, ctx: &egui::Context) {
        self.poll_background(ctx);

        let mut actions = Vec::new();
        #[cfg(target_os = "macos")]
        if let Some(menu) = &self.menu {
            actions.extend(menu.actions());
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
                app: LooknestApp::new(root.clone(), None),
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
}
