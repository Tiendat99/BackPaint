use anyhow::{Result, anyhow};
use std::path::PathBuf;
#[cfg(not(target_os = "linux"))]
use std::process::Command;

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const MENU_SUBKEY: &str = r"Software\Classes\DesktopBackground\Shell\BackPaint";
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const LEGACY_MENU_KEYS: &[&str] = &[
    "ChangeWallpaper",
    "Wallcraft",
    "WallpaperChanger",
    "AutoWallpaper",
];
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const LEGACY_TASK_NAMES: &[&str] = &[
    "AutoWallpaper",
    "Wallcraft",
    "WallpaperChanger",
    "ChangeWallpaper",
];
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const TASK_NAME: &str = "BackPaint";
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const LEGACY_SIGNATURES: &[&str] = &[
    "wallcraft",
    "wallpaperchanger",
    "changewallpaper",
    "autowallpaper",
    "backpaint",
];

#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyCleanupReport {
    pub removed_hkcu_menus: Vec<String>,
    pub removed_tasks: Vec<String>,
    pub remaining_hklm_menus: Vec<String>,
    pub remaining_tasks: Vec<String>,
}

impl LegacyCleanupReport {
    pub fn removed_any(&self) -> bool {
        !self.removed_hkcu_menus.is_empty() || !self.removed_tasks.is_empty()
    }

    pub fn has_remaining(&self) -> bool {
        !self.remaining_hklm_menus.is_empty() || !self.remaining_tasks.is_empty()
    }
}

#[derive(Debug, Clone, Default)]
pub struct TaskInfo {
    pub exists: bool,
    pub command: String,
    pub arguments: String,
    pub interval: String,
    pub delay: String,
    pub disallow_on_batteries: bool,
}

pub fn exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("BackPaint.exe"))
}

pub fn exe_path_str() -> String {
    exe_path().to_string_lossy().to_string()
}

pub fn get_menu_command_hkcu() -> String {
    let sub = read_reg_default_sz(true, &format!(r"{MENU_SUBKEY}\shell\01_new\command"));
    if !sub.is_empty() {
        return sub;
    }
    read_reg_default_sz(true, &format!(r"{MENU_SUBKEY}\command"))
}

