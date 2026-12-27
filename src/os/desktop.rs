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
    pub fn label(&self, primary_word: &str) -> String {
        let p = if self.is_primary {
            format!(" ({primary_word})")
        } else {
            String::new()
        };
        format!("#{}{p} — {}×{}", self.index + 1, self.width, self.height)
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

// ---------------------------------------------------------------------------
// Windows implementation
// ---------------------------------------------------------------------------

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

#[cfg(target_os = "windows")]
struct ComGuard(bool);

#[cfg(target_os = "windows")]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

#[cfg(target_os = "windows")]
pub fn list_monitors() -> Vec<MonitorInfo> {
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};

    let mut out = Vec::new();
    unsafe {
        let _com = ComGuard(CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok());
        let Ok(dw): Result<IDesktopWallpaper, _> =
            CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)
        else {
            let (w, h) = primary_screen_size();
            return vec![default_primary_monitor(w, h)];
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
                Some(r) => (
                    r.left,
                    r.top,
                    (r.right - r.left).max(1),
                    (r.bottom - r.top).max(1),
                ),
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
        out.push(default_primary_monitor(w, h));
    }
    out
}

#[cfg(target_os = "windows")]
pub fn set_wallpaper_all(image_path: &Path, fit_style: &str) -> Result<()> {
    if logger::should_skip_os() {
        return Ok(());
    }
    let path_str = image_path.to_string_lossy().to_string();
    if try_com_set_wallpaper(None, &path_str, fit_style).is_ok() {
        update_desktop_registry(&path_str, fit_style);
        return Ok(());
    }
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
        let _com = ComGuard(CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok());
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
        .map_err(|e| anyhow!("SystemParametersInfoW failed: {e}"))?;
        let _ = PCWSTR::null();
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// macOS implementation (AppleScript / System Events)
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
pub fn primary_screen_size() -> (u32, u32) {
    let out = std::process::Command::new("osascript")
        .args(["-e", "tell application \"Finder\" to get bounds of window of desktop"])
        .output();
    if let Ok(o) = out
        && o.status.success()
    {
        let txt = String::from_utf8_lossy(&o.stdout);
        let nums: Vec<i32> = txt
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
        if nums.len() == 4 {
            let w = nums[2] - nums[0];
            let h = nums[3] - nums[1];
            if w >= 800 && h >= 600 {
                return (w as u32, h as u32);
            }
        }
    }
    (1920, 1080)
}

#[cfg(target_os = "macos")]
pub fn list_monitors() -> Vec<MonitorInfo> {
    if let Ok(out) = std::process::Command::new("system_profiler")
        .args(["SPDisplaysDataType", "-json"])
        .output()
        && out.status.success()
        && let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout)
        && let Some(gpus) = val.get("SPDisplaysDataType").and_then(|v| v.as_array())
    {
        let mut monitors = Vec::new();
        let mut cur_x = 0i32;
        for gpu in gpus {
            let Some(ndrv) = gpu.get("spdisplays_ndrvs").and_then(|v| v.as_array()) else {
                continue;
            };
            for disp in ndrv {
                let res_str = disp
                    .get("_spdisplays_resolution")
                    .or_else(|| disp.get("spdisplays_resolution"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let dims: Vec<i32> = res_str
                    .split(|c: char| !c.is_ascii_digit())
                    .filter(|s| !s.is_empty())
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if dims.len() >= 2 && dims[0] >= 640 && dims[1] >= 480 {
                    let is_main = disp
                        .get("spdisplays_main")
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| s.eq_ignore_ascii_case("spdisplays_yes"));
                    let idx = monitors.len();
                    monitors.push(MonitorInfo {
                        id: format!("desktop_{}", idx + 1),
                        index: idx,
                        x: cur_x,
                        y: 0,
                        width: dims[0],
                        height: dims[1],
                        is_primary: is_main || idx == 0,
                    });
                    cur_x += dims[0];
                }
            }
        }
        if !monitors.is_empty() {
            return monitors;
        }
    }

    let (w, h) = primary_screen_size();
    let out = std::process::Command::new("osascript")
        .args(["-e", "tell application \"System Events\" to get count of desktops"])
        .output();
    let count = out
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<usize>().ok())
        .unwrap_or(1)
        .max(1);
    (0..count)
        .map(|i| MonitorInfo {
            id: format!("desktop_{}", i + 1),
            index: i,
            x: (i as i32) * (w as i32),
            y: 0,
            width: w as i32,
            height: h as i32,
            is_primary: i == 0,
        })
        .collect()
}

