//! 仿 Finder 的浅色、深色配色和系统字体。

use eframe::egui::{self, Color32, CornerRadius, FontData, FontFamily, FontId, Stroke};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Palette {
    pub sidebar: Color32,
    pub toolbar: Color32,
    pub raised: Color32,
    pub shadow: Color32,
    pub highlight: Color32,
    pub tab_idle: Color32,
    pub content: Color32,
    pub stripe: Color32,
    pub hairline: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub tertiary: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub selection_inactive: Color32,
    pub sidebar_selected: Color32,
    pub hover: Color32,
}

pub fn palette(dark: bool) -> Palette {
    let rgb = Color32::from_rgb;
    if dark {
        Palette {
            sidebar: rgb(42, 41, 44),
            toolbar: rgb(40, 41, 44),
            raised: rgb(77, 79, 86),
            shadow: Color32::from_black_alpha(85),
            highlight: Color32::from_white_alpha(9),
            tab_idle: rgb(53, 54, 58),
            content: rgb(30, 30, 31),
            stripe: rgb(39, 39, 40),
            hairline: rgb(62, 61, 65),
            text: rgb(230, 230, 232),
            secondary: rgb(160, 160, 166),
            tertiary: rgb(96, 96, 102),
            accent: rgb(10, 132, 255),
            selection: rgb(10, 95, 208),
            selection_inactive: rgb(70, 70, 73),
            sidebar_selected: rgb(70, 69, 74),
            hover: Color32::from_white_alpha(18),
        }
    } else {
        Palette {
            sidebar: rgb(234, 232, 234),
            toolbar: rgb(244, 246, 249),
            raised: rgb(252, 253, 255),
            shadow: Color32::from_black_alpha(34),
            highlight: Color32::WHITE,
            tab_idle: rgb(231, 233, 237),
            content: rgb(255, 255, 255),
            stripe: rgb(244, 245, 245),
            hairline: rgb(218, 217, 220),
            text: rgb(38, 38, 40),
            secondary: rgb(110, 110, 115),
            tertiary: rgb(182, 182, 187),
            accent: rgb(0, 122, 255),
            selection: rgb(10, 100, 224),
            selection_inactive: rgb(220, 220, 222),
            sidebar_selected: rgb(211, 209, 213),
            hover: Color32::from_black_alpha(16),
        }
    }
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let p = palette(theme == egui::Theme::Dark);
        ctx.style_mut_of(theme, |style| {
            style.interaction.selectable_labels = false;
            style.spacing.button_padding = egui::vec2(10.0, 4.0);
            style.spacing.menu_margin = egui::Margin::same(5);
            let visuals = &mut style.visuals;
            visuals.panel_fill = p.content;
            visuals.window_fill = p.toolbar;
            visuals.extreme_bg_color = p.content;
            visuals.menu_corner_radius = CornerRadius::same(8);
            visuals.window_stroke = Stroke::new(1.0_f32, p.hairline);
            visuals.selection.bg_fill = p.selection;
            visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
            visuals.widgets.noninteractive.fg_stroke.color = p.text;
            visuals.widgets.inactive.fg_stroke.color = p.text;
            for widget in [&mut visuals.widgets.hovered, &mut visuals.widgets.active] {
                widget.weak_bg_fill = p.selection;
                widget.bg_fill = p.selection;
                widget.bg_stroke = Stroke::NONE;
                widget.fg_stroke.color = Color32::WHITE;
                widget.corner_radius = CornerRadius::same(5);
                widget.expansion = 0.0;
            }
        });
    }
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut regular = Vec::new();
    let mut strong = Vec::new();

    // 西文用系统 SF；它按行高缩放后偏小，放大到与中文字面匹配。
    if let Ok(bytes) = std::fs::read("/System/Library/Fonts/SFNS.ttf") {
        let data = FontData::from_owned(bytes).tweak(egui::FontTweak {
            scale: 1.12,
            ..Default::default()
        });
        fonts.font_data.insert("latin".into(), Arc::new(data));
        regular.push("latin".to_string());
    }

    // (路径, 常规字面, 粗体字面, 垂直偏移)。偏移让中文和西文落在同一基线上。
    const CJK: &[(&str, u32, u32, f32)] = &[
        ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0, 2, 0.18),
        ("/System/Library/Fonts/STHeiti Medium.ttc", 1, 1, 0.0),
        (
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            0,
            0,
            0.0,
        ),
        ("C:\\Windows\\Fonts\\msyh.ttc", 0, 0, 0.0),
    ];
    if let Some((bytes, index, bold_index, y_offset)) = CJK
        .iter()
        .find_map(|&(path, index, bold, y)| Some((std::fs::read(path).ok()?, index, bold, y)))
    {
        for (name, index, family) in [
            ("cjk", index, &mut regular),
            ("cjk-bold", bold_index, &mut strong),
        ] {
            let mut data = FontData::from_owned(bytes.clone());
            data.index = index;
            data.tweak.y_offset_factor = y_offset;
            fonts.font_data.insert(name.into(), Arc::new(data));
            family.push(name.to_string());
        }
    }

    regular.extend(fallback.iter().cloned());
    strong.extend(fallback);
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), strong);
    ctx.set_fonts(fonts);
}