#[allow(dead_code)]
pub fn get_menu_command_hklm() -> String {
    read_reg_default_sz(
        false,
        r"SOFTWARE\Classes\DesktopBackground\Shell\ChangeWallpaper\command",
    )
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn is_legacy_menu_command(key_name: &str, command: &str) -> bool {
    if key_name.eq_ignore_ascii_case("BackPaint") {
        return false;
    }
    let is_known_key = LEGACY_MENU_KEYS
        .iter()
        .any(|k| k.eq_ignore_ascii_case(key_name));
    if !is_known_key {
        return false;
    }
    let lower_cmd = command.trim().to_ascii_lowercase();
    if lower_cmd.is_empty() {
        // Only treat empty-command entries as legacy for our exact historical app names,
        // avoiding false positives on unrelated cascading menus named "ChangeWallpaper".
        return key_name.eq_ignore_ascii_case("Wallcraft")
            || key_name.eq_ignore_ascii_case("WallpaperChanger");
    }
    LEGACY_SIGNATURES.iter().any(|sig| lower_cmd.contains(sig))
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn is_legacy_task_xml(task_name: &str, xml: &str) -> bool {
    let clean_name = task_name.trim_start_matches('\\');
    if clean_name.eq_ignore_ascii_case(TASK_NAME) {
        return false;
    }
    let lower_xml = xml.to_ascii_lowercase();
    if !lower_xml.contains("<task") {
        return false;
    }
    let cmd = extract_xml_tag(xml, "Command").to_ascii_lowercase();
    let desc = extract_xml_tag(xml, "Description").to_ascii_lowercase();
    LEGACY_SIGNATURES
        .iter()
        .any(|sig| cmd.contains(sig) || desc.contains(sig))
}

#[cfg(target_os = "windows")]
fn find_legacy_menus_in_root(hkcu: bool) -> Vec<String> {
    let base = if hkcu {
        r"Software\Classes\DesktopBackground\Shell"
    } else {
        r"SOFTWARE\Classes\DesktopBackground\Shell"
    };
    let mut found = Vec::new();
    for key in LEGACY_MENU_KEYS {
        let key_path = format!(r"{base}\{key}");
        if !reg_key_exists(hkcu, &key_path) {
            continue;
        }
        let cmd = read_reg_default_sz(hkcu, &format!(r"{key_path}\command"));
        if is_legacy_menu_command(key, &cmd) {
            found.push((*key).to_string());
        }
    }
    found
}

#[cfg(not(target_os = "windows"))]
fn find_legacy_menus_in_root(_hkcu: bool) -> Vec<String> {
    Vec::new()
}

pub fn find_legacy_hkcu_menus() -> Vec<String> {
    find_legacy_menus_in_root(true)
}

pub fn find_legacy_hklm_menus() -> Vec<String> {
    find_legacy_menus_in_root(false)
}

pub fn find_legacy_tasks() -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        let mut found = Vec::new();
        for name in LEGACY_TASK_NAMES {
            let xml = run_hidden_capture("schtasks.exe", &["/Query", "/TN", name, "/XML"]);
            if is_legacy_task_xml(name, &xml) {
                found.push((*name).to_string());
            }
        }
        found
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

/// Automatically removes legacy right-click menus (HKCU) and scheduled tasks
/// that do not require UAC elevation. Never deletes current BackPaint entries.
#[cfg(target_os = "windows")]
pub fn cleanup_legacy_non_elevated() -> LegacyCleanupReport {
    let mut report = LegacyCleanupReport::default();
    if crate::logger::should_skip_os() {
        return report;
    }

    for key in find_legacy_hkcu_menus() {
        let full = format!(r"HKCU\Software\Classes\DesktopBackground\Shell\{key}");
        let ok = Command::new("reg.exe")
            .args(["delete", &full, "/f"])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if ok {
            crate::logger::info(&format!("Removed legacy context menu: {full}"));
            report.removed_hkcu_menus.push(key);
        }
    }

    for name in find_legacy_tasks() {
        let ok = Command::new("schtasks.exe")
            .args(["/Delete", "/TN", &name, "/F"])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if ok {
            crate::logger::info(&format!("Removed legacy scheduled task: \\{name}"));
            report.removed_tasks.push(name);
        } else {
            report.remaining_tasks.push(name);
        }
    }

    report.remaining_hklm_menus = find_legacy_hklm_menus();
    report
}

#[cfg(not(target_os = "windows"))]
pub fn cleanup_legacy_non_elevated() -> LegacyCleanupReport {
    LegacyCleanupReport::default()
}

pub fn is_menu_pointing_to_self() -> bool {
    let exe = exe_path_str();
    let expected_sub = format!("\"{exe}\" --next --force");
    let expected_legacy = format!("\"{exe}\" --next");
    let cur = get_menu_command_hkcu();
    !cur.is_empty()
        && (cur.trim().eq_ignore_ascii_case(&expected_sub)
            || cur.trim().eq_ignore_ascii_case(&expected_legacy))
}

#[cfg(target_os = "windows")]
fn ensure_menu_icon_path() -> PathBuf {
    const ICO_BYTES: &[u8] = include_bytes!("../../assets/app.ico");
    let hash = crate::updater::sha256_hex(ICO_BYTES);
    let short_hash = &hash[..8];
    let dir = crate::logger::ensure_dir(&crate::logger::app_data_dir().join("icons"));
    let target = dir.join(format!("backpaint_{short_hash}.ico"));
    if !target.exists() {
        // Remove stale icon files from older versions so the folder stays clean.
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p != target
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("ico"))
                {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        let _ = crate::config::atomic_write_bytes(&target, ICO_BYTES);
    }
    target
}

#[cfg(target_os = "windows")]
fn notify_shell_assoc_changed() {
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

/// Refreshes the Windows Desktop right-click menu icon silently if the menu is already
/// installed for this binary and still points to the old `{exe},0` or an older `.ico` hash.
#[cfg(target_os = "windows")]
pub fn refresh_menu_icon_if_registered() {
    if crate::logger::should_skip_os() || !is_menu_pointing_to_self() {
        return;
    }
    let expected_icon = format!("{},0", ensure_menu_icon_path().display());
    let current_icon = read_reg_named_sz(true, MENU_SUBKEY, "Icon");
    if !current_icon.eq_ignore_ascii_case(&expected_icon) {
        let cfg = crate::config::AppConfig::load();
        if let Err(e) = install_menu_hkcu(&cfg.menu_label) {
            crate::logger::warn(&format!("Could not refresh context menu icon: {e}"));
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn refresh_menu_icon_if_registered() {}

#[cfg(target_os = "windows")]
pub fn install_menu_hkcu(label: &str) -> Result<()> {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, RegCloseKey, RegCreateKeyExW,
    };

    let s = crate::i18n::Strings::get(crate::config::AppConfig::load().lang());
    let root_label = if label.trim().is_empty() {
        crate::config::APP_DISPLAY_NAME
    } else {
        label.trim()
    };
    let exe = exe_path_str();
    let ico_path = ensure_menu_icon_path();
    let icon = format!("{},0", ico_path.display());

    // Clean old flat command subkey if migrating from v1.0/v1.1.
    let _ = Command::new("reg.exe")
        .args(["delete", &format!(r"HKCU\{MENU_SUBKEY}"), "/f"])
        .creation_flags(0x0800_0000)
        .status();

    let create_key = |sub: &str| -> Result<windows::Win32::System::Registry::HKEY> {
        let mut hkey = Default::default();
        let sub_w: Vec<u16> = sub.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                windows::core::PCWSTR(sub_w.as_ptr()),
                Some(0),
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut hkey,
                None,
            )
            .ok()
            .map_err(|e| anyhow!("HKCU key create failed ({sub}): {e}"))?;
        }
        Ok(hkey)
    };

    // Parent cascading submenu key
    let hroot = create_key(MENU_SUBKEY)?;
    let root_res = unsafe {
        let r = set_reg_sz(hroot, Some("MUIVerb"), root_label)
            .and_then(|_| set_reg_sz(hroot, Some("Icon"), &icon))
            .and_then(|_| set_reg_sz(hroot, Some("SubCommands"), ""));
        let _ = RegCloseKey(hroot);
        r
    };
    root_res?;

    let items: [(&str, &str, String, bool); 6] = [
        ("01_new", s.new_wallpaper, format!("\"{exe}\" --next --force"), false),
        ("02_prev", s.prev_wallpaper, format!("\"{exe}\" --prev"), false),
        ("03_next", s.next_wallpaper, format!("\"{exe}\" --forward"), false),
        ("04_fav", s.save_favorite, format!("\"{exe}\" --favorite"), false),
        ("05_icons", s.toggle_desktop_icons, format!("\"{exe}\" --toggle-icons"), true),
        ("06_open", s.open_app, format!("\"{exe}\""), true),
    ];

    for (key, verb, cmd, sep_before) in items {
        let item_sub = format!(r"{MENU_SUBKEY}\shell\{key}");
        let hitem = create_key(&item_sub)?;
        let item_res = unsafe {
            let mut r = set_reg_sz(hitem, Some("MUIVerb"), verb);
            if r.is_ok() && sep_before {
                let ecf_sep: u32 = 0x20; // ECF_SEPARATORBEFORE
                let _ = windows::Win32::System::Registry::RegSetValueExW(
                    hitem,
                    windows::core::w!("CommandFlags"),
                    Some(0),
                    windows::Win32::System::Registry::REG_DWORD,
                    Some(&ecf_sep.to_le_bytes()),
                );
            }
            if r.is_ok() && key == "06_open" {
                r = set_reg_sz(hitem, Some("Icon"), &icon);
            }
            let _ = RegCloseKey(hitem);
            r
        };
        item_res?;

        let cmd_sub = format!(r"{item_sub}\command");
        let hcmd = create_key(&cmd_sub)?;
        let cmd_res = unsafe {
            let r = set_reg_sz(hcmd, None, &cmd);
            let _ = RegCloseKey(hcmd);
            r
        };
        cmd_res?;
    }

    let _ = cleanup_legacy_non_elevated();
    notify_shell_assoc_changed();
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn install_menu_hkcu(_label: &str) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        install_linux_desktop_entry();
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn remove_menu_hkcu() -> Result<()> {
    let _ = Command::new("reg.exe")
        .args(["delete", &format!(r"HKCU\{MENU_SUBKEY}"), "/f"])
        .creation_flags(0x0800_0000)
        .status();
    notify_shell_assoc_changed();
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn remove_menu_hkcu() -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        if let Some(data_dir) = dirs::data_dir() {
            let _ = std::fs::remove_file(data_dir.join("applications/backpaint.desktop"));
        }
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn cleanup_legacy_elevated() -> Result<String> {
    let hklm_keys = find_legacy_hklm_menus();
    let tasks = find_legacy_tasks();
    if hklm_keys.is_empty() && tasks.is_empty() {
        return Ok("Không còn mục cũ nào cần dọn dẹp.".to_string());
    }

    let mut commands = vec!["set rc=0".to_string()];
    for key in &hklm_keys {
        commands.push(format!(
            r#"reg.exe delete "HKLM\SOFTWARE\Classes\DesktopBackground\Shell\{key}" /f || set rc=1"#
        ));
    }
    for task in &tasks {
        commands.push(format!(
            r#"schtasks.exe /Delete /TN "{task}" /F || set rc=1"#
        ));
    }
    commands.push("exit /b %rc%".to_string());

    let joined = commands.join(" & ");
    let args = format!("/C {joined}");
    let code = run_elevated("cmd.exe", &args)?;
    if code == 0 {
        crate::logger::info(&format!(
            "Đã dọn mục cũ bằng quyền Admin (HKLM: {:?}, Tasks: {:?}).",
            hklm_keys, tasks
        ));
        Ok("Đã dọn dẹp sạch các mục menu và tác vụ lịch cũ.".to_string())
    } else {
        Err(anyhow!("Dọn dẹp thoát với mã lỗi {code}"))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn cleanup_legacy_elevated() -> Result<String> {
    Err(anyhow!("Chỉ hỗ trợ trên Windows"))
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn parse_run_command(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (String::new(), String::new());
    }
    if let Some(after_open) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = after_open.find('"') {
            let cmd = after_open[..end_quote].to_string();
            let args = after_open[end_quote + 1..].trim().to_string();
            return (cmd, args);
        }
        return (after_open.to_string(), String::new());
    }
    match trimmed.split_once(char::is_whitespace) {
        Some((cmd, args)) => (cmd.to_string(), args.trim().to_string()),
        None => (trimmed.to_string(), String::new()),
    }
}

#[cfg(target_os = "windows")]
fn read_hkcu_run_value() -> String {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };
    use windows::core::{PCWSTR, w};

    let sub_w: Vec<u16> = RUN_SUBKEY.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return String::new();
        }
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let ok = RegQueryValueExW(
            hkey,
            w!("BackPaint"),
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut len),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if !ok || len < 2 {
            return String::new();
        }
        let u16_len = (len as usize / 2).min(buf.len());
        String::from_utf16_lossy(&buf[..u16_len])
            .trim_end_matches('\0')
            .to_string()
    }
}

#[cfg(target_os = "windows")]
fn write_hkcu_run_value(value: &str) -> Result<()> {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, RegCloseKey, RegCreateKeyExW,
    };
    use windows::core::PCWSTR;

    let sub_w: Vec<u16> = RUN_SUBKEY.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hkey = Default::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
        .ok()
        .map_err(|e| anyhow!("Cannot open HKCU Run key: {e}"))?;
        let res = set_reg_sz(hkey, Some("BackPaint"), value);
        let _ = RegCloseKey(hkey);
        res
    }
}

#[cfg(target_os = "windows")]
fn delete_hkcu_run_value() {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    };
    use windows::core::{PCWSTR, w};

    let sub_w: Vec<u16> = RUN_SUBKEY.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_ok()
        {
            let _ = RegDeleteValueW(hkey, w!("BackPaint"));
            let _ = RegCloseKey(hkey);
        }
    }
}

