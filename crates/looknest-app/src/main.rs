mod app;
mod clipboard;
mod default_browser;
mod drag_pointer;
mod drop_dialog;
mod format;
mod i18n;
mod icons;
mod ipc;
#[cfg(target_os = "macos")]
mod menu;
mod open_events;
mod session;
mod settings;
mod settings_view;
mod theme;
mod undo;
mod view;

use app::LooknestApp;
use eframe::egui;
use looknest_core::resolve_open_target;
use looknest_fs::{expand_user_path, home_dir};
use std::path::PathBuf;

fn main() -> eframe::Result {
    let explicit = explicit_start();
    let start = explicit.clone().unwrap_or_else(home_dir);
    if ipc::try_send_to_running(&start) {
        return Ok(());
    }

    let ipc_rx = ipc::start_server().ok();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/looknest.png"))
        .expect("内置的 Looknest 图标应为有效 PNG");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Looknest")
            .with_icon(icon)
            .with_app_id("dev.looknest.browser")
            .with_inner_size([1000.0, 640.0])
            .with_min_inner_size([680.0, 420.0])
            // 和 Finder 一样：内容铺到窗口顶部，红绿灯压在侧栏上。
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        ..Default::default()
    };

    i18n::init();
    let settings = settings::Settings::load();
    if settings.default_browser && !default_browser::needs_app_bundle() {
        let _ = default_browser::set_enabled(true, settings.previous_folder_handler.as_deref());
    }
    let open_rx = open_events::start();
    // 指定了路径时按该路径打开；否则在开启恢复时用上次的标签和目录。
    let restored = if settings.restore_session && explicit.is_none() {
        session::Session::load()
    } else {
        None
    };
    eframe::run_native(
        "Looknest",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            settings.theme.apply(&cc.egui_ctx);
            #[allow(unused_mut)]
            let mut app = LooknestApp::new(start, ipc_rx, Some(open_rx), settings, restored);
            #[cfg(target_os = "macos")]
            app.install_menu(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

fn explicit_start() -> Option<PathBuf> {
    let arg = std::env::args().nth(1)?;
    let raw = expand_user_path(&arg);
    Some(resolve_open_target(&raw).unwrap_or_else(|_| home_dir()))
}
