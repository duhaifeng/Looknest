//! 仿 Finder 的界面：通顶侧栏、图标工具栏、标签条、列表和底部路径栏。

use crate::app::{Action, LooknestApp};
use crate::format::{format_modified, format_size};
use crate::icons::{Icons, SYMBOL_BOX};
use crate::theme::{bold, palette, regular, Palette};
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Frame, Id, Key, Pos2, Rect, Sense, Stroke,
    ViewportCommand,
};
use looknest_core::{SortDir, SortKey};
use looknest_fs::DirEntry;
use std::path::PathBuf;

const SIDEBAR_WIDTH: f32 = 180.0;
const TOOLBAR_HEIGHT: f32 = 52.0;
const TAB_HEIGHT: f32 = 30.0;
const HEADER_HEIGHT: f32 = 26.0;
const ROW_HEIGHT: f32 = 24.0;
const PATH_HEIGHT: f32 = 28.0;
const DATE_WIDTH: f32 = 160.0;
const SIZE_WIDTH: f32 = 90.0;
const LIST_PADDING: f32 = 4.0;

impl LooknestApp {
    pub fn draw(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let p = palette(ctx.style().visuals.dark_mode);
        self.sidebar(ctx, p, actions);
        self.toolbar(ctx, p, actions);
        if self.tabs.tabs().len() > 1 {
            self.tab_bar(ctx, p, actions);
        }
        self.path_bar(ctx, p, actions);
        self.list(ctx, p, actions);
    }