#[cfg(target_os = "windows")]
pub fn get_task_info() -> TaskInfo {
    let mut info = TaskInfo::default();
    let run_cmd = read_hkcu_run_value();
    if !run_cmd.is_empty() {
        let (cmd, args) = parse_run_command(&run_cmd);
        info.exists = true;
        info.command = cmd;
        info.arguments = args;
        return info;
    }

    let xml = run_hidden_capture("schtasks.exe", &["/Query", "/TN", TASK_NAME, "/XML"]);
    if !xml.to_ascii_lowercase().contains("<task") {
        return info;
    }
    info.exists = true;
    info.command = extract_xml_tag(&xml, "Command").trim_matches('"').to_string();
    info.arguments = extract_xml_tag(&xml, "Arguments");
    info.interval = extract_xml_tag(&xml, "Interval");
    info.delay = extract_xml_tag(&xml, "Delay");
    info.disallow_on_batteries =
        extract_xml_tag(&xml, "DisallowStartIfOnBatteries").eq_ignore_ascii_case("true");
    info
}

#[cfg(target_os = "macos")]
fn macos_plist_path() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join("Library/LaunchAgents/com.backpaint.app.plist"))
}

#[cfg(target_os = "macos")]
pub fn get_task_info() -> TaskInfo {
    let mut info = TaskInfo::default();
    if let Some(p) = macos_plist_path()
        && p.exists()
    {
        let xml = std::fs::read_to_string(&p).unwrap_or_default();
        info.exists = true;
        // Parse first <string> inside ProgramArguments array.
        if let Some(pa_idx) = xml.find("<key>ProgramArguments</key>") {
            let rest = &xml[pa_idx..];
            if let Some(arr_start) = rest.find("<array>") {
                let arr = &rest[arr_start + 7..];
                let arr_end = arr.find("</array>").unwrap_or(arr.len());
                let slice = &arr[..arr_end];
                let mut strings = Vec::new();
                let mut cur = slice;
                while let Some(s) = cur.find("<string>") {
                    let after = &cur[s + 8..];
                    if let Some(e) = after.find("</string>") {
                        strings.push(after[..e].trim().to_string());
                        cur = &after[e + 9..];
                    } else {
                        break;
                    }
                }
                if let Some(first) = strings.first() {
                    info.command = first
                        .replace("&amp;", "&")
                        .replace("&lt;", "<")
                        .replace("&gt;", ">")
                        .replace("&quot;", "\"")
                        .replace("&apos;", "'");
                }
                if strings.len() > 1 {
                    info.arguments = strings[1..].join(" ");
                }
            }
        }
    }
    info
}

