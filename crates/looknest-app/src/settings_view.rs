//! 设置弹窗：主题预览卡片、恢复会话和默认文件浏览器开关。

use crate::app::{Action, LooknestApp};
use crate::i18n;
use crate::settings::ThemeChoice;
use crate::theme::{bold, palette, regular, Palette};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, Frame, Id, Rect, Sense, Stroke, StrokeKind,
    WidgetInfo, WidgetType,
};

const WIDTH: f32 = 440.0;
const PADDING: f32 = 20.0;
const HEADER: f32 = 52.0;
const PREVIEW_HEIGHT: f32 = 76.0;
const TILE_GAP: f32 = 14.0;
const SWITCH: egui::Vec2 = egui::Vec2::new(38.0, 22.0);

impl LooknestApp {
    pub fn settings_panel(&mut self, ctx: &egui::Context, p: Palette, actions: &mut Vec<Action>) {
        if !self.settings_open {
            return;
        }
        let frame = Frame::new()
            .fill(p.toolbar)
            .stroke(Stroke::new(1.0_f32, p.hairline))
            .corner_radius(CornerRadius::same(14))
            .shadow(egui::epaint::Shadow {
                offset: [0, 12],
                blur: 36,
                spread: 0,
                color: Color32::from_black_alpha(80),
            });
        let response = egui::Modal::new(Id::new("settings-modal"))
            .backdrop_color(Color32::from_black_alpha(
                if ctx.style().visuals.dark_mode {
                    120
                } else {
                    60
                },
            ))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(WIDTH);
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                header(ui, p, actions);
                section_title(ui, p, i18n::t(i18n::Key::Theme));
                self.theme_tiles(ui, p, actions);
                ui.add_space(20.0);
                section_title(ui, p, i18n::t(i18n::Key::General));
                self.restore_session_card(ui, p, actions);
                ui.add_space(10.0);
                self.default_browser_card(ui, p, actions);
                ui.add_space(PADDING);
            });
        if response.should_close() {
            actions.push(Action::CloseSettings);
        }
    }

    fn theme_tiles(&self, ui: &mut egui::Ui, p: Palette, actions: &mut Vec<Action>) {
        let (row, _) = ui.allocate_exact_size(vec2(WIDTH, PREVIEW_HEIGHT + 26.0), Sense::hover());
        let width = (WIDTH - PADDING * 2.0 - TILE_GAP * 2.0) / 3.0;
        let choices = [
            (ThemeChoice::System, i18n::Key::ThemeSystem),
            (ThemeChoice::Light, i18n::Key::ThemeLight),
            (ThemeChoice::Dark, i18n::Key::ThemeDark),
        ];
        for (index, (choice, key)) in choices.into_iter().enumerate() {
            let left = row.left() + PADDING + index as f32 * (width + TILE_GAP);
            let tile = Rect::from_min_size(pos2(left, row.top()), vec2(width, row.height()));
            let preview = Rect::from_min_size(tile.min, vec2(width, PREVIEW_HEIGHT));
            let selected = self.settings.theme == choice;
            let response = ui.interact(
                tile,
                Id::new(("theme-tile", choice.as_str())),
                Sense::click(),
            );
            response.widget_info(|| {
                WidgetInfo::selected(WidgetType::RadioButton, true, selected, i18n::t(key))
            });

            let painter = ui.painter();
            match choice {
                ThemeChoice::Light => paint_preview(painter, preview, palette(false)),
                ThemeChoice::Dark => paint_preview(painter, preview, palette(true)),
                ThemeChoice::System => {
                    paint_preview(painter, preview, palette(false));
                    let right =
                        Rect::from_min_max(pos2(preview.center().x, preview.top()), preview.max);
                    paint_preview(&painter.with_clip_rect(right), preview, palette(true));
                }
            }
            painter.rect_stroke(
                preview,
                CornerRadius::same(8),
                Stroke::new(1.0_f32, p.hairline),
                StrokeKind::Inside,
            );
            if selected || response.hovered() {
                let color = if selected { p.accent } else { p.tertiary };
                painter.rect_stroke(
                    preview.expand(2.0),
                    CornerRadius::same(10),
                    Stroke::new(2.5_f32, color),
                    StrokeKind::Outside,
                );
            }
            painter.text(
                pos2(tile.center().x, preview.bottom() + 16.0),
                Align2::CENTER_CENTER,
                i18n::t(key),
                if selected { bold(12.5) } else { regular(12.5) },
                if selected { p.text } else { p.secondary },
            );
            if response.clicked() {
                actions.push(Action::SetTheme(choice));
            }
        }
    }

    fn restore_session_card(&self, ui: &mut egui::Ui, p: Palette, actions: &mut Vec<Action>) {
        let enabled = self.settings.restore_session;
        if setting_card(
            ui,
            p,
            i18n::t(i18n::Key::RestoreSession),
            i18n::t(i18n::Key::RestoreSessionHint),
            "restore-session-toggle",
            enabled,
            true,
        ) {
            actions.push(Action::SetRestoreSession(!enabled));
        }
    }

    fn default_browser_card(&self, ui: &mut egui::Ui, p: Palette, actions: &mut Vec<Action>) {
        let enabled = self.settings.default_browser;
        let available = enabled || !crate::default_browser::needs_app_bundle();
        if setting_card(
            ui,
            p,
            i18n::t(i18n::Key::DefaultBrowser),
            i18n::t(i18n::Key::DefaultBrowserHint),
            "default-browser-toggle",
            enabled,
            available,
        ) {
            actions.push(Action::SetDefaultBrowser(!enabled));
        }

        if let Some(error) = &self.settings_error {
            footnote(ui, error, Color32::from_rgb(235, 87, 87));
        } else if !available {
            footnote(
                ui,
                i18n::t(i18n::Key::DefaultBrowserNeedsBundle),
                p.secondary,
            );
        } else if enabled {
            footnote(
                ui,
                i18n::t(i18n::Key::DefaultBrowserRestartHint),
                p.secondary,
            );
        }
    }
}

