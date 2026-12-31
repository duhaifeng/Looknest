//! 系统图标：文件图标取自 NSWorkspace（与 Finder 一致），按钮图标用 SF Symbols。

use eframe::egui::{self, TextureHandle, TextureId, TextureOptions};
use std::collections::HashMap;
use std::path::Path;

/// 按钮图标的绘制框边长（逻辑像素）。
pub const SYMBOL_BOX: f32 = 20.0;

#[derive(Default)]
pub struct Icons {
    files: HashMap<String, Option<TextureHandle>>,
    symbols: HashMap<&'static str, Option<TextureHandle>>,
}

impl Icons {
    pub fn file(&mut self, ctx: &egui::Context, path: &Path, is_dir: bool) -> Option<TextureId> {
        // 普通文件同一扩展名共用图标；文件夹、应用包各有自己的图标。
        let key = match path.extension().and_then(|ext| ext.to_str()) {
            Some(ext) if !is_dir && !ext.eq_ignore_ascii_case("app") => {
                format!("ext:{}", ext.to_ascii_lowercase())
            }
            _ => path.to_string_lossy().into_owned(),
        };
        self.files
            .entry(key)
            .or_insert_with_key(|key| {
                platform::file_icon(path)
                    .map(|image| ctx.load_texture(key.clone(), image, TextureOptions::LINEAR))
            })
            .as_ref()
            .map(TextureHandle::id)
    }

    /// 返回白色模板图，绘制时用 tint 上色。
    pub fn symbol(&mut self, ctx: &egui::Context, name: &'static str) -> Option<TextureId> {
        self.symbols
            .entry(name)
            .or_insert_with(|| {
                platform::symbol(name, f64::from(SYMBOL_BOX))
                    .map(|image| ctx.load_texture(name, image, TextureOptions::LINEAR))
            })
            .as_ref()
            .map(TextureHandle::id)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use eframe::egui::ColorImage;
    use objc2::rc::Retained;
    use objc2::ClassType;
    use objc2_app_kit::{
        NSBitmapImageRep, NSBundleImageExtension, NSDeviceRGBColorSpace, NSGraphicsContext,
        NSImage, NSImageSymbolConfiguration, NSWorkspace,
    };
    use objc2_foundation::{NSBundle, NSPoint, NSRect, NSSize, NSString};
    use std::path::Path;

    const SCALE: f64 = 2.0;

    pub fn file_icon(path: &Path) -> Option<ColorImage> {
        let path = NSString::from_str(path.to_str()?);
        // SAFETY: 只读取系统图标并画到本函数持有的位图里。
        unsafe {
            let image = NSWorkspace::sharedWorkspace().iconForFile(&path);
            render(&image, 16.0, NSSize::new(16.0, 16.0))
        }
    }

    pub fn symbol(name: &str, side: f64) -> Option<ColorImage> {
        // SAFETY: 同上。
        let mut image = unsafe {
            let name = NSString::from_str(name);
            let base = NSImage::imageWithSystemSymbolName_accessibilityDescription(&name, None)
                .or_else(|| private_symbol(&name))?;
            let config = NSImageSymbolConfiguration::configurationWithPointSize_weight(14.0, 0.23);
            let base = base.imageWithSymbolConfiguration(&config)?;
            let size = base.size();
            let fit = (side / size.width.max(size.height)).min(1.0);
            render(
                &base,
                side,
                NSSize::new(size.width * fit, size.height * fit),
            )?
        };
        for pixel in &mut image.pixels {
            let alpha = pixel.a();
            *pixel = eframe::egui::Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha);
        }
        Some(image)
    }

    /// Finder 侧栏用到的个别符号（如 `appstore`）不在公开的 SF Symbols 里。
    unsafe fn private_symbol(name: &NSString) -> Option<Retained<NSImage>> {
        let path = NSString::from_str("/System/Library/CoreServices/CoreGlyphsPrivate.bundle");
        NSBundle::bundleWithPath(&path)?.imageForResource(name)
    }

    unsafe fn render(image: &NSImage, side: f64, draw: NSSize) -> Option<ColorImage> {
        let pixels = (side * SCALE) as isize;
        let rep = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            pixels,
            pixels,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )?;
        rep.setSize(NSSize::new(side, side));
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        let origin = NSPoint::new((side - draw.width) / 2.0, (side - draw.height) / 2.0);
        image.drawInRect(NSRect::new(origin, draw));
        context.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();

        let data = rep.bitmapData();
        if data.is_null() {
            return None;
        }
        let stride = rep.bytesPerRow() as usize;
        let side = pixels as usize;
        let mut rgba = Vec::with_capacity(side * side * 4);
        for row in 0..side {
            rgba.extend_from_slice(std::slice::from_raw_parts(data.add(row * stride), side * 4));
        }
        Some(ColorImage::from_rgba_premultiplied([side, side], &rgba))
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use eframe::egui::ColorImage;
    use std::path::Path;

    pub fn file_icon(_path: &Path) -> Option<ColorImage> {
        None
    }

    pub fn symbol(_name: &str, _side: f64) -> Option<ColorImage> {
        None
    }
}