    fn sidebar(&mut self, ctx: &egui::Context, p: Palette, actions: &mut Vec<Action>) {
        let current = self.tabs.active().path().to_path_buf();
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(SIDEBAR_WIDTH)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.sidebar))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                drag_window(
                    ui,
                    Rect::from_min_size(full.min, vec2(full.width(), TOOLBAR_HEIGHT)),
                    "sidebar-drag",
                );
                let mut y = full.top() + TOOLBAR_HEIGHT;
                label(
                    ui.painter(),
                    pos2(full.left() + 18.0, y + 8.0),
                    140.0,
                    "个人收藏",
                    bold(11.0),
                    p.secondary,
                );
                y += 22.0;

                for place in &self.places {
                    let rect = Rect::from_min_size(
                        pos2(full.left() + 10.0, y),
                        vec2(full.width() - 20.0, 28.0),
                    );
                    let response = ui.interact(rect, Id::new(("place", place.id)), Sense::click());
                    if place.path == current {
                        ui.painter().rect_filled(rect, 6.0, p.sidebar_selected);
                    } else if response.hovered() {
                        ui.painter().rect_filled(rect, 6.0, p.hover);
                    }
                    let symbol = match place.id {
                        "home" => "house",
                        "desktop" => "menubar.dock.rectangle",
                        "documents" => "doc",
                        _ => "arrow.down.circle",
                    };
                    let center = pos2(rect.left() + 17.0, rect.center().y);
                    paint_symbol(ui, &mut self.icons, symbol, center, SYMBOL_BOX, p.accent);
                    label(
                        ui.painter(),
                        pos2(rect.left() + 34.0, rect.center().y),
                        rect.width() - 40.0,
                        place.label,
                        regular(13.0),
                        p.text,
                    );
                    if response.clicked() {
                        actions.push(Action::Navigate(place.path.clone()));
                    }
                    y += 30.0;
                }

                ui.painter().vline(
                    full.right() - 0.5,
                    full.y_range(),
                    Stroke::new(1.0_f32, p.hairline),
                );
            });
    }

    fn toolbar(&mut self, ctx: &egui::Context, p: Palette, actions: &mut Vec<Action>) {
        let title = self.folder_name(self.tabs.active().path());
        let tab = self.tabs.active();
        let (can_back, can_forward) = (tab.history.can_go_back(), tab.history.can_go_forward());
        let can_parent = tab.path().parent().is_some();
        let (show_hidden, sort_key, sort_dir) = (tab.show_hidden, tab.sort_key, tab.sort_dir);
        let path = tab.path().to_path_buf();
        let icons = &mut self.icons;

        egui::TopBottomPanel::top("toolbar")
            .exact_height(TOOLBAR_HEIGHT)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.toolbar))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                drag_window(ui, full, "toolbar-drag");
                let y = full.center().y;
                let slot = |x: f32| Rect::from_center_size(pos2(x, y), vec2(30.0, 28.0));

                let mut x = full.left() + 24.0;
                for (symbol, enabled, tip, action) in [
                    ("chevron.left", can_back, "后退 ⌘[", Action::Back),
                    ("chevron.right", can_forward, "前进 ⌘]", Action::Forward),
                    ("arrow.up", can_parent, "上层文件夹 ⌘↑", Action::Parent),
                ] {
                    if icon_button(ui, icons, p, slot(x), symbol, enabled, tip).clicked() {
                        actions.push(action);
                    }
                    x += 32.0;
                }
                label(
                    ui.painter(),
                    pos2(x, y),
                    (full.right() - 160.0 - x).max(0.0),
                    &title,
                    bold(15.0),
                    p.text,
                );

                let mut x = full.right() - 24.0;
                if icon_button(ui, icons, p, slot(x), "terminal", true, "在终端打开当前文件夹")
                    .clicked()
                {
                    actions.push(Action::Terminal(path.clone()));
                }
                x -= 34.0;
                if icon_button(ui, icons, p, slot(x), "plus", true, "新建标签页 ⌘T").clicked() {
                    actions.push(Action::NewTab);
                }
                x -= 34.0;
                let eye = if show_hidden { "eye" } else { "eye.slash" };
                let tip = "显示/隐藏隐藏文件 ⇧⌘.";
                if icon_button(ui, icons, p, slot(x), eye, true, tip).clicked() {
                    actions.push(Action::ToggleHidden);
                }
                x -= 34.0;
                let sort = icon_button(ui, icons, p, slot(x), "arrow.up.arrow.down", true, "排序");
                let popup = Id::new("sort-popup");
                if sort.clicked() {
                    ui.memory_mut(|memory| memory.toggle_popup(popup));
                }
                egui::popup_below_widget(
                    ui,
                    popup,
                    &sort,
                    egui::PopupCloseBehavior::CloseOnClick,
                    |ui| {
                        ui.set_min_width(130.0);
                        for (key, name) in [
                            (SortKey::Name, "名称"),
                            (SortKey::Modified, "修改日期"),
                            (SortKey::Size, "大小"),
                        ] {
                            let mark = match (key == sort_key, sort_dir) {
                                (false, _) => "    ",
                                (true, SortDir::Asc) => "↑  ",
                                (true, SortDir::Desc) => "↓  ",
                            };
                            let button = egui::Button::new(format!("{mark}{name}")).frame(false);
                            if ui.add(button).clicked() {
                                actions.push(Action::Sort(key));
                            }
                        }
                    },
                );

                ui.painter().hline(
                    full.x_range(),
                    full.bottom() - 0.5,
                    Stroke::new(1.0_f32, p.hairline),
                );
            });
    }

    fn tab_bar(&mut self, ctx: &egui::Context, p: Palette, actions: &mut Vec<Action>) {
        let active = self.tabs.active().id;
        let tabs: Vec<_> = self
            .tabs
            .tabs()
            .iter()
            .map(|tab| (tab.id, self.folder_name(tab.path())))
            .collect();
        let icons = &mut self.icons;

        egui::TopBottomPanel::top("tabs")
            .exact_height(TAB_HEIGHT)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.sidebar))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                let width = (full.width() - 30.0) / tabs.len() as f32;
                let line = Stroke::new(1.0_f32, p.hairline);
                for (index, (id, title)) in tabs.iter().enumerate() {
                    let rect = Rect::from_min_size(
                        pos2(full.left() + width * index as f32, full.top()),
                        vec2(width, full.height()),
                    );
                    let response = ui.interact(rect, Id::new(("tab", id.0)), Sense::click());
                    let hovered = ui.rect_contains_pointer(rect);
                    if *id == active {
                        ui.painter().rect_filled(rect, 0.0, p.toolbar);
                    } else if hovered {
                        ui.painter().rect_filled(rect, 0.0, p.hover);
                    }
                    ui.painter().vline(rect.right() - 0.5, rect.y_range(), line);

                    let color = if *id == active { p.text } else { p.secondary };
                    let galley = layout(ui.painter(), width - 56.0, title, regular(12.0), color);
                    let pos = rect.center() - galley.size() / 2.0;
                    ui.painter().galley(pos, galley, color);

                    if hovered {
                        let close = Rect::from_center_size(
                            pos2(rect.left() + 15.0, rect.center().y),
                            vec2(18.0, 18.0),
                        );
                        let close_response =
                            ui.interact(close, Id::new(("tab-close", id.0)), Sense::click());
                        if close_response.hovered() {
                            ui.painter().rect_filled(close, 4.0, p.hover);
                        }
                        paint_symbol(ui, icons, "xmark", close.center(), 12.0, p.secondary);
                        if close_response.clicked() {
                            actions.push(Action::CloseTab(Some(*id)));
                            continue;
                        }
                    }
                    if response.middle_clicked() {
                        actions.push(Action::CloseTab(Some(*id)));
                    } else if response.clicked() {
                        actions.push(Action::ActivateTab(*id));
                    }
                }
                let add = Rect::from_center_size(
                    pos2(full.right() - 15.0, full.center().y),
                    vec2(24.0, 22.0),
                );
                if icon_button(ui, icons, p, add, "plus", true, "新建标签页 ⌘T").clicked() {
                    actions.push(Action::NewTab);
                }
                ui.painter()
                    .hline(full.x_range(), full.bottom() - 0.5, line);
            });
    }

    fn path_bar(&mut self, ctx: &egui::Context, p: Palette, actions: &mut Vec<Action>) {
        let tab = self.tabs.active();
        let view = self.views.get(&tab.id);
        let count = view.map(|view| view.visible.len()).unwrap_or(0);
        let selected = tab.selection.len();
        let mut summary = if view.is_some_and(|view| view.loading && count == 0) {
            "正在读取…".to_string()
        } else if selected > 0 {
            format!("已选 {selected} 项（共 {count} 项）")
        } else {
            format!("{count} 项")
        };
        if !self.status.is_empty() {
            summary = format!("{} · {summary}", self.status);
        }
        let mut crumbs: Vec<(String, PathBuf)> = tab
            .path()
            .ancestors()
            .map(|path| (self.folder_name(path), path.to_path_buf()))
            .collect();
        crumbs.reverse();

        egui::TopBottomPanel::bottom("path")
            .exact_height(PATH_HEIGHT)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.content))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                ui.painter().hline(
                    full.x_range(),
                    full.top() + 0.5,
                    Stroke::new(1.0_f32, p.hairline),
                );

                if self.path_editing {
                    let rect = full.shrink2(vec2(8.0, 4.0));
                    let response = ui.put(
                        rect,
                        egui::TextEdit::singleline(&mut self.path_edit)
                            .id(Id::new("path-edit"))
                            .font(regular(12.5))
                            .desired_width(rect.width()),
                    );
                    if self.focus_path {
                        response.request_focus();
                        self.focus_path = false;
                    } else if response.lost_focus() {
                        if ui.input(|input| input.key_pressed(Key::Enter)) {
                            actions.push(Action::Navigate(PathBuf::from(self.path_edit.trim())));
                        }
                        self.path_editing = false;
                    }
                    return;
                }

                let background = ui
                    .interact(full, Id::new("path-background"), Sense::click())
                    .on_hover_text("点击空白处可直接输入路径 ⌘L");
                if background.clicked() {
                    actions.push(Action::EditPath);
                }

                let summary_galley = layout(
                    ui.painter(),
                    full.width() * 0.45,
                    &summary,
                    regular(11.5),
                    p.secondary,
                );
                let summary_pos = pos2(
                    full.right() - 12.0 - summary_galley.size().x,
                    full.center().y - summary_galley.size().y / 2.0,
                );
                let available = summary_pos.x - full.left() - 40.0;
                ui.painter()
                    .galley(summary_pos, summary_galley, p.secondary);

                // 放不下时从根目录一侧开始省略。
                let widths: Vec<f32> = crumbs
                    .iter()
                    .map(|(name, _)| {
                        layout(ui.painter(), 200.0, name, regular(11.5), p.secondary)
                            .size()
                            .x
                            + 34.0
                    })
                    .collect();
                let mut first = 0;
                let mut total: f32 = widths.iter().sum();
                while total > available && first + 1 < crumbs.len() {
                    total -= widths[first];
                    first += 1;
                }

                let mut x = full.left() + 10.0;
                let y = full.center().y;
                for (index, (name, path)) in crumbs.iter().enumerate().skip(first) {
                    if index > first {
                        paint_symbol(
                            ui,
                            &mut self.icons,
                            "chevron.right",
                            pos2(x + 2.0, y),
                            9.0,
                            p.tertiary,
                        );
                        x += 10.0;
                    }
                    let width = widths[index] - 10.0;
                    let rect = Rect::from_min_size(pos2(x, y - 10.0), vec2(width, 20.0));
                    let response = ui.interact(rect, Id::new(("crumb", index)), Sense::click());
                    let color = if response.hovered() {
                        ui.painter().rect_filled(rect, 4.0, p.hover);
                        p.text
                    } else {
                        p.secondary
                    };
                    let icon = Rect::from_center_size(pos2(x + 10.0, y), vec2(14.0, 14.0));
                    paint_file_icon(ui, &mut self.icons, path, true, icon, Color32::WHITE);
                    label(
                        ui.painter(),
                        pos2(x + 20.0, y),
                        width - 20.0,
                        name,
                        regular(11.5),
                        color,
                    );
                    if response.clicked() {
                        actions.push(Action::Navigate(path.clone()));
                    }
                    x += width + 4.0;
                }
            });
    }

    fn list(&mut self, ctx: &egui::Context, p: Palette, actions: &mut Vec<Action>) {
        let tab = self.tabs.active();
        let view = self.views.get(&tab.id);
        let entries: &[DirEntry] = view.map(|view| view.visible.as_slice()).unwrap_or_default();
        let error = view.and_then(|view| view.error.as_deref());
        let focused = ctx.input(|input| input.focused);
        let icons = &mut self.icons;
        let scroll_to = self.scroll_to.take();
        #[cfg(test)]
        let row_rects = &mut self.row_rects;

        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.content))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                if let Some(error) = error {
                    error_state(ui, icons, p, error);
                    return;
                }

                let columns = Columns::new(full);
                columns.header(ui, icons, p, tab.sort_key, tab.sort_dir, actions);

                let body = Rect::from_min_max(pos2(full.left(), full.top() + HEADER_HEIGHT), full.max);
                let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body));
                body_ui.set_clip_rect(body);
                egui::ScrollArea::vertical()
                    // 每个标签、每个目录各记各的滚动位置。
                    .id_salt((tab.id.0, tab.path()))
                    .auto_shrink([false, false])
                    .show_viewport(&mut body_ui, |ui, viewport| {
                        let height = entries.len() as f32 * ROW_HEIGHT + LIST_PADDING * 2.0;
                        ui.set_height(height.max(viewport.height()));
                        let content = ui.max_rect();
                        let row_rect = |index: usize| {
                            Rect::from_min_size(
                                pos2(
                                    content.left() + 8.0,
                                    content.top() + LIST_PADDING + index as f32 * ROW_HEIGHT,
                                ),
                                vec2(content.width() - 16.0, ROW_HEIGHT),
                            )
                        };

                        let background = ui.interact(
                            Rect::from_min_size(
                                content.min,
                                vec2(content.width(), height.max(viewport.height())),
                            ),
                            Id::new("list-background"),
                            Sense::click(),
                        );
                        if background.clicked() {
                            actions.push(Action::ClearSelection);
                        }
                        background.context_menu(|ui| {
                            let here = tab.path().to_path_buf();
                            if ui.button("新建标签页").clicked() {
                                actions.push(Action::NewTab);
                                ui.close_menu();
                            }
                            if ui.button("在终端打开").clicked() {
                                actions.push(Action::Terminal(here.clone()));
                                ui.close_menu();
                            }
                            if ui.button("复制路径").clicked() {
                                actions.push(Action::Copy(vec![here]));
                                ui.close_menu();
                            }
                        });

                        let first = (viewport.min.y / ROW_HEIGHT).floor().max(0.0) as usize;
                        let last = (viewport.max.y / ROW_HEIGHT).ceil() as usize + 1;
                        // 斑马纹铺满整个可视区域，包括没有文件的部分。
                        for index in (first..last).filter(|index| index % 2 == 1) {
                            ui.painter().rect_filled(row_rect(index), 5.0, p.stripe);
                        }

                        #[cfg(test)]
                        row_rects.clear();
                        let end = last.min(entries.len());
                        for (index, entry) in entries.iter().enumerate().take(end).skip(first) {
                            let rect = row_rect(index);
                            #[cfg(test)]
                            row_rects.push(rect);
                            let response =
                                ui.interact(rect, Id::new(("row", &entry.path)), Sense::click());
                            let selected = tab.selection.is_selected(&entry.path);
                            if selected {
                                let fill = if focused {
                                    p.selection
                                } else {
                                    p.selection_inactive
                                };
                                ui.painter().rect_filled(rect, 5.0, fill);
                            }
                            columns.row(ui, icons, p, rect, entry, selected && focused);

                            if response.clicked() {
                                let modifiers = ui.input(|input| input.modifiers);
                                actions.push(Action::Click {
                                    index,
                                    command: modifiers.command,
                                    shift: modifiers.shift,
                                });
                            }
                            if response.double_clicked() {
                                actions.push(Action::Open(entry.clone()));
                            }
                            // 和 Finder 一样：右键没选中的行，先选中它。
                            if response.secondary_clicked() && !selected {
                                actions.push(Action::Click {
                                    index,
                                    command: false,
                                    shift: false,
                                });
                            }
                            response.context_menu(|ui| {
                                ui.set_min_width(140.0);
                                if ui.button("打开").clicked() {
                                    actions.push(Action::Open(entry.clone()));
                                    ui.close_menu();
                                }
                                if ui.button("在终端打开").clicked() {
                                    actions.push(Action::Terminal(entry.path.clone()));
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("复制路径").clicked() {
                                    let paths = if selected && tab.selection.len() > 1 {
                                        tab.selection.selected_paths()
                                    } else {
                                        vec![entry.path.clone()]
                                    };
                                    actions.push(Action::Copy(paths));
                                    ui.close_menu();
                                }
                            });
                        }

                        if let Some(index) = scroll_to {
                            ui.scroll_to_rect(row_rect(index), None);
                        }
                    });
            });
    }
}