fn header(ui: &mut egui::Ui, p: Palette, actions: &mut Vec<Action>) {
    let (row, _) = ui.allocate_exact_size(vec2(WIDTH, HEADER), Sense::hover());
    ui.painter().text(
        pos2(row.left() + PADDING, row.center().y),
        Align2::LEFT_CENTER,
        i18n::t(i18n::Key::Settings),
        bold(16.0),
        p.text,
    );
    let close = Rect::from_center_size(
        pos2(row.right() - PADDING - 11.0, row.center().y),
        vec2(22.0, 22.0),
    );
    let response = ui.interact(close, Id::new("settings-close"), Sense::click());
    response
        .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, i18n::t(i18n::Key::Close)));
    let painter = ui.painter();
    let strength = if response.hovered() { 0.18 } else { 0.08 };
    painter.circle_filled(
        close.center(),
        11.0,
        p.toolbar.lerp_to_gamma(p.text, strength),
    );
    let stroke = Stroke::new(1.5_f32, p.secondary);
    for (dx, dy) in [(3.5, 3.5), (3.5, -3.5)] {
        painter.line_segment(
            [close.center() - vec2(dx, dy), close.center() + vec2(dx, dy)],
            stroke,
        );
    }
    if response.clicked() {
        actions.push(Action::CloseSettings);
    }
}

fn section_title(ui: &mut egui::Ui, p: Palette, text: &str) {
    let (row, _) = ui.allocate_exact_size(vec2(WIDTH, 26.0), Sense::hover());
    ui.painter().text(
        pos2(row.left() + PADDING, row.top() + 8.0),
        Align2::LEFT_CENTER,
        text,
        bold(12.0),
        p.secondary,
    );
}

