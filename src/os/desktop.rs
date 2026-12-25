use crate::logger;
use anyhow::{Result, anyhow};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct MonitorInfo {
    pub id: String,
    pub index: usize,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

impl MonitorInfo {
    pub fn label(&self) -> String {
        let p = if self.is_primary { " (Chính)" } else { "" };
        format!("Màn hình {}{} — {}×{}", self.index + 1, p, self.width, self.height)
    }

    pub fn rect(&self) -> (i32, i32, i32, i32) {
        (self.x, self.y, self.width, self.height)
    }
}

pub fn virtual_bounds(monitors: &[MonitorInfo]) -> (i32, i32, i32, i32) {
    if monitors.is_empty() {
        let (w, h) = primary_screen_size();
        return (0, 0, w as i32, h as i32);
    }
    let min_x = monitors.iter().map(|m| m.x).min().unwrap_or(0);
    let min_y = monitors.iter().map(|m| m.y).min().unwrap_or(0);
    let max_x = monitors.iter().map(|m| m.x + m.width).max().unwrap_or(1920);
    let max_y = monitors.iter().map(|m| m.y + m.height).max().unwrap_or(1080);
    (min_x, min_y, (max_x - min_x).max(1), (max_y - min_y).max(1))
}

#[cfg(target_os = "windows")]
pub fn primary_screen_size() -> (u32, u32) {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        if w >= 800 && h >= 600 {
            (w as u32, h as u32)
        } else {
            (1920, 1080)
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn primary_screen_size() -> (u32, u32) {
    (1920, 1080)
}

#[cfg(target_os = "windows")]
pub fn list_monitors() -> Vec<MonitorInfo> {
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};

    let mut out = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(dw): Result<IDesktopWallpaper, _> =
            CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)
        else {
            let (w, h) = primary_screen_size();
            return vec![MonitorInfo {
                id: "primary".to_string(),
                index: 0,
                x: 0,
                y: 0,
                width: w as i32,
                height: h as i32,
                is_primary: true,
            }];
        };

        let count = dw.GetMonitorDevicePathCount().unwrap_or(0);
        for i in 0..count {
            let Ok(path_pwstr) = dw.GetMonitorDevicePathAt(i) else {
                continue;
            };
            let id = path_pwstr.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(path_pwstr.0 as *const _));

            let rect = dw.GetMonitorRECT(&windows::core::HSTRING::from(&id)).ok();
            let (x, y, width, height) = match rect {
                Some(r) => (r.left, r.top, (r.right - r.left).max(1), (r.bottom - r.top).max(1)),
                None => {
                    let (w, h) = primary_screen_size();
                    (0, 0, w as i32, h as i32)
                }
            };
            let is_primary = x == 0 && y == 0;
            out.push(MonitorInfo {
                id,
                index: i as usize,
                x,
                y,
                width,
                height,
                is_primary,
            });
        }
    }

    if out.is_empty() {
        let (w, h) = primary_screen_size();
        out.push(MonitorInfo {
            id: "primary".to_string(),
            index: 0,
            x: 0,
            y: 0,
            width: w as i32,
            height: h as i32,
            is_primary: true,
        });
    }
    out
}

#[cfg(not(target_os = "windows"))]
pub fn list_monitors() -> Vec<MonitorInfo> {
    vec![MonitorInfo {
        id: "primary".to_string(),
        index: 0,
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    }]
}

pub fn fit_style_registry_values(fit_style: &str) -> (&'static str, &'static str) {
    match fit_style.trim().to_ascii_lowercase().as_str() {
        "fit" => ("6", "0"),
        "stretch" => ("2", "0"),
        "tile" => ("0", "1"),
        "center" => ("0", "0"),
        "span" => ("22", "0"),
        _ => ("10", "0"), // Fill
    }
}

