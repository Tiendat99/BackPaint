use anyhow::{Result, anyhow};
use std::path::PathBuf;
use std::process::Command;

pub const MENU_SUBKEY: &str = r"Software\Classes\DesktopBackground\Shell\BackPaint";
pub const LEGACY_HKLM_KEY: &str = r"SOFTWARE\Classes\DesktopBackground\Shell\ChangeWallpaper";
pub const TASK_NAME: &str = "BackPaint";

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
    read_reg_default_sz(true, &format!(r"{MENU_SUBKEY}\command"))
}

pub fn get_menu_command_hklm() -> String {
    read_reg_default_sz(false, &format!(r"{LEGACY_HKLM_KEY}\command"))
}

pub fn is_menu_pointing_to_self() -> bool {
    let expected = format!("\"{}\" --next", exe_path_str());
    let cur = get_menu_command_hkcu();
    !cur.is_empty() && cur.trim().eq_ignore_ascii_case(&expected)
}

#[cfg(target_os = "windows")]
pub fn install_menu_hkcu(label: &str) -> Result<()> {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, RegCloseKey, RegCreateKeyExW,
    };

    let clean_label = if label.trim().is_empty() {
        "Đổi hình nền tiếp theo"
    } else {
        label.trim()
    };
    let exe = exe_path_str();
    let icon = format!("{exe},0");
    let cmd = format!("\"{exe}\" --next");

    unsafe {
        let mut hkey = Default::default();
        let sub_w: Vec<u16> = MENU_SUBKEY.encode_utf16().chain(std::iter::once(0)).collect();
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
        .map_err(|e| anyhow!("Không tạo được HKCU key: {e}"))?;
        set_reg_sz(hkey, None, clean_label);
        set_reg_sz(hkey, Some("Icon"), &icon);
        let _ = RegCloseKey(hkey);

        let mut hcmd = Default::default();
        let cmd_sub = format!(r"{MENU_SUBKEY}\command");
        let cmd_w: Vec<u16> = cmd_sub.encode_utf16().chain(std::iter::once(0)).collect();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            windows::core::PCWSTR(cmd_w.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hcmd,
            None,
        )
        .ok()
        .map_err(|e| anyhow!("Không tạo được HKCU command key: {e}"))?;
        set_reg_sz(hcmd, None, &cmd);
        let _ = RegCloseKey(hcmd);
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn install_menu_hkcu(_label: &str) -> Result<()> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn remove_menu_hkcu() -> Result<()> {
    let status = Command::new("reg.exe")
        .args(["delete", &format!(r"HKCU\{MENU_SUBKEY}"), "/f"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status();
    let _ = status;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn remove_menu_hkcu() -> Result<()> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn remove_menu_hklm_elevated() -> Result<String> {
    let args = format!(r#"delete "HKLM\{LEGACY_HKLM_KEY}" /f"#);
    let code = run_elevated("reg.exe", &args)?;
    if code == 0 {
        Ok("Đã dọn menu HKLM cũ thành công.".to_string())
    } else {
        Err(anyhow!("reg.exe thoát với mã lỗi {code}"))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn remove_menu_hklm_elevated() -> Result<String> {
    Err(anyhow!("Chỉ hỗ trợ trên Windows"))
}

pub fn get_task_info() -> TaskInfo {
    let mut info = TaskInfo::default();
    let xml = run_hidden_capture("schtasks.exe", &["/Query", "/TN", TASK_NAME, "/XML"]);
    if !xml.to_ascii_lowercase().contains("<task") {
        return info;
    }
    info.exists = true;
    info.command = extract_xml_tag(&xml, "Command").trim_matches('"').to_string();
    info.arguments = extract_xml_tag(&xml, "Arguments");
    info.interval = extract_xml_tag(&xml, "Interval");
    info.delay = extract_xml_tag(&xml, "Delay");
    info.disallow_on_batteries = extract_xml_tag(&xml, "DisallowStartIfOnBatteries")
        .eq_ignore_ascii_case("true");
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

pub fn install_or_update_task(interval_minutes: i32, logon_delay_seconds: i32) -> Result<String> {
    let xml = build_task_xml(&exe_path_str(), interval_minutes, logon_delay_seconds);
    let tmp = std::env::temp_dir().join(format!("BackPaint_{}.xml", uuid::Uuid::new_v4().simple()));

    // Write UTF-16LE with BOM for schtasks.exe
    let mut utf16_bytes = vec![0xFFu8, 0xFEu8];
    for u in xml.encode_utf16() {
        utf16_bytes.extend_from_slice(&u.to_le_bytes());
    }
    std::fs::write(&tmp, utf16_bytes)?;

    let res = run_schtasks_with_elevation(&[
        "/Create",
        "/TN",
        TASK_NAME,
        "/XML",
        &tmp.to_string_lossy(),
        "/F",
    ]);
    let _ = std::fs::remove_file(&tmp);
    res
}

pub fn delete_task() -> Result<String> {
    run_schtasks_with_elevation(&["/Delete", "/TN", TASK_NAME, "/F"])
}

fn run_schtasks_with_elevation(args: &[&str]) -> Result<String> {
    #[cfg(target_os = "windows")]
    let output = Command::new("schtasks.exe")
        .args(args)
        .creation_flags(0x0800_0000)
        .output()?;
    #[cfg(not(target_os = "windows"))]
    let output = Command::new("schtasks.exe").args(args).output()?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined = format!("{stdout}\n{stderr}").trim().to_string();

    if output.status.success() {
        return Ok(if combined.is_empty() { "OK".into() } else { combined });
    }

    if combined.to_ascii_lowercase().contains("access is denied") {
        let joined = args
            .iter()
            .map(|a| {
                if a.contains(' ') {
                    format!("\"{a}\"")
                } else {
                    (*a).to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        let code = run_elevated("schtasks.exe", &joined)?;
        if code == 0 {
            return Ok("OK (elevated)".to_string());
        }
        return Err(anyhow!("schtasks exit {code}"));
    }

    Err(anyhow!("{}", if combined.is_empty() { "schtasks failed".into() } else { combined }))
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

#[cfg(not(target_os = "windows"))]
fn run_elevated(_file: &str, _args: &str) -> Result<u32> {
    Err(anyhow!("Chỉ hỗ trợ trên Windows"))
}

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

fn run_hidden_capture(file: &str, args: &[&str]) -> String {
    let mut cmd = Command::new(file);
    cmd.args(args);
    #[cfg(target_os = "windows")]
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
unsafe fn set_reg_sz(hkey: windows::Win32::System::Registry::HKEY, name: Option<&str>, val: &str) {
    use windows::Win32::System::Registry::{REG_SZ, RegSetValueExW};
    use windows::core::PCWSTR;

    let name_w: Option<Vec<u16>> = name.map(|n| n.encode_utf16().chain(std::iter::once(0)).collect());
    let name_ptr = match &name_w {
        Some(v) => PCWSTR(v.as_ptr()),
        None => PCWSTR::null(),
    };
    let val_w: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = unsafe { std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * 2) };
    let _ = unsafe { RegSetValueExW(hkey, name_ptr, Some(0), REG_SZ, Some(bytes)) };
}

#[cfg(target_os = "windows")]
fn read_reg_default_sz(hkcu: bool, subkey: &str) -> String {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegOpenKeyExW,
        RegQueryValueExW,
    };
    use windows::core::PCWSTR;

    let root = if hkcu { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE };
    let sub_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(root, PCWSTR(sub_w.as_ptr()), Some(0), KEY_READ, &mut hkey).is_err() {
            return String::new();
        }
        let mut buf = vec![0u16; 512];
        let mut len = (buf.len() * 2) as u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR::null(),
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
        let s = String::from_utf16_lossy(&buf[..u16_len]);
        s.trim_end_matches('\0').to_string()
    }
}

#[cfg(not(target_os = "windows"))]
fn read_reg_default_sz(_hkcu: bool, _subkey: &str) -> String {
    String::new()
}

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
}
