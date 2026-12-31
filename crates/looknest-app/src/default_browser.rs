//! 把 Looknest 设成默认文件浏览器。
//!
//! macOS 上写入全局 `NSFileViewer`，其他应用的「打开所在文件夹 / Show in Finder」
//! 会把路径交给当前应用。终端里的 `open 文件夹` 走系统的文件夹默认应用；较新的
//! macOS 不允许第三方接管这项，因此会在 `~/.local/bin` 放入 `open` 转发脚本。
//! Linux 上把 `inode/directory` 的默认打开方式换成 Looknest。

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
    use looknest_fs::home_dir;
    use objc2_foundation::{NSBundle, NSString};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const FINDER: &str = "com.apple.finder";
    const SHIM_MARKER: &str = "looknest-open-shim";
    const PATH_BEGIN: &str = "# >>> Looknest PATH >>>";
    const PATH_END: &str = "# <<< Looknest PATH <<<";
    const FOLDER_TYPES: [&str; 2] = ["public.folder", "public.directory"];
    const LS_ROLES_ALL: u32 = 0xFFFF_FFFF;
    const OPEN_SHIM: &str = r#"#!/bin/bash
# looknest-open-shim
# 默认文件浏览器是 Looknest 时，把 `open 文件夹` 交给 Looknest。
set -eu

REAL_OPEN=/usr/bin/open
viewer="${LOOKNEST_FILE_VIEWER-}"
if [ -z "$viewer" ]; then
  viewer=$(/usr/bin/defaults read -g NSFileViewer 2>/dev/null || true)
fi
viewer=$(printf '%s' "$viewer" | tr -d '[:space:]')

finish_system() {
  if [ "${LOOKNEST_OPEN_DRY_RUN-}" = 1 ]; then
    printf 'system\n'
    exit 0
  fi
  exec "$REAL_OPEN" "$@"
}

case "$viewer" in
  dev.looknest.browser|dev.looknest.debug) ;;
  *) finish_system "$@" ;;
esac

orig=("$@")
needs_system=0
for arg in "${orig[@]}"; do
  case "$arg" in
    -a|-b|-e|-t|-f|-u|-h|--args|-R|--reveal) needs_system=1 ;;
  esac
done

if [ "$needs_system" -eq 1 ] || [ "${#orig[@]}" -eq 0 ]; then
  finish_system "${orig[@]}"
fi

paths=()
skip_next=0
for arg in "${orig[@]}"; do
  if [ "$skip_next" -eq 1 ]; then
    skip_next=0
    continue
  fi
  case "$arg" in
    -a|-b|-s|--arch|-u) skip_next=1 ;;
    --) ;;
    -*) ;;
    *) paths+=("$arg") ;;
  esac
done

if [ "${#paths[@]}" -eq 0 ]; then
  finish_system "${orig[@]}"
fi

dirs=()
files=()
for path in "${paths[@]}"; do
  case "$path" in
    *://*) finish_system "${orig[@]}" ;;
  esac
  if [ -d "$path" ]; then
    dirs+=("$path")
  elif [ -e "$path" ]; then
    files+=("$path")
  else
    finish_system "${orig[@]}"
  fi
done

if [ "${#dirs[@]}" -eq 0 ]; then
  finish_system "${orig[@]}"
fi

if [ "${LOOKNEST_OPEN_DRY_RUN-}" = 1 ]; then
  if [ "${#files[@]}" -eq 0 ]; then
    printf 'looknest\n'
  else
    printf 'mixed\n'
  fi
  exit 0
fi

if [ "${#files[@]}" -gt 0 ]; then
  "$REAL_OPEN" "${files[@]}"
fi

if "$REAL_OPEN" -b "$viewer" "${dirs[@]}"; then
  exit 0