#[cfg(target_os = "windows")]
pub fn set_wallpaper_all(image_path: &Path, fit_style: &str) -> Result<()> {
    if logger::should_skip_os() {
        return Ok(());
    }
    let path_str = image_path.to_string_lossy().to_string();

    // Prefer IDesktopWallpaper COM API for instant multi-monitor support
    if try_com_set_wallpaper(None, &path_str, fit_style).is_ok() {
        update_desktop_registry(&path_str, fit_style);
        return Ok(());
    }

    // Fallback to SystemParametersInfo
    set_wallpaper_spi(&path_str, fit_style)
}

#[cfg(target_os = "windows")]
pub fn set_wallpaper_monitor(monitor_id: &str, image_path: &Path, fit_style: &str) -> Result<()> {
    if logger::should_skip_os() {
        return Ok(());
    }
    let path_str = image_path.to_string_lossy().to_string();
    let mid = if monitor_id.trim().is_empty() || monitor_id == "primary" {
        None
    } else {
        Some(monitor_id)
    };
    try_com_set_wallpaper(mid, &path_str, fit_style)
        .or_else(|_| set_wallpaper_spi(&path_str, fit_style))
}

#[cfg(target_os = "windows")]
fn try_com_set_wallpaper(monitor_id: Option<&str>, path: &str, fit_style: &str) -> Result<()> {
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::UI::Shell::{
        DESKTOP_WALLPAPER_POSITION, DWPOS_CENTER, DWPOS_FILL, DWPOS_FIT, DWPOS_SPAN,
        DWPOS_STRETCH, DWPOS_TILE, DesktopWallpaper, IDesktopWallpaper,
    };
    use windows::core::HSTRING;

    let pos: DESKTOP_WALLPAPER_POSITION = match fit_style.trim().to_ascii_lowercase().as_str() {
        "fit" => DWPOS_FIT,
        "stretch" => DWPOS_STRETCH,
        "tile" => DWPOS_TILE,
        "center" => DWPOS_CENTER,
        "span" => DWPOS_SPAN,
        _ => DWPOS_FILL,
    };

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)
            .map_err(|e| anyhow!("IDesktopWallpaper init failed: {e}"))?;
        let _ = dw.SetPosition(pos);
        let h_path = HSTRING::from(path);
        match monitor_id {
            Some(mid) => {
                let h_mid = HSTRING::from(mid);
                dw.SetWallpaper(&h_mid, &h_path)
                    .map_err(|e| anyhow!("SetWallpaper(monitor) failed: {e}"))?;
            }
            None => {
                dw.SetWallpaper(None, &h_path)
                    .map_err(|e| anyhow!("SetWallpaper(all) failed: {e}"))?;
            }
        }
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn update_desktop_registry(image_path: &str, fit_style: &str) {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegOpenKeyExW, RegSetValueExW,
    };
    use windows::core::w;

    let (style, tile) = fit_style_registry_values(fit_style);
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Control Panel\Desktop"),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_ok()
        {
            for (name, val) in [
                (w!("WallpaperStyle"), style),
                (w!("TileWallpaper"), tile),
                (w!("WallPaper"), image_path),
            ] {
                let wide: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                let _ = RegSetValueExW(hkey, name, Some(0), REG_SZ, Some(bytes));
            }
            let _ = RegCloseKey(hkey);
        }
    }
}

#[cfg(target_os = "windows")]
fn set_wallpaper_spi(image_path: &str, fit_style: &str) -> Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_SETDESKWALLPAPER, SPIF_SENDWININICHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
    };
    use windows::core::PCWSTR;

    update_desktop_registry(image_path, fit_style);
    let wide: Vec<u16> = image_path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr() as *mut _),
            SPIF_UPDATEINIFILE | SPIF_SENDWININICHANGE,
        )
        .map_err(|e| anyhow!("SystemParametersInfoW thất bại: {e}"))?;
        let _ = PCWSTR::null();
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn set_wallpaper_all(_image_path: &Path, _fit_style: &str) -> Result<()> {
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn set_wallpaper_monitor(_monitor_id: &str, _image_path: &Path, _fit_style: &str) -> Result<()> {
    Ok(())
}
