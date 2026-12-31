//! 把 Looknest 设成默认文件浏览器。
//!
//! macOS 上写入全局 `NSFileViewer`，其他应用的「打开所在文件夹 / Show in Finder」
//! 会把路径交给当前应用。Linux 上把 `inode/directory` 的默认打开方式换成 Looknest。

pub fn is_enabled() -> bool {
    platform::is_enabled()
}

/// 打开或关闭默认文件浏览器。成功时返回需要记下来的原处理程序。
pub fn set_enabled(enable: bool, previous: Option<&str>) -> Result<Option<String>, String> {
    platform::set_enabled(enable, previous)
}

pub fn needs_app_bundle() -> bool {
    platform::needs_app_bundle()
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2_foundation::NSBundle;
    use std::process::Command;

    const FINDER: &str = "com.apple.finder";

    pub fn needs_app_bundle() -> bool {
        bundle_id().is_none()
    }

    pub fn is_enabled() -> bool {
        let Some(id) = bundle_id() else {
            return false;
        };
        file_viewer().is_some_and(|current| current.eq_ignore_ascii_case(&id))
    }

    pub fn set_enabled(enable: bool, _previous: Option<&str>) -> Result<Option<String>, String> {
        let Some(id) = bundle_id() else {
            return Err("bundle".into());
        };
        if enable {
            register_bundle();
            let status = Command::new("/usr/bin/defaults")
                .args(["write", "-g", "NSFileViewer", "-string", &id])
                .status()
                .map_err(|err| err.to_string())?;
            if !status.success() {
                return Err("defaults write NSFileViewer failed".into());
            }
            Ok(None)
        } else {
            if file_viewer().is_some_and(|current| current.eq_ignore_ascii_case(&id)) {
                let _ = Command::new("/usr/bin/defaults")
                    .args(["delete", "-g", "NSFileViewer"])
                    .status();
            }
            Ok(None)
        }
    }

    fn bundle_id() -> Option<String> {
        let bundle = NSBundle::mainBundle();
        let id = unsafe { bundle.bundleIdentifier()? }.to_string();
        if id.is_empty() || id == FINDER {
            None
        } else {
            Some(id)
        }
    }

    fn file_viewer() -> Option<String> {
        let output = Command::new("/usr/bin/defaults")
            .args(["read", "-g", "NSFileViewer"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if value.is_empty() {
            None
        } else {
            Some(value)
        }
    }

    fn register_bundle() {
        let bundle = NSBundle::mainBundle();
        let path = unsafe { bundle.bundlePath() }.to_string();
        if !path.ends_with(".app") {
            return;
        }
        let lsregister = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";
        let _ = Command::new(lsregister).args(["-f", &path]).status();
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use looknest_fs::{config_dir, home_dir};
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    const DESKTOP_NAME: &str = "looknest.desktop";

    pub fn needs_app_bundle() -> bool {
        false
    }

    pub fn is_enabled() -> bool {
        current_handler().is_some_and(|handler| handler == DESKTOP_NAME)
    }

    pub fn set_enabled(enable: bool, previous: Option<&str>) -> Result<Option<String>, String> {
        if enable {
            install_desktop_file()?;
            let previous = current_handler().filter(|handler| handler != DESKTOP_NAME);
            set_handler(DESKTOP_NAME)?;
            Ok(previous)
        } else {
            if is_enabled() {
                if let Some(previous) = previous.filter(|handler| *handler != DESKTOP_NAME) {
                    set_handler(previous)?;
                }
            }
            Ok(previous.map(str::to_string))
        }
    }

    fn current_handler() -> Option<String> {
        let output = Command::new("xdg-mime")
            .args(["query", "default", "inode/directory"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if value.is_empty() {
            None
        } else {
            Some(value)
        }
    }

    fn set_handler(desktop: &str) -> Result<(), String> {
        let status = Command::new("xdg-mime")
            .args(["default", desktop, "inode/directory"])
            .status()
            .map_err(|err| err.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("xdg-mime default inode/directory failed".into())
        }
    }

    fn install_desktop_file() -> Result<PathBuf, String> {
        let dir = data_home().join("applications");
        fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
        let path = dir.join(DESKTOP_NAME);
        if path.exists() {
            return Ok(path);
        }
        let exe = env::current_exe().map_err(|err| err.to_string())?;
        let icon = config_dir().join("looknest");
        let text = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Looknest\n\
             GenericName=File Manager\n\
             Comment=Looknest file browser\n\
             Exec={} %f\n\
             Icon={}\n\
             Terminal=false\n\
             Categories=Utility;FileManager;FileTools;\n\
             MimeType=inode/directory;\n\
             StartupWMClass=dev.looknest.browser\n",
            exe.display(),
            icon.display()
        );
        fs::write(&path, text).map_err(|err| err.to_string())?;
        Ok(path)
    }

    fn data_home() -> PathBuf {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".local/share"))
    }
}
