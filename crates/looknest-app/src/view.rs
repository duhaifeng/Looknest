//! 仿 Finder 的界面：通顶侧栏、图标工具栏、标签条、列表和底部路径栏。

use crate::app::{Action, LooknestApp};
use crate::format::{format_modified, format_size};
use crate::i18n;
use crate::icons::{Icons, SYMBOL_BOX};
use crate::theme::{bold, palette, regular, Palette};
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, DragAndDrop, FontId, Frame, Id, Key, LayerId, Order, Pos2,
    Rect, Sense, Stroke, ViewportCommand,
};
use looknest_core::{SortDir, SortKey, TabId};
use looknest_fs::{is_app_bundle, relative_display, same_place, DirEntry};
use std::path::PathBuf;

const SIDEBAR_WIDTH: f32 = 180.0;
const TOOLBAR_HEIGHT: f32 = 54.0;
const TAB_HEIGHT: f32 = 38.0;
const TAB_GAP: f32 = 6.0;
const MIN_TAB_WIDTH: f32 = 124.0;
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
        self.finish_favorite_drag(ctx, actions);
        paint_drag_preview(ctx, p, &mut self.icons);
        self.settings_panel(ctx, p, actions);
        self.drop_dialog(ctx, p, actions);
    }

    fn sidebar(&mut self, ctx: &egui::Context, p: Palette, actions: &mut Vec<Action>) {
        let current = self.tabs.active().path().to_path_buf();
        let places = self.places.clone();
        let dragging_favorite = DragAndDrop::has_payload_of_type::<SidebarDrag>(ctx);
        // 应用内拖动和从 Finder 拖入共用同一套投放提示。
        let external: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .hovered_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect()
        });
        let dragged = DragAndDrop::payload::<FolderDrag>(ctx)
            .map(|payload| payload.paths.clone())
            .unwrap_or_else(|| external.clone());
        let dragging_items = !dragged.is_empty();
        let dragging_plain_folders = dragged
            .iter()
            .any(|path| path.is_dir() && !is_app_bundle(path));
        let pointer = if external.is_empty() {
            ctx.input(|input| input.pointer.interact_pos())
        } else {
            // 外部拖动没有鼠标事件，需要持续重绘才能跟上高亮。
            ctx.request_repaint();
            (self.external_pointer)(ctx)
        };
        let hover_place = pointer.and_then(|pos| self.sidebar_item_at(pos));
        let over_favorites = pointer.is_some_and(|pos| self.favorites_rect.contains(pos));
        self.favorite_drop_index = None;
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(SIDEBAR_WIDTH)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.sidebar))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                self.sidebar_rect = full;
                drag_window(
                    ui,
                    Rect::from_min_size(full.min, vec2(full.width(), TOOLBAR_HEIGHT)),
                    "sidebar-drag",
                );
                let drop_rect =
                    Rect::from_min_max(pos2(full.left(), full.top() + TOOLBAR_HEIGHT), full.max);
                self.favorites_rect = drop_rect;
                if (dragging_plain_folders || dragging_favorite)
                    && over_favorites
                    && hover_place.is_none()
                {
                    ui.painter().rect_filled(drop_rect, 0.0, p.hover);
                }

                let mut y = full.top() + TOOLBAR_HEIGHT;
                label(
                    ui.painter(),
                    pos2(full.left() + 18.0, y + 8.0),
                    140.0,
                    i18n::t(i18n::Key::Favorites),
                    bold(11.0),
                    p.secondary,
                );
                y += 22.0;

                let list_rect =
                    Rect::from_min_max(pos2(full.left(), y), pos2(full.right(), full.bottom()));
                let mut list_ui = ui.new_child(egui::UiBuilder::new().max_rect(list_rect));
                list_ui.set_clip_rect(list_rect);
                self.sidebar_item_rects.clear();
                egui::ScrollArea::vertical()
                    .id_salt("favorites")
                    .auto_shrink([false, false])
                    .show(&mut list_ui, |ui| {
                        let height = (places.len() as f32 * 30.0).max(list_rect.height());
                        ui.set_min_size(vec2(full.width(), height));
                        let content = ui.max_rect();
                        let mut y = content.top();
                        for place in &places {
                            let rect = Rect::from_min_size(
                                pos2(full.left() + 10.0, y),
                                vec2(full.width() - 20.0, 28.0),
                            );
                            self.sidebar_item_rects.push((place.path.clone(), rect));
                            let response = ui.interact(
                                rect,
                                Id::new(("place", place.id.as_str())),
                                Sense::click_and_drag(),
                            );
                            let selected = same_place(&place.path, &current);
                            // 拖动期间 egui 不会把别的控件算作 hovered，按位置判断。
                            let drop_target =
                                dragging_items && pointer.is_some_and(|pos| rect.contains(pos));
                            if drop_target {
                                ui.painter().rect_filled(rect, 6.0, p.sidebar_selected);
                                ui.painter().rect_stroke(
                                    rect,
                                    6.0,
                                    Stroke::new(2.0_f32, p.accent),
                                    egui::StrokeKind::Inside,
                                );
                            } else if selected {
                                ui.painter().rect_filled(rect, 6.0, p.sidebar_selected);
                            } else if response.hovered() {
                                ui.painter().rect_filled(rect, 6.0, p.hover);
                            }
                            paint_place_icon(ui, &mut self.icons, place, rect, p);
                            label(
                                ui.painter(),
                                pos2(rect.left() + 34.0, rect.center().y),
                                rect.width() - 40.0,
                                &i18n::place_label(place),
                                regular(13.0),
                                p.text,
                            );
                            if response.clicked() {
                                actions.push(Action::Navigate(place.path.clone()));
                            }
                            if response.drag_started() {
                                DragAndDrop::set_payload(
                                    ui.ctx(),
                                    SidebarDrag {
                                        path: place.path.clone(),
                                        label: i18n::place_label(place),
                                    },
                                );
                            }
                            response.context_menu(|ui| {
                                ui.set_min_width(160.0);
                                if ui.button(i18n::t(i18n::Key::Open)).clicked() {
                                    actions.push(Action::Navigate(place.path.clone()));
                                    ui.close_menu();
                                }
                                if ui.button(i18n::t(i18n::Key::OpenInNewTab)).clicked() {
                                    actions.push(Action::OpenInNewTab(place.path.clone()));
                                    ui.close_menu();
                                }
                                if ui.button(i18n::t(i18n::Key::GetInfo)).clicked() {
                                    actions.push(Action::ShowInfoFor(vec![place.path.clone()]));
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button(i18n::t(i18n::Key::RemoveFromFavorites)).clicked() {
                                    actions.push(Action::RemoveFavorite(place.path.clone()));
                                    ui.close_menu();
                                }
                            });
                            y += 30.0;
                        }

                        let show_insert = over_favorites
                            && (dragging_favorite
                                || (dragging_plain_folders && hover_place.is_none()));
                        if show_insert {
                            if let Some(pos) = pointer {
                                let index = favorite_drop_index(pos, &self.sidebar_item_rects);
                                self.favorite_drop_index = Some(index);
                                let line_y = favorite_drop_line_y(index, &self.sidebar_item_rects);
                                ui.painter().hline(
                                    (full.left() + 12.0)..=(full.right() - 12.0),
                                    line_y,
                                    Stroke::new(2.0_f32, p.accent),
                                );
                            }
                        }
                    });

                ui.painter().vline(
                    full.right() - 0.5,
                    full.y_range(),
                    Stroke::new(1.0_f32, p.hairline),
                );
            });
    }

    fn finish_favorite_drag(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let pointer = ctx.input(|input| input.pointer.interact_pos());
        let released = ctx.input(|input| input.pointer.any_released());
        if released {
            if let Some(pos) = pointer {
                if let Some(dest) = self.sidebar_item_at(pos) {
                    if DragAndDrop::has_payload_of_type::<FolderDrag>(ctx) {
                        if let Some(payload) = DragAndDrop::take_payload::<FolderDrag>(ctx) {
                            actions.push(Action::MoveInto {
                                dest,
                                paths: payload.paths.clone(),
                            });
                        }
                    } else if DragAndDrop::has_payload_of_type::<SidebarDrag>(ctx) {
                        let index = self
                            .favorite_drop_index
                            .unwrap_or_else(|| favorite_drop_index(pos, &self.sidebar_item_rects));
                        if let Some(payload) = DragAndDrop::take_payload::<SidebarDrag>(ctx) {
                            actions.push(Action::MoveFavorite {
                                path: payload.path.clone(),
                                index,
                            });
                        }
                    }
                } else if self.favorites_rect.contains(pos) {
                    let index = self
                        .favorite_drop_index
                        .unwrap_or_else(|| favorite_drop_index(pos, &self.sidebar_item_rects));
                    if DragAndDrop::has_payload_of_type::<FolderDrag>(ctx) {
                        if let Some(payload) = DragAndDrop::take_payload::<FolderDrag>(ctx) {
                            actions.push(Action::AddFavorites {
                                paths: payload.paths.clone(),
                                index: Some(index),
                            });
                        }
                    } else if DragAndDrop::has_payload_of_type::<SidebarDrag>(ctx) {
                        if let Some(payload) = DragAndDrop::take_payload::<SidebarDrag>(ctx) {
                            actions.push(Action::MoveFavorite {
                                path: payload.path.clone(),
                                index,
                            });
                        }
                    }
                } else if !self.sidebar_rect.contains(pos)
                    && DragAndDrop::has_payload_of_type::<SidebarDrag>(ctx)
                {
                    if let Some(payload) = DragAndDrop::take_payload::<SidebarDrag>(ctx) {
                        actions.push(Action::RemoveFavorite(payload.path.clone()));
                    }
                }
            }
        }

        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            // egui 里的鼠标位置此时是拖动前的旧值或空值。
            if let Some(pos) = (self.external_pointer)(ctx).or(pointer) {
                if let Some(dest) = self.sidebar_item_at(pos) {
                    actions.push(Action::MoveInto {
                        dest,
                        paths: dropped,
                    });
                } else if self.favorites_rect.contains(pos) {
                    actions.push(Action::AddFavorites {
                        paths: dropped,
                        index: Some(favorite_drop_index(pos, &self.sidebar_item_rects)),
                    });
                }
            }
        }
    }

    fn sidebar_item_at(&self, pos: Pos2) -> Option<PathBuf> {
        self.sidebar_item_rects
            .iter()
            .find(|(_, rect)| rect.contains(pos))
            .map(|(path, _)| path.clone())
    }

    fn toolbar(&mut self, ctx: &egui::Context, p: Palette, actions: &mut Vec<Action>) {
        let title = self.folder_name(self.tabs.active().path());
        let tab = self.tabs.active();
        let (can_back, can_forward) = (tab.history.can_go_back(), tab.history.can_go_forward());
        let can_parent = tab.path().parent().is_some();
        let (show_hidden, sort_key, sort_dir) = (tab.show_hidden, tab.sort_key, tab.sort_dir);
        let path = tab.path().to_path_buf();
        let tab_id = tab.id;
        let has_tabs = self.tabs.tabs().len() > 1;
        let mut query = self
            .views
            .get(&tab_id)
            .map(|view| view.search_query.clone())
            .unwrap_or_default();
        let query_before = query.clone();
        let mut focus_search = self.focus_search;
        let mut search_focused = self.search_focused;
        let mut search_blur = self.search_blur;
        #[cfg(test)]
        let mut search_field_rect = self.search_rect;
        let icons = &mut self.icons;

        egui::TopBottomPanel::top("toolbar")
            .exact_height(TOOLBAR_HEIGHT)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.toolbar))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                drag_window(ui, full, "toolbar-drag");
                let y = full.center().y;
                let slot = |x: f32| Rect::from_center_size(pos2(x, y), vec2(36.0, 36.0));
                let back = slot(full.left() + 30.0);
                let forward = slot(back.center().x + 36.0);
                let parent = slot(forward.center().x + 44.0);
                raised_surface(ui, p, back.union(forward));
                raised_surface(ui, p, parent);
                for (rect, symbol, enabled, tip, action) in [
                    (
                        back,
                        "chevron.left",
                        can_back,
                        i18n::t(i18n::Key::Back),
                        Action::Back,
                    ),
                    (
                        forward,
                        "chevron.right",
                        can_forward,
                        i18n::t(i18n::Key::Forward),
                        Action::Forward,
                    ),
                    (
                        parent,
                        "arrow.up",
                        can_parent,
                        i18n::t(i18n::Key::Parent),
                        Action::Parent,
                    ),
                ] {
                    if icon_button(ui, icons, p, rect, symbol, enabled, tip).clicked() {
                        actions.push(action);
                    }
                }

                // 多标签时把新建按钮移到标签栏末尾，避免出现两个加号。
                let last = slot(full.right() - 30.0);
                let settings = last;
                let plus = slot(settings.center().x - 36.0);
                let terminal = if has_tabs {
                    plus
                } else {
                    slot(plus.center().x - 36.0)
                };
                let visibility = slot(terminal.center().x - 44.0);
                let sort_rect = slot(visibility.center().x - 36.0);
                raised_surface(ui, p, sort_rect.union(visibility));
                if has_tabs {
                    raised_surface(ui, p, terminal.union(settings));
                } else {
                    raised_surface(ui, p, terminal.union(plus));
                    raised_surface(ui, p, settings);
                }
                let search_right = sort_rect.left() - 10.0;
                let search_width = 176.0_f32.min((search_right - parent.right() - 80.0).max(120.0));
                let search_rect = Rect::from_center_size(
                    pos2(search_right - search_width / 2.0, y),
                    vec2(search_width, 28.0),
                );
                let x = parent.right() + 14.0;
                label(
                    ui.painter(),
                    pos2(x, y),
                    search_rect.left() - 12.0 - x,
                    &title,
                    bold(16.0),
                    p.text,
                );
                draw_search_field(
                    ui,
                    icons,
                    p,
                    search_rect,
                    &mut query,
                    &mut focus_search,
                    &mut search_focused,
                    &mut search_blur,
                    #[cfg(test)]
                    &mut search_field_rect,
                    actions,
                );

                if icon_button(
                    ui,
                    icons,
                    p,
                    terminal,
                    "terminal",
                    true,
                    i18n::t(i18n::Key::OpenTerminalHere),
                )
                .clicked()
                {
                    actions.push(Action::Terminal(path));
                }
                if !has_tabs
                    && icon_button(ui, icons, p, plus, "plus", true, i18n::t(i18n::Key::NewTab))
                        .clicked()
                {
                    actions.push(Action::NewTab);
                }
                if icon_button(
                    ui,
                    icons,
                    p,
                    settings,
                    "gearshape",
                    true,
                    i18n::t(i18n::Key::Settings),
                )
                .clicked()
                {
                    actions.push(Action::ToggleSettings);
                }
                let (eye, tip) = if show_hidden {
                    ("eye.fill", i18n::t(i18n::Key::HideHidden))
                } else {
                    ("eye.slash", i18n::t(i18n::Key::ShowHidden))
                };
                if icon_button(ui, icons, p, visibility, eye, true, tip).clicked() {
                    actions.push(Action::ToggleHidden);
                }
                let sort = icon_button(
                    ui,
                    icons,
                    p,
                    sort_rect,
                    "arrow.up.arrow.down",
                    true,
                    i18n::t(i18n::Key::Sort),
                );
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
                            (SortKey::Name, i18n::t(i18n::Key::Name)),
                            (SortKey::Modified, i18n::t(i18n::Key::Modified)),
                            (SortKey::Size, i18n::t(i18n::Key::Size)),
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

                if !has_tabs {
                    ui.painter().hline(
                        full.x_range(),
                        full.bottom() - 0.5,
                        Stroke::new(1.0_f32, p.hairline),
                    );
                }
            });
        self.focus_search = focus_search;
        self.search_focused = search_focused;
        self.search_blur = search_blur;
        #[cfg(test)]
        {
            self.search_rect = search_field_rect;
        }
        if query != query_before {
            actions.push(Action::SetSearch(query));
        }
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
            .frame(Frame::new().fill(p.toolbar))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                let add = Rect::from_center_size(
                    pos2(full.right() - 30.0, full.center().y - 2.0),
                    vec2(28.0, 28.0),
                );
                let mut strip = full;
                strip.min.x += 12.0;
                strip.max.x = add.left() - 8.0;
                let count = tabs.len() as f32;
                let step = ((strip.width() + TAB_GAP) / count).max(MIN_TAB_WIDTH + TAB_GAP);
                // 只在切换标签或布局变化时跟随选中项，避免打断手动滚动。
                let reveal = ctx.data_mut(|data| {
                    let last = data.get_temp_mut_or_default::<Option<(TabId, usize, f32)>>(
                        Id::new("tab-layout"),
                    );
                    let key = (active, tabs.len(), strip.width());
                    last.replace(key) != Some(key)
                });
                let mut strip_ui = ui.new_child(egui::UiBuilder::new().max_rect(strip));
                strip_ui.style_mut().always_scroll_the_only_direction = true;
                egui::ScrollArea::horizontal()
                    .id_salt("tab-scroll")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(&mut strip_ui, |ui| {
                        ui.set_min_size(vec2(step * count - TAB_GAP, strip.height()));
                        let start = ui.max_rect().left();
                        for (index, (id, title)) in tabs.iter().enumerate() {
                            let rect = Rect::from_min_size(
                                pos2(start + step * index as f32, add.top()),
                                vec2(step - TAB_GAP, add.height()),
                            );
                            if reveal && *id == active {
                                ui.scroll_to_rect(rect, None);
                            }
                            if !ui.is_rect_visible(rect) {
                                continue;
                            }
                            actions.extend(tab_button(
                                ui,
                                icons,
                                p,
                                rect,
                                *id,
                                title,
                                *id == active,
                            ));
                        }
                    });

                raised_surface(ui, p, add);
                if icon_button(ui, icons, p, add, "plus", true, i18n::t(i18n::Key::NewTab))
                    .clicked()
                {
                    actions.push(Action::NewTab);
                }
                ui.painter().hline(
                    full.x_range(),
                    full.bottom() - 0.5,
                    Stroke::new(1.0_f32, p.hairline),
                );
            });
    }

    fn path_bar(&mut self, ctx: &egui::Context, p: Palette, actions: &mut Vec<Action>) {
        let tab = self.tabs.active();
        let view = self.views.get(&tab.id);
        let count = view.map(|view| view.visible.len()).unwrap_or(0);
        let selected = tab.selection.len();
        let searching = view.is_some_and(|view| view.search_active() && view.searching);
        let mut summary = if searching && count == 0 {
            i18n::t(i18n::Key::Searching).to_string()
        } else if view.is_some_and(|view| view.loading && count == 0) {
            i18n::t(i18n::Key::Loading).to_string()
        } else if selected > 0 {
            i18n::selected_count(selected, count)
        } else {
            i18n::items_count(count)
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
                    .on_hover_text(i18n::t(i18n::Key::EditPathHint));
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
        let search_active = view.is_some_and(crate::app::TabView::search_active);
        let searching = view.is_some_and(|view| view.searching);
        let root = tab.path().to_path_buf();
        let focused = ctx.input(|input| input.focused);
        let cut_paths = self.cut_paths.clone();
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

                if search_active && entries.is_empty() {
                    empty_search_state(ui, icons, p, searching);
                    return;
                }

                let body =
                    Rect::from_min_max(pos2(full.left(), full.top() + HEADER_HEIGHT), full.max);
                let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body));
                body_ui.set_clip_rect(body);
                egui::ScrollArea::vertical()
                    // 每个标签、每个目录、每次搜索各记各的滚动位置。
                    .id_salt((tab.id.0, tab.path(), search_active))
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
                            if ui.button(i18n::t(i18n::Key::NewTabMenu)).clicked() {
                                actions.push(Action::NewTab);
                                ui.close_menu();
                            }
                            if ui.button(i18n::t(i18n::Key::OpenInTerminal)).clicked() {
                                actions.push(Action::Terminal(here.clone()));
                                ui.close_menu();
                            }
                            if ui.button(i18n::t(i18n::Key::GetInfo)).clicked() {
                                actions.push(Action::ShowInfoFor(vec![here.clone()]));
                                ui.close_menu();
                            }
                            if ui.button(i18n::t(i18n::Key::Paste)).clicked() {
                                actions.push(Action::PasteFiles);
                                ui.close_menu();
                            }
                            if ui.button(i18n::t(i18n::Key::CopyPath)).clicked() {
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
                            let response = ui.interact(
                                rect,
                                Id::new(("row", &entry.path)),
                                Sense::click_and_drag(),
                            );
                            let selected = tab.selection.is_selected(&entry.path);
                            if selected {
                                let fill = if focused {
                                    p.selection
                                } else {
                                    p.selection_inactive
                                };
                                ui.painter().rect_filled(rect, 5.0, fill);
                            }
                            let display_name = if search_active {
                                relative_display(&root, &entry.path)
                            } else {
                                entry.name.clone()
                            };
                            columns.row(
                                ui,
                                icons,
                                p,
                                rect,
                                entry,
                                &display_name,
                                selected && focused,
                                cut_paths.contains(&entry.path),
                            );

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
                            if response.drag_started() {
                                let items = items_for_drag(
                                    entry,
                                    selected,
                                    tab.selection.len(),
                                    entries,
                                    |path| tab.selection.is_selected(path),
                                );
                                if !items.is_empty() {
                                    if !selected {
                                        actions.push(Action::Click {
                                            index,
                                            command: false,
                                            shift: false,
                                        });
                                    }
                                    let label = drag_label(&items);
                                    DragAndDrop::set_payload(
                                        ui.ctx(),
                                        FolderDrag {
                                            paths: items
                                                .into_iter()
                                                .map(|(path, _)| path)
                                                .collect(),
                                            label,
                                        },
                                    );
                                }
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
                                if ui.button(i18n::t(i18n::Key::Open)).clicked() {
                                    actions.push(Action::Open(entry.clone()));
                                    ui.close_menu();
                                }
                                if entry.is_dir()
                                    && ui.button(i18n::t(i18n::Key::OpenInNewTab)).clicked()
                                {
                                    let paths = if selected && tab.selection.len() > 1 {
                                        tab.selection.selected_paths()
                                    } else {
                                        vec![entry.path.clone()]
                                    };
                                    for path in paths {
                                        actions.push(Action::OpenInNewTab(path));
                                    }
                                    ui.close_menu();
                                }
                                if ui.button(i18n::t(i18n::Key::OpenInTerminal)).clicked() {
                                    actions.push(Action::Terminal(entry.path.clone()));
                                    ui.close_menu();
                                }
                                if search_active
                                    && ui
                                        .button(i18n::t(i18n::Key::ShowInEnclosingFolder))
                                        .clicked()
                                {
                                    actions.push(Action::Reveal(entry.path.clone()));
                                    ui.close_menu();
                                }
                                if ui.button(i18n::t(i18n::Key::GetInfo)).clicked() {
                                    let paths = if selected && tab.selection.len() > 1 {
                                        tab.selection.selected_paths()
                                    } else {
                                        vec![entry.path.clone()]
                                    };
                                    actions.push(Action::ShowInfoFor(paths));
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button(i18n::t(i18n::Key::Copy)).clicked() {
                                    actions.push(Action::CopyFiles);
                                    ui.close_menu();
                                }
                                if ui.button(i18n::t(i18n::Key::Cut)).clicked() {
                                    actions.push(Action::CutFiles);
                                    ui.close_menu();
                                }
                                if ui.button(i18n::t(i18n::Key::Paste)).clicked() {
                                    actions.push(Action::PasteFiles);
                                    ui.close_menu();
                                }
                                if ui.button(i18n::t(i18n::Key::MoveToTrash)).clicked() {
                                    actions.push(Action::TrashSelected);
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button(i18n::t(i18n::Key::CopyPath)).clicked() {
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
            (
                SortKey::Name,
                i18n::t(i18n::Key::Name),
                self.full.left(),
                self.date_x,
            ),
            (
                SortKey::Modified,
                i18n::t(i18n::Key::Modified),
                self.date_x,
                self.size_x,
            ),
            (
                SortKey::Size,
                i18n::t(i18n::Key::Size),
                self.size_x,
                self.full.right(),
            ),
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
        display_name: &str,
        highlighted: bool,
        cut: bool,
    ) {
        let y = rect.center().y;
        let (mut name_color, detail_color) = if highlighted {
            (Color32::WHITE, Color32::WHITE)
        } else {
            (p.text, p.secondary)
        };
        let mut tint = Color32::WHITE;
        if entry.hidden || cut {
            name_color = name_color.gamma_multiply(0.55);
            tint = tint.gamma_multiply(0.55);
        }
        let icon = Rect::from_center_size(pos2(rect.left() + 18.0, y), vec2(16.0, 16.0));
        paint_file_icon(ui, icons, &entry.path, entry.is_dir(), icon, tint);
        label(
            ui.painter(),
            pos2(rect.left() + 32.0, y),
            self.date_x - rect.left() - 44.0,
            display_name,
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

fn draw_search_field(
    ui: &mut egui::Ui,
    icons: &mut Icons,
    p: Palette,
    rect: Rect,
    query: &mut String,
    focus_search: &mut bool,
    search_focused: &mut bool,
    search_blur: &mut bool,
    #[cfg(test)] search_rect: &mut Rect,
    actions: &mut Vec<Action>,
) {
    #[cfg(test)]
    {
        *search_rect = rect;
    }
    ui.painter().rect(
        rect,
        8.0,
        p.raised,
        Stroke::new(1.0_f32, p.hairline),
        egui::StrokeKind::Inside,
    );
    paint_symbol(
        ui,
        icons,
        "magnifyingglass",
        pos2(rect.left() + 14.0, rect.center().y),
        14.0,
        p.secondary,
    );
    let clear =
        Rect::from_center_size(pos2(rect.right() - 12.0, rect.center().y), vec2(16.0, 16.0));
    let text_rect = Rect::from_min_max(
        pos2(rect.left() + 26.0, rect.top() + 3.0),
        pos2(
            if query.is_empty() {
                rect.right() - 8.0
            } else {
                clear.left() - 2.0
            },
            rect.bottom() - 3.0,
        ),
    );
    let mut field = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
    let response = field.add(
        egui::TextEdit::singleline(query)
            .id(Id::new("search-edit"))
            .font(regular(12.5))
            .hint_text(i18n::t(i18n::Key::Search))
            .desired_width(text_rect.width())
            .frame(false),
    );
    if *focus_search {
        response.request_focus();
        *focus_search = false;
    }
    if *search_blur {
        response.surrender_focus();
        *search_blur = false;
    }
    *search_focused = response.has_focus();
    if !query.is_empty() {
        let button = ui.interact(clear, Id::new("search-clear"), Sense::click());
        if button.hovered() {
            ui.painter().circle_filled(clear.center(), 8.0, p.hover);
        }
        paint_symbol(ui, icons, "xmark", clear.center(), 10.0, p.secondary);
        if button.clicked() {
            actions.push(Action::ClearSearch);
        }
    }
    response.on_hover_text(i18n::t(i18n::Key::SearchHint));
}

fn empty_search_state(ui: &mut egui::Ui, icons: &mut Icons, p: Palette, searching: bool) {
    let body = Rect::from_min_max(
        pos2(ui.max_rect().left(), ui.max_rect().top() + HEADER_HEIGHT),
        ui.max_rect().max,
    );
    let center = body.center();
    let (symbol, title) = if searching {
        ("magnifyingglass", i18n::t(i18n::Key::Searching))
    } else {
        ("magnifyingglass", i18n::t(i18n::Key::NoSearchResults))
    };
    paint_symbol(
        ui,
        icons,
        symbol,
        center - vec2(0.0, 18.0),
        36.0,
        p.tertiary,
    );
    ui.painter().text(
        center + vec2(0.0, 16.0),
        Align2::CENTER_CENTER,
        title,
        bold(14.0),
        p.secondary,
    );
}

fn error_state(ui: &mut egui::Ui, icons: &mut Icons, p: Palette, error: &str) {
    let center = ui.max_rect().center();
    let denied = error.contains("Permission denied") || error.contains("Operation not permitted");
    let (symbol, title) = if denied {
        ("lock.fill", i18n::t(i18n::Key::PermissionDenied))
    } else {
        (
            "exclamationmark.triangle",
            i18n::t(i18n::Key::CannotOpenFolder),
        )
    };
    paint_symbol(
        ui,
        icons,
        symbol,
        center - vec2(0.0, 36.0),
        40.0,
        p.tertiary,
    );
    let painter = ui.painter();
    painter.text(
        center,
        Align2::CENTER_CENTER,
        title,
        bold(14.0),
        p.secondary,
    );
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

fn favorite_drop_index(pos: Pos2, items: &[(PathBuf, Rect)]) -> usize {
    for (index, (_, rect)) in items.iter().enumerate() {
        if pos.y < rect.center().y {
            return index;
        }
    }
    items.len()
}

fn favorite_drop_line_y(index: usize, items: &[(PathBuf, Rect)]) -> f32 {
    if items.is_empty() {
        return 0.0;
    }
    if index == 0 {
        items[0].1.top() - 1.0
    } else if index >= items.len() {
        items[items.len() - 1].1.bottom() + 1.0
    } else {
        (items[index - 1].1.bottom() + items[index].1.top()) / 2.0
    }
}

#[derive(Clone)]
struct FolderDrag {
    paths: Vec<PathBuf>,
    label: String,
}

#[derive(Clone)]
struct SidebarDrag {
    path: PathBuf,
    label: String,
}

fn items_for_drag(
    entry: &DirEntry,
    selected: bool,
    selection_len: usize,
    entries: &[DirEntry],
    is_selected: impl Fn(&std::path::Path) -> bool,
) -> Vec<(PathBuf, String)> {
    if selected && selection_len > 1 {
        entries
            .iter()
            .filter(|item| is_selected(&item.path))
            .map(|item| (item.path.clone(), item.name.clone()))
            .collect()
    } else {
        vec![(entry.path.clone(), entry.name.clone())]
    }
}

fn drag_label(items: &[(PathBuf, String)]) -> String {
    if items.len() == 1 {
        return items[0].1.clone();
    }
    if items
        .iter()
        .all(|(path, _)| path.is_dir() && !is_app_bundle(path))
    {
        i18n::folders_count(items.len())
    } else {
        i18n::items_count(items.len())
    }
}

fn paint_place_icon(
    ui: &egui::Ui,
    icons: &mut Icons,
    place: &looknest_fs::Place,
    rect: Rect,
    p: Palette,
) {
    let center = pos2(rect.left() + 17.0, rect.center().y);
    // 和 Finder 侧栏同一组单色图标。
    let mut symbol = match place.id.as_str() {
        "home" => "house",
        "applications" => "appstore",
        "desktop" => "menubar.dock.rectangle",
        "documents" => "doc",
        "downloads" => "arrow.down.circle",
        _ => "folder",
    };
    // `appstore` 是系统私有符号，取不到时退回普通文件夹。
    if icons.symbol(ui.ctx(), symbol).is_none() {
        symbol = "folder";
    }
    paint_symbol(ui, icons, symbol, center, SYMBOL_BOX, p.accent);
}

fn paint_drag_preview(ctx: &egui::Context, p: Palette, icons: &mut Icons) {
    let Some(pointer) = ctx.input(|input| input.pointer.interact_pos()) else {
        return;
    };
    let preview = DragAndDrop::payload::<FolderDrag>(ctx)
        .map(|payload| {
            let path = payload.paths.first().cloned();
            let is_dir = path
                .as_ref()
                .is_some_and(|path| path.is_dir() && !is_app_bundle(path));
            (path, payload.label.clone(), is_dir)
        })
        .or_else(|| {
            DragAndDrop::payload::<SidebarDrag>(ctx)
                .map(|payload| (Some(payload.path.clone()), payload.label.clone(), true))
        });
    let Some((path, label, is_dir)) = preview else {
        return;
    };
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("favorite-drag")));
    let text = layout(&painter, 160.0, &label, regular(12.5), p.text);
    let size = vec2(text.size().x + 36.0, 26.0);
    let rect = Rect::from_min_size(pointer + vec2(12.0, 12.0), size);
    painter.rect(
        rect,
        6.0,
        p.raised,
        Stroke::new(1.0_f32, p.hairline),
        egui::StrokeKind::Inside,
    );
    if let Some(path) = path {
        if let Some(texture) = icons.file(ctx, &path, is_dir) {
            let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            painter.image(
                texture,
                Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(16.0, 16.0)),
                uv,
                Color32::WHITE,
            );
        }
    }
    painter.galley(
        pos2(rect.left() + 26.0, rect.center().y - text.size().y / 2.0),
        text,
        p.text,
    );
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

/// 工具栏按钮组和当前标签使用同一个浮起的圆角底座。
fn raised_surface(ui: &egui::Ui, p: Palette, rect: Rect) {
    let painter = ui.painter();
    let radius = (rect.height() / 2.0) as u8;
    let shadow = egui::epaint::Shadow {
        offset: [0, 1],
        blur: 5,
        spread: 0,
        color: p.shadow,
    };
    painter.add(shadow.as_shape(rect, radius));
    painter.rect(
        rect,
        radius,
        p.raised,
        Stroke::new(0.5_f32, p.shadow),
        egui::StrokeKind::Outside,
    );
    let top = Rect::from_min_max(rect.min, rect.right_center());
    painter.with_clip_rect(top).rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, p.highlight),
        egui::StrokeKind::Inside,
    );
}

fn tab_button(
    ui: &egui::Ui,
    icons: &mut Icons,
    p: Palette,
    rect: Rect,
    id: TabId,
    title: &str,
    active: bool,
) -> Option<Action> {
    let response = ui.interact(rect, Id::new(("tab", id.0)), Sense::click());
    let hovered = ui.rect_contains_pointer(rect);
    if active {
        raised_surface(ui, p, rect);
    } else {
        let hover = ui.ctx().animate_bool_with_time(response.id, hovered, 0.12);
        let fill = p.tab_idle.lerp_to_gamma(p.text, 0.07 * hover);
        ui.painter().rect_filled(rect, 14, fill);
    }

    // 为关闭按钮对称留白，悬停时标题不会左右跳动。
    let color = if active { p.text } else { p.secondary };
    let galley = layout(
        ui.painter(),
        rect.width() - 76.0,
        title,
        regular(12.5),
        color,
    );
    if galley.elided {
        response.clone().on_hover_text(title);
    }
    let pos = rect.center() - galley.size() / 2.0 + vec2(10.0, 0.0);
    paint_symbol(
        ui,
        icons,
        "folder.fill",
        pos2(pos.x - 13.0, rect.center().y),
        16.0,
        if active { p.accent } else { p.secondary },
    );
    ui.painter().galley(pos, galley, color);

    if hovered {
        let close =
            Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), vec2(20.0, 20.0));
        let button = ui.interact(close, Id::new(("tab-close", id.0)), Sense::click());
        if button.hovered() {
            let fill = if active { p.raised } else { p.tab_idle };
            ui.painter()
                .rect_filled(close, 10, fill.lerp_to_gamma(p.text, 0.16));
        }
        paint_symbol(ui, icons, "xmark", close.center(), 13.0, color);
        if button.clicked() || button.middle_clicked() {
            return Some(Action::CloseTab(Some(id)));
        }
    }
    if response.middle_clicked() {
        Some(Action::CloseTab(Some(id)))
    } else if response.clicked() {
        Some(Action::ActivateTab(id))
    } else {
        None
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
    let response = ui.interact(rect, ui.make_persistent_id(symbol), sense);
    let pressed = enabled && response.is_pointer_button_down_on();
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, enabled && response.hovered(), 0.1);
    let strength = if pressed { 2.0 } else { hover };
    ui.painter().circle_filled(
        rect.center(),
        rect.height() / 2.0 - 2.0,
        p.raised.lerp_to_gamma(p.text, 0.08 * strength),
    );
    let color = if !enabled {
        p.raised.lerp_to_gamma(p.text, 0.35)
    } else if symbol == "eye.fill" {
        p.accent
    } else {
        p.text
    };
    let center = rect.center() + vec2(0.0, if pressed { 1.0 } else { 0.0 });
    let size = if rect.height() < 32.0 { 19.0 } else { 23.0 };
    if enabled && !pressed {
        paint_symbol(ui, icons, symbol, center + vec2(0.0, 1.0), size, p.shadow);
    }
    paint_symbol(ui, icons, symbol, center, size, color);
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