#[derive(Clone, Copy)]
struct Columns {
    full: Rect,
    date_x: f32,
    size_x: f32,
}

impl Columns {
    fn new(full: Rect) -> Self {
        let size_x = full.right() - SIZE_WIDTH - 14.0;
        Self {
            full,
            date_x: size_x - DATE_WIDTH,
            size_x,
        }
    }

    fn header(
        &self,
        ui: &mut egui::Ui,
        icons: &mut Icons,
        p: Palette,
        sort_key: SortKey,
        sort_dir: SortDir,
        actions: &mut Vec<Action>,
    ) {
        let top = self.full.top();
        let y = top + HEADER_HEIGHT / 2.0;
        let line = Stroke::new(1.0_f32, p.hairline);
        for (key, name, left, right) in [
            (SortKey::Name, "名称", self.full.left(), self.date_x),
            (SortKey::Modified, "修改日期", self.date_x, self.size_x),
            (SortKey::Size, "大小", self.size_x, self.full.right()),
        ] {
            let rect = Rect::from_min_max(pos2(left, top), pos2(right, top + HEADER_HEIGHT));
            let response = ui.interact(rect, Id::new(("header", name)), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(rect, 0.0, p.hover);
            }
            let active = key == sort_key;
            let inset = if key == SortKey::Name { 18.0 } else { 10.0 };
            label(
                ui.painter(),
                pos2(left + inset, y),
                right - left - inset - 22.0,
                name,
                if active { bold(11.0) } else { regular(11.5) },
                if active { p.text } else { p.secondary },
            );
            if active {
                let symbol = match sort_dir {
                    SortDir::Asc => "chevron.up",
                    SortDir::Desc => "chevron.down",
                };
                let edge = if key == SortKey::Size { 22.0 } else { 12.0 };
                paint_symbol(ui, icons, symbol, pos2(right - edge, y), 10.0, p.secondary);
            }
            if key != SortKey::Name {
                ui.painter()
                    .vline(left, top + 5.0..=top + HEADER_HEIGHT - 5.0, line);
            }
            if response.clicked() {
                actions.push(Action::Sort(key));
            }
        }
        ui.painter()
            .hline(self.full.x_range(), top + HEADER_HEIGHT - 0.5, line);
    }