fi
exec "$REAL_OPEN" "${dirs[@]}"
"#;

    #[link(name = "CoreServices", kind = "framework")]
    extern "C" {
        fn LSSetDefaultRoleHandlerForContentType(
            content_type: *const std::ffi::c_void,
            role: u32,
            handler: *const std::ffi::c_void,
        ) -> i32;
        fn LSCopyDefaultRoleHandlerForContentType(
            content_type: *const std::ffi::c_void,
            role: u32,
        ) -> *const std::ffi::c_void;
        fn CFRelease(cf: *const std::ffi::c_void);
    }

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
            let folder_handler_set = set_folder_handler(&id);
            if !folder_handler_set {
                install_open_shim()?;
            } else {
                let _ = remove_open_shim();
            }
            Ok(None)
        } else {
            if file_viewer().is_some_and(|current| current.eq_ignore_ascii_case(&id)) {
                let _ = Command::new("/usr/bin/defaults")
                    .args(["delete", "-g", "NSFileViewer"])
                    .status();
            }
            let _ = set_folder_handler(FINDER);
            remove_open_shim()?;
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

    fn set_folder_handler(handler: &str) -> bool {
        let mut any_ok = false;
        for content_type in FOLDER_TYPES {
            if set_role_handler(content_type, handler) {
                any_ok = true;
            }
        }
        any_ok && folder_handler_is(handler)
    }

    fn set_role_handler(content_type: &str, handler: &str) -> bool {
        let ty = NSString::from_str(content_type);
        let id = NSString::from_str(handler);
        let status = unsafe {
            LSSetDefaultRoleHandlerForContentType(
                (&*ty as *const NSString).cast(),
                LS_ROLES_ALL,
                (&*id as *const NSString).cast(),
            )
        };
        status == 0
    }

    fn folder_handler_is(handler: &str) -> bool {
        let ty = NSString::from_str("public.folder");
        let raw = unsafe {
            LSCopyDefaultRoleHandlerForContentType((&*ty as *const NSString).cast(), LS_ROLES_ALL)
        };
        if raw.is_null() {
            return false;
        }
        let current = unsafe { &*(raw as *const NSString) }.to_string();
        unsafe { CFRelease(raw) };
        current.eq_ignore_ascii_case(handler)
    }

    fn shim_path() -> PathBuf {
        home_dir().join(".local/bin/open")
    }

    fn install_open_shim() -> Result<(), String> {
        let path = shim_path();
        if path.exists() && !is_our_shim(&path) {
            return Err(format!("{} 已存在，无法安装 open 转发", path.display()));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        fs::write(&path, OPEN_SHIM).map_err(|err| err.to_string())?;
        let mut permissions = fs::metadata(&path)
            .map_err(|err| err.to_string())?
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).map_err(|err| err.to_string())?;
        ensure_local_bin_on_path()?;
        Ok(())
    }

    fn remove_open_shim() -> Result<(), String> {
        let path = shim_path();
        if path.exists() && is_our_shim(&path) {
            fs::remove_file(&path).map_err(|err| err.to_string())?;
        }
        remove_path_blocks()?;
        Ok(())
    }

    fn is_our_shim(path: &Path) -> bool {
        fs::read_to_string(path)
            .map(|text| text.contains(SHIM_MARKER))
            .unwrap_or(false)
    }

    fn ensure_local_bin_on_path() -> Result<(), String> {
        if local_bin_already_on_path() {
            return Ok(());
        }
        let block = format!(
            "{PATH_BEGIN}\ncase \":$PATH:\" in\n  *\":$HOME/.local/bin:\"*) ;;\n  *) export PATH=\"$HOME/.local/bin:$PATH\" ;;\nesac\n{PATH_END}\n"
        );
        for name in [
            ".zprofile",
            ".zshrc",
            ".bash_profile",
            ".bashrc",
            ".profile",
        ] {
            let path = home_dir().join(name);
            if path.exists() || name == ".zprofile" {
                append_block(&path, &block)?;
            }
        }
        Ok(())
    }

    fn local_bin_already_on_path() -> bool {
        [
            ".zprofile",
            ".zshrc",
            ".bash_profile",
            ".bashrc",
            ".profile",
        ]
        .into_iter()
        .any(|name| {
            fs::read_to_string(home_dir().join(name))
                .map(|text| text.contains(".local/bin"))
                .unwrap_or(false)
        })
    }

    fn append_block(path: &Path, block: &str) -> Result<(), String> {
        let mut text = fs::read_to_string(path).unwrap_or_default();
        if text.contains(PATH_BEGIN) {
            return Ok(());
        }
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(block);
        fs::write(path, text).map_err(|err| err.to_string())
    }

    fn remove_path_blocks() -> Result<(), String> {
        for name in [
            ".zprofile",
            ".zshrc",
            ".bash_profile",
            ".bashrc",
            ".profile",
        ] {
            let path = home_dir().join(name);
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            if !text.contains(PATH_BEGIN) {
                continue;
            }
            let mut out = String::new();
            let mut skipping = false;
            for line in text.lines() {
                if line.trim() == PATH_BEGIN {
                    skipping = true;
                    continue;
                }
                if skipping {
                    if line.trim() == PATH_END {
                        skipping = false;
                    }
                    continue;
                }
                out.push_str(line);
                out.push('\n');
            }
            fs::write(&path, out).map_err(|err| err.to_string())?;
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::OPEN_SHIM;
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        use std::process::Command;

        fn write_shim() -> (tempfile::TempDir, std::path::PathBuf) {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("open");
            fs::write(&path, OPEN_SHIM).unwrap();
            let mut permissions = fs::metadata(&path).unwrap().permissions();
            permissions.set_mode(0o755);
            fs::set_permissions(&path, permissions).unwrap();
            (dir, path)
        }

        fn dry_run(shim: &std::path::Path, args: &[&str], viewer: &str) -> String {
            let output = Command::new(shim)
                .args(args)
                .env("LOOKNEST_FILE_VIEWER", viewer)
                .env("LOOKNEST_OPEN_DRY_RUN", "1")
                .output()
                .unwrap();
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        }

        #[test]
        fn shim_sends_existing_folders_to_looknest() {
            let (_dir, shim) = write_shim();
            let folder = tempfile::tempdir().unwrap();
            assert_eq!(
                dry_run(
                    &shim,
                    &[folder.path().to_str().unwrap()],
                    "dev.looknest.browser"
                ),
                "looknest"
            );
        }

        #[test]
        fn shim_leaves_files_and_explicit_apps_to_the_system() {
            let (_dir, shim) = write_shim();
            let folder = tempfile::tempdir().unwrap();
            let file = folder.path().join("note.txt");
            fs::write(&file, b"note").unwrap();
            assert_eq!(
                dry_run(&shim, &[file.to_str().unwrap()], "dev.looknest.browser"),
                "system"
            );
            assert_eq!(
                dry_run(
                    &shim,
                    &["-a", "Finder", folder.path().to_str().unwrap()],
                    "dev.looknest.browser"
                ),
                "system"
            );
            assert_eq!(
                dry_run(
                    &shim,
                    &[folder.path().to_str().unwrap()],
                    "com.apple.finder"
                ),
                "system"
            );
        }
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