#[cfg(target_os = "macos")]
pub fn set_wallpaper_all(image_path: &Path, _fit_style: &str) -> Result<()> {
    if logger::should_skip_os() {
        return Ok(());
    }
    let abs = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let path_str = abs.to_string_lossy().to_string();
    let out = std::process::Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "tell application \"System Events\" to set picture of every desktop to (item 1 of argv)",
            "-e",
            "end run",
            &path_str,
        ])
        .output()
        .map_err(|e| anyhow!("osascript failed: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!("macOS set wallpaper failed: {}", err.trim()));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn set_wallpaper_monitor(monitor_id: &str, image_path: &Path, fit_style: &str) -> Result<()> {
    if logger::should_skip_os() {
        return Ok(());
    }
    let Some(idx_str) = monitor_id.strip_prefix("desktop_") else {
        return set_wallpaper_all(image_path, fit_style);
    };
    let Ok(idx) = idx_str.parse::<usize>() else {
        return set_wallpaper_all(image_path, fit_style);
    };
    let abs = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let path_str = abs.to_string_lossy().to_string();
    let idx_arg = idx.to_string();
    let out = std::process::Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "tell application \"System Events\" to set picture of desktop ((item 1 of argv) as integer) to (item 2 of argv)",
            "-e",
            "end run",
            &idx_arg,
            &path_str,
        ])
        .output()
        .map_err(|e| anyhow!("osascript failed: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!(
            "macOS set wallpaper for monitor {monitor_id} failed: {}",
            err.trim()
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Linux implementation (GNOME, KDE, XFCE, Hyprland/Sway, feh fallback)
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
pub fn primary_screen_size() -> (u32, u32) {
    let mons = list_monitors();
    if let Some(m) = mons.iter().find(|m| m.is_primary).or_else(|| mons.first())
        && m.width >= 640
        && m.height >= 480
    {
        return (m.width as u32, m.height as u32);
    }
    (1920, 1080)
}

#[cfg(target_os = "linux")]
pub fn list_monitors() -> Vec<MonitorInfo> {
    let mut out = Vec::new();

    // Hyprland (Wayland)
    if std::env::var("HYPRLAND_INSTANCE_SIGNATURE").is_ok()
        && let Ok(cmd) = std::process::Command::new("hyprctl")
            .args(["monitors", "-j"])
            .output()
        && cmd.status.success()
        && let Ok(arr) = serde_json::from_slice::<Vec<serde_json::Value>>(&cmd.stdout)
    {
        for (idx, m) in arr.iter().enumerate() {
            let id = m
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("primary")
                .to_string();
            let w = m.get("width").and_then(|v| v.as_i64()).unwrap_or(1920) as i32;
            let h = m.get("height").and_then(|v| v.as_i64()).unwrap_or(1080) as i32;
            let x = m.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let y = m.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let focused = m.get("focused").and_then(|v| v.as_bool()).unwrap_or(idx == 0);
            out.push(MonitorInfo {
                id,
                index: idx,
                x,
                y,
                width: w.max(1),
                height: h.max(1),
                is_primary: focused || idx == 0,
            });
        }
        if !out.is_empty() {
            return out;
        }
    }

    // X11 / XWayland via xrandr
    if let Ok(cmd) = std::process::Command::new("xrandr")
        .args(["--listmonitors"])
        .output()
        && cmd.status.success()
    {
        let txt = String::from_utf8_lossy(&cmd.stdout);
        for line in txt.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                // In `xrandr --listmonitors`, '+' means active and '*' means primary.
                let is_primary = parts[1].contains('*');
                let id = parts.last().copied().unwrap_or("primary").to_string();
                let geom = parts[2];
                // Format: 1920/527x1080/296+0+0
                if let Some((wh, xy)) = geom.split_once('+')
                    && let Some((w_raw, h_raw)) = wh.split_once('x')
                {
                    let w: i32 = w_raw.split('/').next().unwrap_or("1920").parse().unwrap_or(1920);
                    let h: i32 = h_raw.split('/').next().unwrap_or("1080").parse().unwrap_or(1080);
                    let mut xyp = xy.split('+');
                    let x: i32 = xyp.next().unwrap_or("0").parse().unwrap_or(0);
                    let y: i32 = xyp.next().unwrap_or("0").parse().unwrap_or(0);
                    out.push(MonitorInfo {
                        id,
                        index: out.len(),
                        x,
                        y,
                        width: w.max(1),
                        height: h.max(1),
                        is_primary,
                    });
                }
            }
        }
    }
    if out.is_empty() {
        out.push(default_primary_monitor(1920, 1080));
    }
    out
}