    fn row(
        &self,
        ui: &egui::Ui,
        icons: &mut Icons,
        p: Palette,
        rect: Rect,
        entry: &DirEntry,
        highlighted: bool,
    ) {
        let y = rect.center().y;
        let (mut name_color, detail_color) = if highlighted {
            (Color32::WHITE, Color32::WHITE)
        } else {
            (p.text, p.secondary)
        };
        let mut tint = Color32::WHITE;
        if entry.hidden {
            name_color = name_color.gamma_multiply(0.55);
            tint = tint.gamma_multiply(0.55);
        }
        let icon = Rect::from_center_size(pos2(rect.left() + 18.0, y), vec2(16.0, 16.0));
        paint_file_icon(ui, icons, &entry.path, entry.is_dir(), icon, tint);
        label(
            ui.painter(),
            pos2(rect.left() + 32.0, y),
            self.date_x - rect.left() - 44.0,
            &entry.name,
            regular(13.0),
            name_color,
        );
        label(
            ui.painter(),
            pos2(self.date_x + 10.0, y),
            DATE_WIDTH - 16.0,
            &format_modified(entry.modified),
            regular(12.0),
            detail_color,
        );
        ui.painter().text(
            pos2(rect.right() - 8.0, y),
            Align2::RIGHT_CENTER,
            format_size(entry.size, entry.is_dir()),
            regular(12.0),
            detail_color,
        );
    }
}

