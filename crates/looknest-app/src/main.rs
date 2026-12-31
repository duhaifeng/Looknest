mod app;
mod format;
mod icons;
mod ipc;
#[cfg(target_os = "macos")]
mod menu;
mod theme;
mod view;

use app::LooknestApp;
use eframe::egui;
use looknest_core::resolve_open_target;
use looknest_fs::{expand_user_path, home_dir};
use std::path::PathBuf;

fn main() -> eframe::Result {
    let start = start_path();
    if ipc::try_send_to_running(&start) {
        return Ok(());
    }

    let ipc_rx = ipc::start_server().ok();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Looknest")
            .with_app_id("dev.looknest.browser")
            .with_inner_size([1000.0, 640.0])
            .with_min_inner_size([680.0, 420.0])
            // 和 Finder 一样：内容铺到窗口顶部，红绿灯压在侧栏上。
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        ..Default::default()
    };

    eframe::run_native(
        "Looknest",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            #[allow(unused_mut)]
            let mut app = LooknestApp::new(start, ipc_rx);
            #[cfg(target_os = "macos")]
            app.install_menu(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

fn start_path() -> PathBuf {
    let raw = std::env::args()
        .nth(1)
        .map(|arg| expand_user_path(&arg))
        .unwrap_or_else(home_dir);
    resolve_open_target(&raw).unwrap_or_else(|_| home_dir())
}
