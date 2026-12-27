use crate::logger;

#[cfg(target_os = "windows")]
pub fn is_system_light_theme() -> bool {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };
    use windows::core::w;

    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut val = 0u32;
        let mut len = 4u32;
        let ok = RegQueryValueExW(
            hkey,
            w!("AppsUseLightTheme"),
            None,
            None,
            Some(&mut val as *mut u32 as *mut u8),
            Some(&mut len),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        ok && val != 0
    }
}

#[cfg(target_os = "macos")]
pub fn is_system_light_theme() -> bool {
    // If AppleInterfaceStyle returns "Dark", we're in dark mode; otherwise light.
    let out = std::process::Command::new("defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output();
    match out {
        Ok(o) if o.status.success() => {
            !String::from_utf8_lossy(&o.stdout)
                .trim()
                .eq_ignore_ascii_case("dark")
        }
        _ => true,
    }
}

#[cfg(target_os = "linux")]
pub fn is_system_light_theme() -> bool {
    if let Ok(out) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
        && out.status.success()
    {
        let txt = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
        if txt.contains("dark") {
            return false;
        }
        if txt.contains("light") || txt.contains("default") {
            return true;
        }
    }
    if let Ok(out) = std::process::Command::new("kreadconfig5")
        .args(["--group", "General", "--key", "ColorScheme"])
        .output()
        && out.status.success()
    {
        let txt = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
        if !txt.trim().is_empty() {
            return !txt.contains("dark");
        }
    }
    false
}

/// Optional accent color sync (Windows DWM/Explorer registry keys, HKCU, no admin).
#[cfg(target_os = "windows")]
pub fn sync_accent_color(hex: &str) -> bool {
    if logger::should_skip_os() {
        return false;
    }
    let Some((r, g, b)) = crate::image_ops::parse_hex_color(hex) else {
        return false;
    };

    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, RegCloseKey, RegOpenKeyExW, RegSetValueExW,
    };
    use windows::core::w;

    let abgr: u32 = 0xFF00_0000 | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32);
    let argb: u32 = 0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);

    let mut wrote = false;
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent"),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_ok()
        {
            if RegSetValueExW(
                hkey,
                w!("AccentColorMenu"),
                Some(0),
                REG_DWORD,
                Some(&abgr.to_le_bytes()),
            )
            .is_ok()
            {
                wrote = true;
            }
            let _ = RegCloseKey(hkey);
        }

        let mut hdwm = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\DWM"),
            Some(0),
            KEY_SET_VALUE,
            &mut hdwm,
        )
        .is_ok()
        {
            if RegSetValueExW(
                hdwm,
                w!("AccentColor"),
                Some(0),
                REG_DWORD,
                Some(&abgr.to_le_bytes()),
            )
            .is_ok()
            {
                wrote = true;
            }
            if RegSetValueExW(
                hdwm,
                w!("ColorizationColor"),
                Some(0),
                REG_DWORD,
                Some(&argb.to_le_bytes()),
            )
            .is_ok()
            {
                wrote = true;
            }
            let _ = RegCloseKey(hdwm);
        }
    }
    if wrote {
        notify_immersive_color_change();
    }
    wrote
}

#[cfg(target_os = "windows")]
fn notify_immersive_color_change() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
    };
    use windows::core::w;

    unsafe {
        let mut _res = 0usize;
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("ImmersiveColorSet").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            1000,
            Some(&mut _res),
        );
    }
}

#[cfg(not(target_os = "windows"))]
pub fn sync_accent_color(_hex: &str) -> bool {
    let _ = logger::should_skip_os();
    false
}

/// Optional OS Light/Dark theme sync based on wallpaper average luminance.
#[cfg(target_os = "windows")]
pub fn sync_app_theme_from_luminance(luminance: f32) {
    if logger::should_skip_os() {
        return;
    }
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, RegCloseKey, RegOpenKeyExW, RegSetValueExW,
    };
    use windows::core::w;

    let light: u32 = if luminance >= 0.58 { 1 } else { 0 };
    let mut wrote = false;
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_ok()
        {
            if RegSetValueExW(
                hkey,
                w!("AppsUseLightTheme"),
                Some(0),
                REG_DWORD,
                Some(&light.to_le_bytes()),
            )
            .is_ok()
            {
                wrote = true;
            }
            let _ = RegCloseKey(hkey);
        }
    }
    if wrote {
        notify_immersive_color_change();
    }
}

#[cfg(target_os = "macos")]
pub fn sync_app_theme_from_luminance(luminance: f32) {
    if logger::should_skip_os() {
        return;
    }
    let dark = if luminance >= 0.58 { "false" } else { "true" };
    let script = format!(
        "tell application \"System Events\" to tell appearance preferences to set dark mode to {dark}"
    );
    let _ = std::process::Command::new("osascript")
        .args(["-e", &script])
        .output();
}

#[cfg(target_os = "linux")]
pub fn sync_app_theme_from_luminance(luminance: f32) {
    if logger::should_skip_os() {
        return;
    }
    let scheme = if luminance >= 0.58 {
        "default"
    } else {
        "prefer-dark"
    };
    let _ = std::process::Command::new("gsettings")
        .args(["set", "org.gnome.desktop.interface", "color-scheme", scheme])
        .output();
}
