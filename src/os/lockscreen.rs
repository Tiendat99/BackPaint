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
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        use windows::core::HSTRING;

        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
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

/// On Linux GNOME desktops, sync the screensaver/lock screen wallpaper via gsettings.
#[cfg(target_os = "linux")]
pub fn try_set_lock_screen(image_path: &Path) -> Option<String> {
    if logger::should_skip_os() {
        return None;
    }
    let abs = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let uri = format!("file://{}", abs.to_string_lossy());
    let _ = std::process::Command::new("gsettings")
        .args(["set", "org.gnome.desktop.screensaver", "picture-uri", &uri])
        .output();
    None
}

/// macOS login screen requires privileged system overrides; no-op cleanly.
#[cfg(target_os = "macos")]
pub fn try_set_lock_screen(_image_path: &Path) -> Option<String> {
    None
}