fn setting_card(
    ui: &mut egui::Ui,
    p: Palette,
    title_text: &str,
    hint_text: &str,
    toggle_id: &str,
    on: bool,
    enabled: bool,
) -> bool {
    const INSET: f32 = 14.0;
    let text_width = WIDTH - PADDING * 2.0 - INSET * 3.0 - SWITCH.x;
    let title = ui
        .painter()
        .layout(title_text.to_owned(), regular(13.0), p.text, text_width);
    let hint = ui
        .painter()
        .layout(hint_text.to_owned(), regular(11.5), p.secondary, text_width);
    let height = INSET * 2.0 + title.size().y + 4.0 + hint.size().y;
    let (row, _) = ui.allocate_exact_size(vec2(WIDTH, height), Sense::hover());
    let card = row.shrink2(vec2(PADDING, 0.0));
    ui.painter().rect(
        card,
        CornerRadius::same(10),
        p.content,
        Stroke::new(1.0_f32, p.hairline),
        StrokeKind::Inside,
    );
    let origin = card.min + vec2(INSET, INSET);
    let hint_pos = origin + vec2(0.0, title.size().y + 4.0);
    ui.painter().galley(origin, title, p.text);
    ui.painter().galley(hint_pos, hint, p.secondary);

    let switch = Rect::from_center_size(
        pos2(card.right() - INSET - SWITCH.x / 2.0, card.center().y),
        SWITCH,
    );
    toggle(ui, p, switch, toggle_id, title_text, on, enabled)
}

fn footnote(ui: &mut egui::Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout(
        text.to_owned(),
        regular(11.5),
        color,
        WIDTH - PADDING * 2.0 - 28.0,
    );
    let (row, _) = ui.allocate_exact_size(vec2(WIDTH, galley.size().y + 8.0), Sense::hover());
    ui.painter()
        .galley(row.min + vec2(PADDING + 14.0, 8.0), galley, color);
}

/// macOS 风格的开关。返回是否被点击。
fn toggle(
    ui: &mut egui::Ui,
    p: Palette,
    rect: Rect,
    toggle_id: &str,
    label: &str,
    on: bool,
    enabled: bool,
) -> bool {
    let id = Id::new(toggle_id);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, on, label));
    let progress = ui.ctx().animate_bool_with_time(id, on, 0.15);
    let off = p.content.lerp_to_gamma(p.text, 0.22);
    let mut track = off.lerp_to_gamma(p.accent, progress);
    let mut knob = Color32::WHITE;
    if !enabled {
        track = track.gamma_multiply(0.5);
        knob = knob.gamma_multiply(0.6);
    }
    let radius = rect.height() / 2.0;
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(radius as u8), track);
    let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), progress);
    let center = pos2(x, rect.center().y);
    painter.circle_filled(center + vec2(0.0, 1.0), radius - 2.0, p.shadow);
    painter.circle_filled(center, radius - 2.0, knob);
    response.clicked()
}

/// 主题卡片里的迷你窗口：侧栏、红绿灯和几行内容。
fn paint_preview(painter: &egui::Painter, rect: Rect, p: Palette) {
    painter.rect_filled(rect, CornerRadius::same(8), p.content);
    let sidebar = Rect::from_min_size(rect.min, vec2(rect.width() * 0.3, rect.height()));
    let left_corners = CornerRadius {
        nw: 8,
        sw: 8,
        ne: 0,
        se: 0,
    };
    painter.rect_filled(sidebar, left_corners, p.sidebar);
    for (index, color) in [(255, 95, 87), (254, 188, 46), (40, 200, 64)]
        .into_iter()
        .enumerate()
    {
        let (r, g, b) = color;
        painter.circle_filled(
            rect.min + vec2(8.0 + index as f32 * 7.0, 9.0),
            2.2,
            Color32::from_rgb(r, g, b),
        );
    }
    let bar = |min: egui::Pos2, width: f32, color: Color32| {
        painter.rect_filled(
            Rect::from_min_size(min, vec2(width, 5.0)),
            CornerRadius::same(2),
            color,
        );
    };
    for index in 0..3 {
        let y = 22.0 + index as f32 * 11.0;
        bar(rect.min + vec2(7.0, y), sidebar.width() - 14.0, p.tertiary);
    }
    let x = sidebar.right() + 8.0;
    let full = rect.right() - x - 8.0;
    bar(pos2(x, rect.top() + 7.0), full * 0.4, p.secondary);
    for (index, share) in [1.0, 0.8, 0.9, 0.65].into_iter().enumerate() {
        let y = rect.top() + 22.0 + index as f32 * 12.0;
        let color = if index == 1 { p.accent } else { p.tertiary };
        bar(pos2(x, y), full * share, color);
    }
}
