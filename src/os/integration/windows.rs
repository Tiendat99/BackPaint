use super::common::{
    LEGACY_MENU_KEYS, LEGACY_TASK_NAMES, LegacyCleanupReport, MENU_SUBKEY, RUN_SUBKEY, TASK_NAME,
    TaskInfo, build_task_xml, exe_path_str, extract_xml_tag, is_legacy_menu_command,
    is_legacy_task_xml, parse_run_command,
};
use super::is_menu_pointing_to_self;
use anyhow::{Result, anyhow};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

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

pub fn find_legacy_hkcu_menus() -> Vec<String> {
    find_legacy_menus_in_root(true)
}

pub fn find_legacy_hklm_menus() -> Vec<String> {
    find_legacy_menus_in_root(false)
}

pub fn find_legacy_tasks() -> Vec<String> {
    let mut found = Vec::new();
    for name in LEGACY_TASK_NAMES {
        let xml = run_hidden_capture("schtasks.exe", &["/Query", "/TN", name, "/XML"]);
        if is_legacy_task_xml(name, &xml) {
            found.push((*name).to_string());
        }
    }
    found
}

/// Automatically removes legacy right-click menus (HKCU) and scheduled tasks
/// that do not require UAC elevation. Never deletes current BackPaint entries.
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

fn ensure_menu_icon_path() -> PathBuf {
    const ICO_BYTES: &[u8] = include_bytes!("../../../assets/app.ico");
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

fn notify_shell_assoc_changed() {
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

/// Refreshes the Windows Desktop right-click menu icon silently if the menu is already
/// installed for this binary and still points to the old `{exe},0` or an older `.ico` hash.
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

pub fn remove_menu_hkcu() -> Result<()> {
    let _ = Command::new("reg.exe")
        .args(["delete", &format!(r"HKCU\{MENU_SUBKEY}"), "/f"])
        .creation_flags(0x0800_0000)
        .status();
    notify_shell_assoc_changed();
    Ok(())
}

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

pub fn install_or_update_task(interval_minutes: i32, logon_delay_seconds: i32) -> Result<String> {
    let exe = exe_path_str();
    if interval_minutes > 0 {
        // Use non-elevated Task Scheduler XML (LeastPrivilege + InteractiveToken) when periodic rotation is configured.
        let xml = build_task_xml(&exe, interval_minutes, logon_delay_seconds);
        let tmp_xml = std::env::temp_dir().join(format!(
            "backpaint_task_{}.xml",
            uuid::Uuid::new_v4().simple()
        ));
        let mut utf16_bytes = vec![0xFFu8, 0xFEu8]; // UTF-16 LE BOM required by schtasks
        for u in xml.encode_utf16() {
            utf16_bytes.extend_from_slice(&u.to_le_bytes());
        }
        std::fs::write(&tmp_xml, utf16_bytes)?;
        let out = Command::new("schtasks.exe")
            .args([
                "/Create",
                "/TN",
                TASK_NAME,
                "/XML",
                &tmp_xml.to_string_lossy(),
                "/F",
            ])
            .creation_flags(0x0800_0000)
            .output();
        let _ = std::fs::remove_file(&tmp_xml);
        if let Ok(o) = out
            && o.status.success()
        {
            delete_hkcu_run_value();
            let _ = cleanup_legacy_non_elevated();
            return Ok("Scheduled task configured".to_string());
        }
        crate::logger::warn("schtasks /Create failed; falling back to HKCU Run key.");
    }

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

pub fn delete_task() -> Result<String> {
    delete_hkcu_run_value();
    let _ = Command::new("schtasks.exe")
        .args(["/Delete", "/TN", TASK_NAME, "/F"])
        .creation_flags(0x0800_0000)
        .output();
    Ok("OK".to_string())
}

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

fn read_reg_named_sz(hkcu: bool, subkey: &str, value_name: &str) -> String {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };
    use windows::core::PCWSTR;

    let root = if hkcu {
        HKEY_CURRENT_USER
    } else {
        HKEY_LOCAL_MACHINE
    };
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
        if RegQueryValueExW(
            hkey,
            name_ptr,
            None,
            Some(&mut vtype),
            None,
            Some(&mut needed_bytes),
        )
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

fn read_reg_default_sz(hkcu: bool, subkey: &str) -> String {
    read_reg_named_sz(hkcu, subkey, "")
}
