//! macOS 屏幕顶部的原生菜单。带快捷键的命令都从这里进来。

use crate::app::Action;
use eframe::egui;
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use looknest_core::SortKey;
use std::sync::mpsc::{self, Receiver};

pub struct NativeMenu {
    _menu: Menu,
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
            "Looknest",
            true,
            &[
                &PredefinedMenuItem::about(Some("关于 Looknest"), None),
                &separator(),
                &PredefinedMenuItem::hide(Some("隐藏 Looknest")),
                &PredefinedMenuItem::hide_others(Some("隐藏其他")),
                &PredefinedMenuItem::show_all(Some("全部显示")),
                &separator(),
                &PredefinedMenuItem::quit(Some("退出 Looknest")),
            ],
        )?;
        let file = Submenu::with_items(
            "文件",
            true,
            &[
                &item("new-tab", "新建标签页", Some((CMD, Code::KeyT))),
                &item("open", "打开", Some((CMD, Code::KeyO))),
                &item("terminal", "在终端打开", None),
                &item("copy", "复制路径", Some((CMD | Modifiers::ALT, Code::KeyC))),
                &separator(),
                &item("close-tab", "关闭标签页", Some((CMD, Code::KeyW))),
            ],
        )?;
        let view = Submenu::with_items(
            "显示",
            true,
            &[
                &item("hidden", "显示/隐藏隐藏文件", Some((shift_cmd, Code::Period))),
                &separator(),
                &item("sort-name", "按名称排序", None),
                &item("sort-modified", "按修改日期排序", None),
                &item("sort-size", "按大小排序", None),
            ],
        )?;
        let go = Submenu::with_items(
            "前往",
            true,
            &[
                &item("back", "后退", Some((CMD, Code::BracketLeft))),
                &item("forward", "前进", Some((CMD, Code::BracketRight))),
                &item("parent", "上层文件夹", Some((CMD, Code::ArrowUp))),
                &separator(),
                &item("place-home", "家目录", Some((shift_cmd, Code::KeyH))),
                &item("place-desktop", "桌面", Some((shift_cmd, Code::KeyD))),
                &item("place-documents", "文稿", Some((shift_cmd, Code::KeyO))),
                &item("place-downloads", "下载", Some((CMD | Modifiers::ALT, Code::KeyL))),
                &separator(),
                &item("edit-path", "前往文件夹…", Some((CMD, Code::KeyL))),
            ],
        )?;

        let menu = Menu::with_items(&[&app, &file, &view, &go])?;
        menu.init_for_nsapp();

        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let _ = tx.send(event.id.0);
            ctx.request_repaint();
        }));
        Ok(Self { _menu: menu, rx })
    }

    pub fn actions(&self) -> impl Iterator<Item = Action> + '_ {
        self.rx.try_iter().filter_map(|id| {
            Some(match id.as_str() {
                "new-tab" => Action::NewTab,
                "close-tab" => Action::CloseTab(None),
                "open" => Action::OpenSelected,
                "terminal" => Action::TerminalSelected,
                "copy" => Action::CopySelected,
                "hidden" => Action::ToggleHidden,
                "sort-name" => Action::Sort(SortKey::Name),
                "sort-modified" => Action::Sort(SortKey::Modified),
                "sort-size" => Action::Sort(SortKey::Size),
                "back" => Action::Back,
                "forward" => Action::Forward,
                "parent" => Action::Parent,
                "edit-path" => Action::EditPath,
                other => Action::Place(other.strip_prefix("place-")?.to_string()),
            })
        })
    }
}
