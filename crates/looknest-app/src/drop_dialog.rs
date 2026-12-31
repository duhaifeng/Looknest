//! 拖放遇到同名项时的询问弹窗：停止、保留两者、替换。

use crate::app::{Action, LooknestApp};
use crate::i18n;
use crate::theme::{bold, regular, Palette};
use eframe::egui::{self, vec2, Color32, CornerRadius, Frame, Id, Stroke};
use looknest_fs::Conflict;

const WIDTH: f32 = 380.0;

impl LooknestApp {
    pub fn drop_dialog(&mut self, ctx: &egui::Context, p: Palette, actions: &mut Vec<Action>) {
        let Some(pending) = &self.pending_drop else {
            return;
        };
        let Some(source) = pending.conflicts.first() else {
            return;
        };
        let name = source
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let title = i18n::already_exists(&name);
        let hint = i18n::replace_hint(&self.folder_name(&pending.dest));
        let several = pending.conflicts.len() > 1;
        let mut apply_to_all = pending.apply_to_all;

        let frame = Frame::new()
            .fill(p.toolbar)
            .stroke(Stroke::new(1.0_f32, p.hairline))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(20.0);
        let response = egui::Modal::new(Id::new("drop-conflict"))
            .backdrop_color(Color32::from_black_alpha(100))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(WIDTH);
                ui.label(egui::RichText::new(title).font(bold(14.0)).color(p.text));
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(hint)
                        .font(regular(12.0))
                        .color(p.secondary),
                );
                if several {
                    ui.add_space(10.0);
                    ui.checkbox(&mut apply_to_all, i18n::t(i18n::Key::ApplyToAll));
                }
                ui.add_space(16.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let button = |text: &str, color: Color32| {
                        egui::Button::new(
                            egui::RichText::new(text).font(regular(13.0)).color(color),
                        )
                        .min_size(vec2(84.0, 28.0))
                        .corner_radius(CornerRadius::same(8))
                    };
                    let replace =
                        button(i18n::t(i18n::Key::Replace), Color32::WHITE).fill(p.accent);
                    if ui.add(replace).clicked() {
                        actions.push(Action::ResolveDrop(Some(Conflict::Replace)));
                    }
                    if ui
                        .add(button(i18n::t(i18n::Key::KeepBoth), p.text))
                        .clicked()
                    {
                        actions.push(Action::ResolveDrop(Some(Conflict::KeepBoth)));
                    }
                    if ui.add(button(i18n::t(i18n::Key::Stop), p.text)).clicked() {
                        actions.push(Action::ResolveDrop(None));
                    }
                });
            });
        // Esc 或点遮罩等于停止。
        if response.should_close() {
            actions.push(Action::ResolveDrop(None));
        }
        if let Some(pending) = &mut self.pending_drop {
            pending.apply_to_all = apply_to_all;
        }
    }
}
