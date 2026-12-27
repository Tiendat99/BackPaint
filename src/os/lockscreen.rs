#[cfg(not(target_os = "macos"))]
use crate::logger;
use std::path::Path;

/// Sets the Windows Lock Screen natively via WinRT (`Windows.System.UserProfile.LockScreen`).
#[cfg(target_os = "windows")]
pub fn try_set_lock_screen(image_path: &Path) -> Option<String> {
    if logger::should_skip_os() {
        return None;
    }

    let abs_path = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let mut path_str = abs_path.to_string_lossy().to_string();
    if let Some(stripped) = path_str.strip_prefix(r"\\?\") {
        path_str = stripped.to_string();
    }

    let res = (|| -> windows::core::Result<()> {
        use windows::Storage::StorageFile;
        use windows::System::UserProfile::LockScreen;
        use windows::Win32::System::Com::{
            COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize,
        };
        use windows::core::HSTRING;

        struct ComGuard(bool);
        impl Drop for ComGuard {
            fn drop(&mut self) {
                if self.0 {
                    unsafe { CoUninitialize() };
                }
            }
        }

        let _com = unsafe { ComGuard(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok()) };
        let h_path = HSTRING::from(&path_str);
        let file = StorageFile::GetFileFromPathAsync(&h_path)?.join()?;
        LockScreen::SetImageFileAsync(&file)?.join()?;
        Ok(())
    })();

    match res {
        Ok(()) => None,
        Err(e) => Some(format!("Lock Screen error (WinRT): {e}")),
    }
}

/// On Linux GNOME/Cinnamon desktops, sync the screensaver/lock screen wallpaper via gsettings.
#[cfg(target_os = "linux")]
pub fn try_set_lock_screen(image_path: &Path) -> Option<String> {
    if logger::should_skip_os() {
        return None;
    }
    let abs = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let uri = crate::os::platform::path_to_file_uri(&abs);
    let de = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let schema = if de.contains("cinnamon") {
        "org.cinnamon.desktop.screensaver"
    } else {
        "org.gnome.desktop.screensaver"
    };
    match std::process::Command::new("gsettings")
        .args(["set", schema, "picture-uri", &uri])
        .output()
    {
        Ok(o) if o.status.success() => None,
        Ok(o) => Some(format!(
            "Lock Screen error ({schema}): {}",
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => Some(format!("Lock Screen error ({schema}): {e}")),
    }
}

/// macOS login screen requires privileged system overrides; report honestly instead of silent no-op.
#[cfg(target_os = "macos")]
pub fn try_set_lock_screen(_image_path: &Path) -> Option<String> {
    Some("macOS lock screen cannot be changed without system privileges.".to_string())
}
