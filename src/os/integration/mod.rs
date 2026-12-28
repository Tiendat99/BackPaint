mod common;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[allow(unused_imports)]
pub use common::{
    LEGACY_MENU_KEYS, LEGACY_TASK_NAMES, LegacyCleanupReport, MENU_SUBKEY, RUN_SUBKEY, TASK_NAME,
    TaskInfo, build_task_xml, exe_path, exe_path_str, has_active_periodic_scheduler,
    is_legacy_menu_command, is_legacy_task_xml, is_task_pointing_to_self, parse_run_command,
};

#[cfg(target_os = "windows")]
pub use windows::{
    cleanup_legacy_elevated, cleanup_legacy_non_elevated, delete_task, find_legacy_hkcu_menus,
    find_legacy_hklm_menus, find_legacy_tasks, get_menu_command_hkcu, get_task_info,
    install_menu_hkcu, install_or_update_task, refresh_menu_icon_if_registered, remove_menu_hkcu,
};
#[cfg(target_os = "windows")]
#[allow(unused_imports)]
pub use windows::get_menu_command_hklm;

#[cfg(target_os = "macos")]
pub use macos::{
    cleanup_legacy_elevated, cleanup_legacy_non_elevated, delete_task, find_legacy_hkcu_menus,
    find_legacy_hklm_menus, find_legacy_tasks, get_menu_command_hkcu, get_task_info,
    install_menu_hkcu, install_or_update_task, refresh_menu_icon_if_registered, remove_menu_hkcu,
};
#[cfg(target_os = "macos")]
#[allow(unused_imports)]
pub use macos::get_menu_command_hklm;

#[cfg(target_os = "linux")]
pub use linux::{
    cleanup_legacy_elevated, cleanup_legacy_non_elevated, delete_task, find_legacy_hkcu_menus,
    find_legacy_hklm_menus, find_legacy_tasks, get_menu_command_hkcu, get_task_info,
    install_menu_hkcu, install_or_update_task, refresh_menu_icon_if_registered, remove_menu_hkcu,
};
#[cfg(target_os = "linux")]
#[allow(unused_imports)]
pub use linux::{get_menu_command_hklm, parse_systemd_timer_and_service};

pub fn is_menu_pointing_to_self() -> bool {
    let exe = exe_path_str();
    let expected_sub = format!("\"{exe}\" --next --force");
    let expected_legacy = format!("\"{exe}\" --next");
    let cur = get_menu_command_hkcu();
    !cur.is_empty()
        && (cur.trim().eq_ignore_ascii_case(&expected_sub)
            || cur.trim().eq_ignore_ascii_case(&expected_legacy))
}

#[cfg(test)]
mod tests {
    use super::common::extract_xml_tag;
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

    #[test]
    fn checks_active_periodic_scheduler() {
        let empty = TaskInfo::default();
        assert!(!has_active_periodic_scheduler(&empty));

        let login_only = TaskInfo {
            exists: true,
            command: "/usr/bin/backpaint".to_string(),
            arguments: "--next".to_string(),
            interval: "   ".to_string(),
            ..Default::default()
        };
        assert!(!has_active_periodic_scheduler(&login_only));

        let missing_with_interval = TaskInfo {
            exists: false,
            interval: "30min".to_string(),
            ..Default::default()
        };
        assert!(!has_active_periodic_scheduler(&missing_with_interval));

        let periodic = TaskInfo {
            exists: true,
            command: "/usr/bin/backpaint".to_string(),
            arguments: "--next".to_string(),
            interval: "30min".to_string(),
            ..Default::default()
        };
        assert!(has_active_periodic_scheduler(&periodic));
    }
}