#[cfg(target_os = "linux")]
pub fn set_wallpaper_all(image_path: &Path, fit_style: &str) -> Result<()> {
    if logger::should_skip_os() {
        return Ok(());
    }
    let abs = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let path_str = abs.to_string_lossy().to_string();
    let uri = crate::os::platform::path_to_file_uri(&abs);
    let desktop_env = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();

    let gnome_opt = match fit_style.trim().to_ascii_lowercase().as_str() {
        "fit" => "scaled",
        "stretch" => "stretched",
        "tile" => "wallpaper",
        "center" => "centered",
        "span" => "spanned",
        _ => "zoom",
    };

    // 1. GNOME / Ubuntu / Pop!_OS / Budgie
    if desktop_env.contains("gnome") || desktop_env.contains("unity") || desktop_env.contains("budgie") {
        let ok_light = run_ok("gsettings", &["set", "org.gnome.desktop.background", "picture-uri", &uri]);
        let ok_dark = run_ok("gsettings", &["set", "org.gnome.desktop.background", "picture-uri-dark", &uri]);
        let _ = run_ok("gsettings", &["set", "org.gnome.desktop.background", "picture-options", gnome_opt]);
        if ok_light || ok_dark {
            return Ok(());
        }
    }

    // 2. Cinnamon
    if desktop_env.contains("cinnamon")
        && run_ok("gsettings", &["set", "org.cinnamon.desktop.background", "picture-uri", &uri])
    {
        let _ = run_ok("gsettings", &["set", "org.cinnamon.desktop.background", "picture-options", gnome_opt]);
        return Ok(());
    }

    // 3. KDE Plasma
    if (desktop_env.contains("kde") || desktop_env.contains("plasma"))
        && run_ok("plasma-apply-wallpaperimage", &[&path_str])
    {
        return Ok(());
    }

    // 4. XFCE
    if desktop_env.contains("xfce") {
        let mut xfce_ok = false;
        if let Ok(out) = std::process::Command::new("xfconf-query")
            .args(["-c", "xfce4-desktop", "-l"])
            .output()
            && out.status.success()
        {
            let props = String::from_utf8_lossy(&out.stdout);
            for prop in props.lines().filter(|l| l.ends_with("/last-image")) {
                if run_ok("xfconf-query", &["-c", "xfce4-desktop", "-p", prop, "-s", &path_str]) {
                    xfce_ok = true;
                }
            }
        }
        if !xfce_ok {
            xfce_ok = run_ok(
                "xfconf-query",
                &[
                    "-c",
                    "xfce4-desktop",
                    "-p",
                    "/backdrop/screen0/monitor0/workspace0/last-image",
                    "-s",
                    &path_str,
                ],
            );
        }
        if xfce_ok {
            return Ok(());
        }
    }

    // 5. Wayland compositors (swww / hyprpaper)
    if run_ok("swww", &["img", &path_str]) {
        return Ok(());
    }

    // 6. Generic X11 fallback (feh)
    let feh_flag = match fit_style.trim().to_ascii_lowercase().as_str() {
        "fit" => "--bg-max",
        "stretch" => "--bg-scale",
        "tile" => "--bg-tile",
        "center" => "--bg-center",
        _ => "--bg-fill",
    };
    if run_ok("feh", &[feh_flag, &path_str]) {
        return Ok(());
    }

    // 7. Last resort: try gsettings even when XDG_CURRENT_DESKTOP is unset
    let ok_light = run_ok("gsettings", &["set", "org.gnome.desktop.background", "picture-uri", &uri]);
    let ok_dark = run_ok("gsettings", &["set", "org.gnome.desktop.background", "picture-uri-dark", &uri]);
    if ok_light || ok_dark {
        return Ok(());
    }

    Err(anyhow!(
        "No supported desktop wallpaper backend found (tried gsettings, plasma-apply-wallpaperimage, xfconf-query, swww, feh)."
    ))
}

#[cfg(target_os = "linux")]
pub fn set_wallpaper_monitor(monitor_id: &str, image_path: &Path, fit_style: &str) -> Result<()> {
    if logger::should_skip_os() {
        return Ok(());
    }
    let abs = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let path_str = abs.to_string_lossy().to_string();

    if !monitor_id.trim().is_empty() && monitor_id != "primary" {
        // swww supports per-output wallpapers natively on Wayland.
        if run_ok("swww", &["img", "-o", monitor_id, &path_str]) {
            return Ok(());
        }
        // Hyprpaper IPC per-output wallpaper.
        if std::env::var("HYPRLAND_INSTANCE_SIGNATURE").is_ok() {
            let _ = run_ok("hyprctl", &["hyprpaper", "preload", &path_str]);
            let spec = format!("{monitor_id},{path_str}");
            if run_ok("hyprctl", &["hyprpaper", "wallpaper", &spec]) {
                return Ok(());
            }
        }
        logger::warn(&format!(
            "Per-monitor wallpaper is not supported by the active Linux desktop backend for output '{monitor_id}'; falling back to setting all displays."
        ));
    }

    set_wallpaper_all(image_path, fit_style)
}

#[cfg(target_os = "linux")]
fn run_ok(bin: &str, args: &[&str]) -> bool {
    std::process::Command::new(bin)
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(not(target_os = "macos"))]
fn default_primary_monitor(w: u32, h: u32) -> MonitorInfo {
    MonitorInfo {
        id: "primary".to_string(),
        index: 0,
        x: 0,
        y: 0,
        width: w as i32,
        height: h as i32,
        is_primary: true,
    }
}

#[cfg(target_os = "windows")]
pub fn fit_style_registry_values(fit_style: &str) -> (&'static str, &'static str) {
    match fit_style.trim().to_ascii_lowercase().as_str() {
        "fit" => ("6", "0"),
        "stretch" => ("2", "0"),
        "tile" => ("0", "1"),
        "center" => ("0", "0"),
        "span" => ("22", "0"),
        _ => ("10", "0"),
    }
}
