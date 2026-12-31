//! 从其他应用拖文件进来时的鼠标位置。
//!
//! winit 在 macOS 上只告知拖入了哪些文件，期间也没有鼠标移动事件，位置要直接问窗口。

use eframe::egui::{self, Pos2};

#[cfg(target_os = "macos")]
pub fn location(ctx: &egui::Context) -> Option<Pos2> {
    use objc2_app_kit::NSApplication;
    use objc2_foundation::MainThreadMarker;

    let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
    // 从 Finder 拖过来时本应用不在前台，没有 mainWindow，按可见性找。
    let windows = app.windows();
    let window = windows
        .iter()
        .find(|window| window.isVisible() && unsafe { window.canBecomeMainWindow() })?;
    let height = window.contentView()?.frame().size.height;
    let point = unsafe { window.mouseLocationOutsideOfEventStream() };
    let zoom = ctx.zoom_factor();
    Some(egui::pos2(
        point.x as f32 / zoom,
        (height - point.y) as f32 / zoom,
    ))
}

#[cfg(not(target_os = "macos"))]
pub fn location(_ctx: &egui::Context) -> Option<Pos2> {
    None
}