#[cfg(target_os = "linux")]
fn linux_autostart_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("autostart/backpaint.desktop"))
}

#[cfg(target_os = "linux")]
fn escape_desktop_exec(exe: &str) -> String {
    let clean = exe.replace(['\r', '\n'], "");
    clean
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`")
        .replace('%', "%%")
}

#[cfg(target_os = "linux")]
fn install_linux_desktop_entry() {
    if let Some(data_dir) = dirs::data_dir() {
        let apps = data_dir.join("applications");
        let _ = std::fs::create_dir_all(&apps);
        let exe = escape_desktop_exec(&exe_path_str());
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Back Pain't\nComment=Lightweight wallpaper manager & spine savior\nExec=\"{exe}\"\nIcon=backpaint\nCategories=Utility;Graphics;\nTerminal=false\n"
        );
        let _ = std::fs::write(apps.join("backpaint.desktop"), entry);
    }
}

#[cfg(target_os = "linux")]
pub fn get_task_info() -> TaskInfo {
    let mut info = TaskInfo::default();
    if let Some(p) = linux_autostart_path()
        && p.exists()
    {
        let content = std::fs::read_to_string(&p).unwrap_or_default();
        info.exists = true;
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                continue;
            }
            if let Some(val) = trimmed.strip_prefix("Exec=") {
                let (cmd, args) = parse_run_command(val);
                info.command = cmd;
                info.arguments = args;
                break;
            }
        }
    }
    info
}

pub fn is_task_pointing_to_self(info: &TaskInfo) -> bool {
    if !info.exists {
        return false;
    }
    let self_exe = exe_path_str();
    info.command.trim_matches('"').eq_ignore_ascii_case(&self_exe)
        && info.arguments.to_ascii_lowercase().contains("--next")
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn build_task_xml(exe: &str, interval_minutes: i32, logon_delay_seconds: i32) -> String {
    let escaped_exe = xml_escape(exe);
    let delay_xml = if logon_delay_seconds > 0 {
        format!("      <Delay>PT{logon_delay_seconds}S</Delay>\r\n")
    } else {
        String::new()
    };
    let rep_xml = if interval_minutes > 0 {
        format!(
            "      <Repetition>\r\n        <Interval>PT{interval_minutes}M</Interval>\r\n        <StopAtDurationEnd>false</StopAtDurationEnd>\r\n      </Repetition>\r\n"
        )
    } else {
        String::new()
    };

    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n\
<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n\
  <RegistrationInfo>\r\n\
    <Description>Tu dong doi hinh nen Desktop/Lock Screen bang BackPaint</Description>\r\n\
    <URI>\\{TASK_NAME}</URI>\r\n\
  </RegistrationInfo>\r\n\
  <Triggers>\r\n\
    <LogonTrigger>\r\n\
      <Enabled>true</Enabled>\r\n\
{delay_xml}{rep_xml}    </LogonTrigger>\r\n\
  </Triggers>\r\n\
  <Principals>\r\n\
    <Principal id=\"Author\">\r\n\
      <LogonType>InteractiveToken</LogonType>\r\n\
      <RunLevel>LeastPrivilege</RunLevel>\r\n\
    </Principal>\r\n\
  </Principals>\r\n\
  <Settings>\r\n\
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\r\n\
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\r\n\
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\r\n\
    <AllowHardTerminate>true</AllowHardTerminate>\r\n\
    <StartWhenAvailable>true</StartWhenAvailable>\r\n\
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>\r\n\
    <AllowStartOnDemand>true</AllowStartOnDemand>\r\n\
    <Enabled>true</Enabled>\r\n\
    <Hidden>false</Hidden>\r\n\
    <ExecutionTimeLimit>PT5M</ExecutionTimeLimit>\r\n\
  </Settings>\r\n\
  <Actions Context=\"Author\">\r\n\
    <Exec>\r\n\
      <Command>\"{escaped_exe}\"</Command>\r\n\
      <Arguments>--next</Arguments>\r\n\
    </Exec>\r\n\
  </Actions>\r\n\
</Task>\r\n"
    )
}

#[cfg(target_os = "windows")]
pub fn install_or_update_task(_interval_minutes: i32, _logon_delay_seconds: i32) -> Result<String> {
    let exe = exe_path_str();
    let run_value = format!("\"{exe}\" --next");
    write_hkcu_run_value(&run_value)?;
    // Best-effort non-elevated cleanup of any old BackPaint scheduled task (never prompts UAC).
    let _ = Command::new("schtasks.exe")
        .args(["/Delete", "/TN", TASK_NAME, "/F"])
        .creation_flags(0x0800_0000)
        .output();
    let _ = cleanup_legacy_non_elevated();
    Ok("OK".to_string())
}

#[cfg(target_os = "macos")]
pub fn install_or_update_task(interval_minutes: i32, _logon_delay_seconds: i32) -> Result<String> {
    let path = macos_plist_path().ok_or_else(|| anyhow!("No home directory"))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let exe = xml_escape(&exe_path_str());
    let interval_xml = if interval_minutes > 0 {
        let secs = (interval_minutes as i64).saturating_mul(60);
        format!("  <key>StartInterval</key>\n  <integer>{secs}</integer>\n")
    } else {
        String::new()
    };
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
  <key>Label</key><string>com.backpaint.app</string>\n\
  <key>ProgramArguments</key>\n  <array>\n    <string>{exe}</string>\n    <string>--next</string>\n  </array>\n  <key>RunAtLoad</key><true/>\n\
{interval_xml}</dict>\n</plist>\n"
    );
    let path_str = path.to_string_lossy().to_string();
    // Unload first so updated interval or binary path takes effect immediately.
    let _ = Command::new("launchctl")
        .args(["unload", "-w", &path_str])
        .output();
    std::fs::write(&path, plist)?;
    let load_out = Command::new("launchctl")
        .args(["load", "-w", &path_str])
        .output();
    if let Ok(o) = load_out
        && !o.status.success()
    {
        crate::logger::warn(&format!(
            "launchctl load failed: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    Ok("LaunchAgent installed".to_string())
}

#[cfg(target_os = "linux")]
pub fn install_or_update_task(_interval_minutes: i32, _logon_delay_seconds: i32) -> Result<String> {
    let path = linux_autostart_path().ok_or_else(|| anyhow!("No config directory"))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let exe = escape_desktop_exec(&exe_path_str());
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nName=Back Pain't\nExec=\"{exe}\" --next\nHidden=false\nX-GNOME-Autostart-enabled=true\n"
    );
    std::fs::write(&path, desktop)?;
    install_linux_desktop_entry();
    Ok("Autostart desktop entry created".to_string())
}

#[cfg(target_os = "windows")]
pub fn delete_task() -> Result<String> {
    delete_hkcu_run_value();
    let _ = Command::new("schtasks.exe")
        .args(["/Delete", "/TN", TASK_NAME, "/F"])
        .creation_flags(0x0800_0000)
        .output();
    Ok("OK".to_string())
}

#[cfg(target_os = "macos")]
pub fn delete_task() -> Result<String> {
    if let Some(path) = macos_plist_path() {
        let _ = Command::new("launchctl")
            .args(["unload", "-w", &path.to_string_lossy()])
            .output();
        let _ = std::fs::remove_file(path);
    }
    Ok("LaunchAgent removed".to_string())
}

#[cfg(target_os = "linux")]
pub fn delete_task() -> Result<String> {
    if let Some(path) = linux_autostart_path() {
        let _ = std::fs::remove_file(path);
    }
    Ok("Autostart removed".to_string())
}

#[cfg(target_os = "windows")]
fn run_elevated(file: &str, args: &str) -> Result<u32> {
    use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{PCWSTR, w};

    let file_w: Vec<u16> = file.encode_utf16().chain(std::iter::once(0)).collect();
    let args_w: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(file_w.as_ptr()),
            lpParameters: PCWSTR(args_w.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        ShellExecuteExW(&mut sei)
            .map_err(|e| anyhow!("Đã hủy hoặc không cấp được quyền Administrator (UAC): {e}"))?;
        if sei.hProcess.is_invalid() {
            return Err(anyhow!("Không khởi chạy được tiến trình elevated."));
        }
        WaitForSingleObject(sei.hProcess, INFINITE);
        let mut code = 0u32;
        let _ = GetExitCodeProcess(sei.hProcess, &mut code);
        let _ = windows::Win32::Foundation::CloseHandle(sei.hProcess);
        Ok(code)
    }
}

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
fn run_hidden_capture(file: &str, args: &[&str]) -> String {
    let mut cmd = Command::new(file);
    cmd.args(args);
    cmd.creation_flags(0x0800_0000);
    match cmd.output() {
        Ok(out) => {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if s.is_empty() {
                String::from_utf8_lossy(&out.stderr).trim().to_string()
            } else {
                s
            }
        }
        Err(_) => String::new(),
    }
}

#[cfg(target_os = "windows")]
unsafe fn set_reg_sz(
    hkey: windows::Win32::System::Registry::HKEY,
    name: Option<&str>,
    val: &str,
) -> Result<()> {
    use windows::Win32::System::Registry::{REG_SZ, RegSetValueExW};
    use windows::core::PCWSTR;

    let name_w: Option<Vec<u16>> = name.map(|n| n.encode_utf16().chain(std::iter::once(0)).collect());
    let name_ptr = match &name_w {
        Some(v) => PCWSTR(v.as_ptr()),
        None => PCWSTR::null(),
    };
    let val_w: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = unsafe { std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * 2) };
    unsafe { RegSetValueExW(hkey, name_ptr, Some(0), REG_SZ, Some(bytes)) }
        .ok()
        .map_err(|e| anyhow!("Registry write failed ({}): {e}", name.unwrap_or("(default)")))
}

#[cfg(target_os = "windows")]
fn reg_key_exists(hkcu: bool, subkey: &str) -> bool {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegOpenKeyExW,
    };
    use windows::core::PCWSTR;

    let root = if hkcu {
        HKEY_CURRENT_USER
    } else {
        HKEY_LOCAL_MACHINE
    };
    let sub_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(root, PCWSTR(sub_w.as_ptr()), Some(0), KEY_READ, &mut hkey).is_ok() {
            let _ = RegCloseKey(hkey);
            true
        } else {
            false
        }
    }
}

#[cfg(target_os = "windows")]
fn read_reg_named_sz(hkcu: bool, subkey: &str, value_name: &str) -> String {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };
    use windows::core::PCWSTR;

    let root = if hkcu { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE };
    let sub_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let name_w: Option<Vec<u16>> = if value_name.is_empty() {
        None
    } else {
        Some(value_name.encode_utf16().chain(std::iter::once(0)).collect())
    };
    let name_ptr = match &name_w {
        Some(v) => PCWSTR(v.as_ptr()),
        None => PCWSTR::null(),
    };
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(root, PCWSTR(sub_w.as_ptr()), Some(0), KEY_READ, &mut hkey).is_err() {
            return String::new();
        }
        let mut vtype = REG_VALUE_TYPE(0);
        let mut needed_bytes = 0u32;
        if RegQueryValueExW(hkey, name_ptr, None, Some(&mut vtype), None, Some(&mut needed_bytes))
            .is_err()
            || needed_bytes < 2
            || (vtype != REG_SZ && vtype != REG_EXPAND_SZ)
        {
            let _ = RegCloseKey(hkey);
            return String::new();
        }
        let mut buf = vec![0u16; (needed_bytes as usize).div_ceil(2)];
        let mut len = (buf.len() * 2) as u32;
        let ok = RegQueryValueExW(
            hkey,
            name_ptr,
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut len),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if !ok || len < 2 {
            return String::new();
        }
        let u16_len = (len as usize / 2).min(buf.len());
        String::from_utf16_lossy(&buf[..u16_len])
            .trim_end_matches('\0')
            .to_string()
    }
}

#[cfg(target_os = "windows")]
fn read_reg_default_sz(hkcu: bool, subkey: &str) -> String {
    read_reg_named_sz(hkcu, subkey, "")
}

#[cfg(not(target_os = "windows"))]
fn read_reg_default_sz(_hkcu: bool, _subkey: &str) -> String {
    String::new()
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn extract_xml_tag(xml: &str, tag: &str) -> String {
    let lower = xml.to_ascii_lowercase();
    let open = format!("<{}>", tag.to_ascii_lowercase());
    let close = format!("</{}>", tag.to_ascii_lowercase());
    let Some(start_idx) = lower.find(&open) else {
        return String::new();
    };
    let content_start = start_idx + open.len();
    let Some(rel_end) = lower[content_start..].find(&close) else {
        return String::new();
    };
    xml[content_start..content_start + rel_end].trim().to_string()
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_task_xml() {
        let xml = build_task_xml(r"E:\App\BackPaint.exe", 60, 30);
        assert!(xml.contains(r#"<Command>"E:\App\BackPaint.exe"</Command>"#));
        assert!(xml.contains("<Arguments>--next</Arguments>"));
        assert!(xml.contains("<Interval>PT60M</Interval>"));
        assert!(xml.contains("<Delay>PT30S</Delay>"));
        assert!(xml.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
    }

    #[test]
    fn extracts_xml_tags_case_insensitive() {
        let xml = "<Task><COMMAND>\"E:\\App\\BackPaint.exe\"</COMMAND><Arguments>--next</Arguments></Task>";
        assert_eq!(extract_xml_tag(xml, "Command"), "\"E:\\App\\BackPaint.exe\"");
        assert_eq!(extract_xml_tag(xml, "Arguments"), "--next");
    }

    #[test]
    fn detects_legacy_menus_safely() {
        assert!(is_legacy_menu_command("ChangeWallpaper", r#""E:\App\Wallcraft.exe" --next"#));
        assert!(is_legacy_menu_command("Wallcraft", r#""E:\App\Wallcraft.exe" --next"#));
        assert!(is_legacy_menu_command("WallpaperChanger", ""));
        assert!(!is_legacy_menu_command("BackPaint", r#""E:\App\BackPaint.exe" --next"#));
        assert!(!is_legacy_menu_command("SomeOtherApp", r#""C:\Tools\other.exe""#));
        assert!(!is_legacy_menu_command("ChangeWallpaper", r#""C:\Tools\unrelated.exe""#));
    }

    #[test]
    fn detects_legacy_tasks_safely() {
        let legacy_xml = r#"<Task><RegistrationInfo><Description>Tu dong doi hinh nen bang WallpaperChanger</Description></RegistrationInfo><Actions><Exec><Command>"E:\App\WallpaperChanger.exe"</Command></Exec></Actions></Task>"#;
        assert!(is_legacy_task_xml("AutoWallpaper", legacy_xml));
        assert!(!is_legacy_task_xml("BackPaint", legacy_xml));

        let unrelated_xml = r#"<Task><RegistrationInfo><Description>Backup script</Description></RegistrationInfo><Actions><Exec><Command>"C:\Tools\backup.exe"</Command></Exec></Actions></Task>"#;
        assert!(!is_legacy_task_xml("AutoWallpaper", unrelated_xml));
    }

    #[test]
    fn parses_hkcu_run_commands() {
        assert_eq!(
            parse_run_command(r#""C:\My Apps\BackPaint.exe" --next"#),
            (r"C:\My Apps\BackPaint.exe".to_string(), "--next".to_string())
        );
        assert_eq!(
            parse_run_command(r"C:\BackPaint.exe --next --force"),
            (r"C:\BackPaint.exe".to_string(), "--next --force".to_string())
        );
        assert_eq!(parse_run_command(""), (String::new(), String::new()));
    }
}