fn error_state(ui: &mut egui::Ui, icons: &mut Icons, p: Palette, error: &str) {
    let center = ui.max_rect().center();
    let denied = error.contains("Permission denied") || error.contains("Operation not permitted");
    let (symbol, title) = if denied {
        ("lock.fill", "没有权限查看此文件夹")
    } else {
        ("exclamationmark.triangle", "无法打开此文件夹")
    };
    paint_symbol(ui, icons, symbol, center - vec2(0.0, 36.0), 40.0, p.tertiary);
    let painter = ui.painter();
    painter.text(center, Align2::CENTER_CENTER, title, bold(14.0), p.secondary);
    let detail = layout(
        painter,
        ui.max_rect().width() - 60.0,
        error,
        regular(11.0),
        p.tertiary,
    );
    let pos = center + vec2(-detail.size().x / 2.0, 16.0);
    painter.galley(pos, detail, p.tertiary);
}

/// 标题栏被隐藏后，空白处仍可拖动窗口、双击缩放。要在按钮之前调用。
fn drag_window(ui: &egui::Ui, rect: Rect, id: &str) {
    let response = ui.interact(rect, Id::new(id), Sense::click_and_drag());
    if response.double_clicked() {
        let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    } else if response.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

fn icon_button(
    ui: &mut egui::Ui,
    icons: &mut Icons,
    p: Palette,
    rect: Rect,
    symbol: &'static str,
    enabled: bool,
    tooltip: &str,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, Id::new(("button", symbol, rect.min.x as i32)), sense);
    if enabled && response.hovered() {
        let fill = if response.is_pointer_button_down_on() {
            p.hover.gamma_multiply(2.0)
        } else {
            p.hover
        };
        ui.painter().rect_filled(rect, 6.0, fill);
    }
    let color = if enabled { p.secondary } else { p.tertiary };
    paint_symbol(ui, icons, symbol, rect.center(), SYMBOL_BOX, color);
    response.on_hover_text(tooltip)
}

fn paint_symbol(
    ui: &egui::Ui,
    icons: &mut Icons,
    symbol: &'static str,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    if let Some(texture) = icons.symbol(ui.ctx(), symbol) {
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        ui.painter().image(
            texture,
            Rect::from_center_size(center, vec2(size, size)),
            uv,
            color,
        );
    }
}

fn paint_file_icon(
    ui: &egui::Ui,
    icons: &mut Icons,
    path: &std::path::Path,
    is_dir: bool,
    rect: Rect,
    tint: Color32,
) {
    if let Some(texture) = icons.file(ui.ctx(), path, is_dir) {
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        ui.painter().image(texture, rect, uv, tint);
    }
}

/// 单行文字，超出宽度时以省略号结尾。
fn layout(
    painter: &egui::Painter,
    max_width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap.max_width = max_width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    painter.layout_job(job)
}

/// 左对齐、垂直居中于 `pos`。
fn label(
    painter: &egui::Painter,
    pos: Pos2,
    max_width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let galley = layout(painter, max_width, text, font, color);
    painter.galley(pos2(pos.x, pos.y - galley.size().y / 2.0), galley, color);
}
