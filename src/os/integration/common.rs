use std::path::PathBuf;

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

#[cfg_attr(not(any(target_os = "windows", target_os = "linux")), allow(dead_code))]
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

pub fn is_task_pointing_to_self(info: &TaskInfo) -> bool {
    if !info.exists {
        return false;
    }
    let self_exe = exe_path_str();
    info.command.trim_matches('"').eq_ignore_ascii_case(&self_exe)
        && info.arguments.to_ascii_lowercase().contains("--next")
}

/// Returns true when the OS scheduler entry exists and has a non-empty periodic interval.
#[allow(dead_code)]
pub fn has_active_periodic_scheduler(info: &TaskInfo) -> bool {
    info.exists && !info.interval.trim().is_empty()
}

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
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

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn extract_xml_tag(xml: &str, tag: &str) -> String {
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

#[cfg_attr(
    not(any(target_os = "windows", target_os = "macos", test)),
    allow(dead_code)
)]
pub(crate) fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
