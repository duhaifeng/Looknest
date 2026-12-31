//! macOS 屏幕顶部的原生菜单。带快捷键的命令都从这里进来。

use crate::app::Action;
use crate::i18n;
use eframe::egui;
use looknest_core::SortKey;
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use std::sync::mpsc::{self, Receiver};

pub struct NativeMenu {
    _menu: Menu,
    undo: MenuItem,
    redo: MenuItem,
    rx: Receiver<String>,
}

impl NativeMenu {
    pub fn install(ctx: &egui::Context) -> muda::Result<Self> {
        const CMD: Modifiers = Modifiers::SUPER;
        let shift_cmd = CMD | Modifiers::SHIFT;
        let item = |id: &str, text: &str, keys: Option<(Modifiers, Code)>| {
            let keys = keys.map(|(modifiers, code)| Accelerator::new(Some(modifiers), code));
            MenuItem::with_id(id, text, true, keys)
        };
        let separator = PredefinedMenuItem::separator;

        let app = Submenu::with_items(
            i18n::t(i18n::Key::AppMenu),
            true,
            &[
                &PredefinedMenuItem::about(Some(i18n::t(i18n::Key::About)), None),
                &separator(),
                &item(
                    "settings",
                    i18n::t(i18n::Key::SettingsMenu),
                    Some((CMD, Code::Comma)),
                ),
                &separator(),
                &PredefinedMenuItem::hide(Some(i18n::t(i18n::Key::HideApp))),
                &PredefinedMenuItem::hide_others(Some(i18n::t(i18n::Key::HideOthers))),
                &PredefinedMenuItem::show_all(Some(i18n::t(i18n::Key::ShowAll))),
                &separator(),
                &PredefinedMenuItem::quit(Some(i18n::t(i18n::Key::Quit))),
            ],
        )?;
        let file = Submenu::with_items(
            i18n::t(i18n::Key::FileMenu),
            true,
            &[
                &item(
                    "new-tab",
                    i18n::t(i18n::Key::NewTabMenu),
                    Some((CMD, Code::KeyT)),
                ),
                &item(
                    "open",
                    i18n::t(i18n::Key::OpenMenu),
                    Some((CMD, Code::KeyO)),
                ),
                &item("open-new-tab", i18n::t(i18n::Key::OpenInNewTab), None),
                &item("terminal", i18n::t(i18n::Key::OpenInTerminal), None),
                &item(
                    "get-info",
                    i18n::t(i18n::Key::GetInfo),
                    Some((CMD, Code::KeyI)),
                ),
                &separator(),
                &item(
                    "trash",
                    i18n::t(i18n::Key::MoveToTrash),
                    Some((CMD, Code::Backspace)),
                ),
                &separator(),
                &item(
                    "close-tab",
                    i18n::t(i18n::Key::CloseTab),
                    Some((CMD, Code::KeyW)),
                ),
            ],
        )?;
        let undo = item("undo", i18n::t(i18n::Key::Undo), Some((CMD, Code::KeyZ)));
        let redo = item(
            "redo",
            i18n::t(i18n::Key::Redo),
            Some((shift_cmd, Code::KeyZ)),
        );
        undo.set_enabled(false);
        redo.set_enabled(false);
        let edit = Submenu::with_items(
            i18n::t(i18n::Key::EditMenu),
            true,
            &[
                &undo,
                &redo,
                &separator(),
                &item("cut", i18n::t(i18n::Key::Cut), Some((CMD, Code::KeyX))),
                &item("copy", i18n::t(i18n::Key::Copy), Some((CMD, Code::KeyC))),
                &item("paste", i18n::t(i18n::Key::Paste), Some((CMD, Code::KeyV))),
                &item(
                    "select-all",
                    i18n::t(i18n::Key::SelectAll),
                    Some((CMD, Code::KeyA)),
                ),
                &separator(),
                &item(
                    "copy-path",
                    i18n::t(i18n::Key::CopyPath),
                    Some((CMD | Modifiers::ALT, Code::KeyC)),
                ),
            ],
        )?;
        let view = Submenu::with_items(
            i18n::t(i18n::Key::ViewMenu),
            true,
            &[
                &item(
                    "hidden",
                    i18n::t(i18n::Key::ToggleHidden),
                    Some((shift_cmd, Code::Period)),
                ),
                &separator(),
                &item("sort-name", i18n::t(i18n::Key::SortByName), None),
                &item("sort-modified", i18n::t(i18n::Key::SortByModified), None),
                &item("sort-size", i18n::t(i18n::Key::SortBySize), None),
                &separator(),
                &item("find", i18n::t(i18n::Key::Search), Some((CMD, Code::KeyF))),
            ],
        )?;
        let go = Submenu::with_items(
            i18n::t(i18n::Key::GoMenu),
            true,
            &[
                &item(
                    "back",
                    i18n::t(i18n::Key::BackMenu),
                    Some((CMD, Code::BracketLeft)),
                ),
                &item(
                    "forward",
                    i18n::t(i18n::Key::ForwardMenu),
                    Some((CMD, Code::BracketRight)),
                ),
                &item(
                    "parent",
                    i18n::t(i18n::Key::ParentMenu),
                    Some((CMD, Code::ArrowUp)),
                ),
                &separator(),
                &item(
                    "place-home",
                    i18n::t(i18n::Key::Home),
                    Some((shift_cmd, Code::KeyH)),
                ),
                &item(
                    "place-applications",
                    i18n::t(i18n::Key::Applications),
                    Some((shift_cmd, Code::KeyA)),
                ),
                &item(
                    "place-desktop",
                    i18n::t(i18n::Key::Desktop),
                    Some((shift_cmd, Code::KeyD)),
                ),
                &item(
                    "place-documents",
                    i18n::t(i18n::Key::Documents),
                    Some((shift_cmd, Code::KeyO)),
                ),
                &item(
                    "place-downloads",
                    i18n::t(i18n::Key::Downloads),
                    Some((CMD | Modifiers::ALT, Code::KeyL)),
                ),
                &separator(),
                &item(
                    "edit-path",
                    i18n::t(i18n::Key::GoToFolder),
                    Some((CMD, Code::KeyL)),
                ),
            ],
        )?;

        let menu = Menu::with_items(&[&app, &file, &edit, &view, &go])?;
        menu.init_for_nsapp();

        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let _ = tx.send(event.id.0);
            ctx.request_repaint();
        }));
        Ok(Self {
            _menu: menu,
            undo,
            redo,
            rx,
        })
    }

    pub fn sync_undo(&self, can_undo: bool, can_redo: bool) {
        if self.undo.is_enabled() != can_undo {
            self.undo.set_enabled(can_undo);
        }
        if self.redo.is_enabled() != can_redo {
            self.redo.set_enabled(can_redo);
        }
    }

    pub fn actions(&self) -> impl Iterator<Item = Action> + '_ {
        self.rx.try_iter().filter_map(|id| {
            Some(match id.as_str() {
                "settings" => Action::ToggleSettings,
                "new-tab" => Action::NewTab,
                "close-tab" => Action::CloseTab(None),
                "open" => Action::OpenSelected,
                "open-new-tab" => Action::OpenSelectedInNewTab,
                "terminal" => Action::TerminalSelected,
                "get-info" => Action::ShowInfo,
                "undo" => Action::Undo,
                "redo" => Action::Redo,
                "copy" => Action::CopyFiles,
                "cut" => Action::CutFiles,
                "paste" => Action::PasteFiles,
                "select-all" => Action::SelectAll,
                "trash" => Action::TrashSelected,
                "copy-path" => Action::CopySelected,
                "hidden" => Action::ToggleHidden,
                "sort-name" => Action::Sort(SortKey::Name),
                "sort-modified" => Action::Sort(SortKey::Modified),
                "sort-size" => Action::Sort(SortKey::Size),
                "find" => Action::FocusSearch,
                "back" => Action::Back,
                "forward" => Action::Forward,
                "parent" => Action::Parent,
                "edit-path" => Action::EditPath,
                other => Action::Place(other.strip_prefix("place-")?.to_string()),
            })
        })
    }
}
