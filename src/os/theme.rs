use crate::image_ops::parse_hex_color;
use crate::logger;

#[cfg(target_os = "windows")]
pub fn is_windows_light_theme() -> bool {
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

#[cfg(not(target_os = "windows"))]
pub fn is_windows_light_theme() -> bool {
    false
}

/// Optional accent color sync into Windows DWM/Explorer registry keys (HKCU, no admin).
#[cfg(target_os = "windows")]
pub fn sync_accent_color(hex: &str) -> bool {
    if logger::should_skip_os() {
        return false;
    }
    let Some((r, g, b)) = parse_hex_color(hex) else {
        return false;
    };

    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, RegCloseKey, RegOpenKeyExW, RegSetValueExW,
    };
    use windows::core::w;

    // DWM ColorizationColor is ARGB, AccentColorMenu is ABGR.
    let abgr: u32 = 0xFF00_0000 | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32);
    let argb: u32 = 0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);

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
            let _ = RegSetValueExW(
                hkey,
                w!("AccentColorMenu"),
                Some(0),
                REG_DWORD,
                Some(&abgr.to_le_bytes()),
            );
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
            let _ = RegSetValueExW(
                hdwm,
                w!("AccentColor"),
                Some(0),
                REG_DWORD,
                Some(&abgr.to_le_bytes()),
            );
            let _ = RegSetValueExW(
                hdwm,
                w!("ColorizationColor"),
                Some(0),
                REG_DWORD,
                Some(&argb.to_le_bytes()),
            );
            let _ = RegCloseKey(hdwm);
        }
    }
    true
}

#[cfg(not(target_os = "windows"))]
pub fn sync_accent_color(_hex: &str) -> bool {
    false
}

/// Optional Windows app theme sync based on wallpaper average luminance.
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
            let _ = RegSetValueExW(
                hkey,
                w!("AppsUseLightTheme"),
                Some(0),
                REG_DWORD,
                Some(&light.to_le_bytes()),
            );
            let _ = RegCloseKey(hkey);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn sync_app_theme_from_luminance(_luminance: f32) {}
