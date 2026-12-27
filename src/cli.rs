use crate::config::{APP_NAME, APP_VERSION, AppConfig};
use crate::engine;
use crate::history;
use crate::logger;
use crate::os::{desktop, integration};
use serde::Serialize;
use std::io::Write;
use std::path::Path;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusPayload {
    app_name: &'static str,
    version: &'static str,
    exe_path: String,
    config_path: String,
    wallpaper_path: String,
    wallpaper_exists: bool,
    source: String,
    resolution: String,
    fit_style: String,
    monitor_mode: String,
    monitor_count: usize,
    set_lock_screen: bool,
    wallhaven_ratio: String,
    fallback_to_local: bool,
    interval_minutes: i32,
    logon_delay_seconds: i32,
    can_step_back: bool,
    can_step_forward: bool,
    current_history: Option<history::HistoryEntry>,
    menu_registered: bool,
    menu_matches_self: bool,
    menu_legacy_found: bool,
    legacy_hkcu_menus: Vec<String>,
    legacy_hklm_menus: Vec<String>,
    legacy_tasks: Vec<String>,
    task_exists: bool,
    task_matches_self: bool,
    task_interval: String,
    task_delay: String,
    task_disallow_on_batteries: bool,
}

#[cfg(target_os = "windows")]
const LINE_ENDING: &[u8] = b"\r\n";
#[cfg(not(target_os = "windows"))]
const LINE_ENDING: &[u8] = b"\n";

fn write_stdout_line(text: &str) {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
        };
        let std_out = GetStdHandle(STD_OUTPUT_HANDLE);
        if !matches!(std_out, Ok(h) if !h.is_invalid()) {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    let mut out = std::io::stdout();
    let _ = out.write_all(text.as_bytes());
    let _ = out.write_all(LINE_ENDING);
    let _ = out.flush();
}

pub fn handle_args(args: &[String]) -> Option<i32> {
    if args.is_empty() {
        return None;
    }
    let cmd = args[0].trim().to_ascii_lowercase();
    let force = args
        .iter()
        .any(|a| a.eq_ignore_ascii_case("--force") || a.eq_ignore_ascii_case("/force"));

    match cmd.as_str() {
        "--next" | "/next" | "--silent" | "/silent" => {
            let mut cfg = AppConfig::load();
            let res = engine::apply_next(&mut cfg, force);
            if !res.success {
                write_stdout_line(&res.message);
            }
            Some(if res.success { 0 } else { 1 })
        }
        "--prev" | "/prev" => {
            let cfg = AppConfig::load();
            let res = engine::apply_previous(&cfg);
            if !res.success {
                write_stdout_line(&res.message);
            }
            Some(if res.success { 0 } else { 1 })
        }
        "--forward" | "/forward" => {
            let mut cfg = AppConfig::load();
            let res = engine::apply_forward(&mut cfg, force);
            if !res.success {
                write_stdout_line(&res.message);
            }
            Some(if res.success { 0 } else { 1 })
        }
        "--favorite" | "/favorite" => {
            let wp = logger::wallpaper_path();
            let cur = history::get_current();
            match history::save_favorite(&wp, cur.as_ref()) {
                Ok(dst) => {
                    write_stdout_line(&format!("Saved favorite: {}", dst.display()));
                    Some(0)
                }
                Err(e) => {
                    write_stdout_line(&format!("Could not save favorite: {e}"));
                    Some(1)
                }
            }
        }
        "--toggle-icons" | "/toggle-icons" => {
            let ok = crate::os::desktop_tweaks::toggle_desktop_icons();
            if ok {
                write_stdout_line("Desktop icons toggled.");
                Some(0)
            } else {
                write_stdout_line("Could not toggle desktop icons.");
                Some(1)
            }
        }
        "--remind" | "/remind" => {
            let cfg = AppConfig::load();
            let popup = crate::os::reminder_overlay::ReminderPopup::new(
                crate::os::reminder_overlay::ReminderKind::random(),
                cfg.lang(),
            );
            crate::os::reminder_overlay::show_native_reminder(&popup);
            write_stdout_line(popup.message);
            Some(0)
        }
        "--apply" | "/apply" => {
            let Some(path_str) = args.get(1) else {
                write_stdout_line("Missing image path for --apply <file>");
                return Some(1);
            };
            let cfg = AppConfig::load();
            let res = engine::apply_local_file(&cfg, Path::new(path_str), None);
            if !res.success {
                write_stdout_line(&res.message);
            }
            Some(if res.success { 0 } else { 1 })
        }
        "--status" | "/status" => {
            let cfg = AppConfig::load();
            let task = integration::get_task_info();
            let wp = logger::wallpaper_path();
            let monitors = desktop::list_monitors();
            let menu_cmd = integration::get_menu_command_hkcu();
            let legacy_hkcu_menus = integration::find_legacy_hkcu_menus();
            let legacy_hklm_menus = integration::find_legacy_hklm_menus();
            let legacy_tasks = integration::find_legacy_tasks();
            let menu_legacy_found =
                !legacy_hkcu_menus.is_empty() || !legacy_hklm_menus.is_empty();
            let payload = StatusPayload {
                app_name: APP_NAME,
                version: APP_VERSION,
                exe_path: integration::exe_path_str(),
                config_path: logger::config_path().to_string_lossy().to_string(),
                wallpaper_path: wp.to_string_lossy().to_string(),
                wallpaper_exists: wp.exists(),
                source: cfg.source_enum().name().to_string(),
                resolution: cfg.resolution.clone(),
                fit_style: cfg.fit_style.clone(),
                monitor_mode: cfg.monitor_mode.clone(),
                monitor_count: monitors.len(),
                set_lock_screen: cfg.set_lock_screen,
                wallhaven_ratio: cfg.wallhaven_ratio.clone(),
                fallback_to_local: cfg.fallback_to_local,
                interval_minutes: cfg.interval_minutes,
                logon_delay_seconds: cfg.logon_delay_seconds,
                can_step_back: history::can_step_back(),
                can_step_forward: history::can_step_forward(),
                current_history: history::get_current(),
                menu_registered: !menu_cmd.is_empty(),
                menu_matches_self: integration::is_menu_pointing_to_self(),
                menu_legacy_found,
                legacy_hkcu_menus,
                legacy_hklm_menus,
                legacy_tasks,
                task_exists: task.exists,
                task_matches_self: integration::is_task_pointing_to_self(&task),
                task_interval: task.interval,
                task_delay: task.delay,
                task_disallow_on_batteries: task.disallow_on_batteries,
            };
            let json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
            write_stdout_line(&json);
            Some(0)
        }
        "--install-menu" => {
            let cfg = AppConfig::load();
            match integration::install_menu_hkcu(&cfg.menu_label) {
                Ok(()) => {
                    write_stdout_line("Installed BackPaint desktop menu entry.");
                    Some(0)
                }
                Err(e) => {
                    write_stdout_line(&format!("Failed to install menu: {e}"));
                    Some(1)
                }
            }
        }
        "--remove-menu" => {
            let _ = integration::remove_menu_hkcu();
            write_stdout_line("Removed BackPaint desktop menu entry.");
            Some(0)
        }
        "--cleanup-legacy" => {
            let report = integration::cleanup_legacy_non_elevated();
            let json = serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_string());
            write_stdout_line(&json);
            Some(0)
        }
        "--check-update" => match crate::updater::check_for_update() {
            Ok(res) => {
                let json = serde_json::to_string(&res).unwrap_or_else(|_| "{}".to_string());
                write_stdout_line(&json);
                Some(0)
            }
            Err(e) => {
                write_stdout_line(&format!("Update check failed: {e}"));
                Some(1)
            }
        },
        "--update" => match crate::updater::check_for_update() {
            Ok(res) if !res.has_update => {
                write_stdout_line(&format!(
                    "{APP_NAME} is already up to date (v{APP_VERSION})."
                ));
                Some(0)
            }
            Ok(res) => {
                let Some(info) = res.update else {
                    write_stdout_line("No update metadata found.");
                    return Some(1);
                };
                let target_exe = integration::exe_path();
                match crate::updater::download_and_stage(&info, &target_exe)
                    .and_then(|staged| crate::updater::apply_staged_update(&staged, &target_exe, false))
                {
                    Ok(()) => {
                        write_stdout_line(&format!(
                            "Updated {APP_NAME} to v{}. Please reopen the app.",
                            info.version
                        ));
                        Some(0)
                    }
                    Err(e) => {
                        write_stdout_line(&format!("Update failed: {e}"));
                        Some(1)
                    }
                }
            }
            Err(e) => {
                write_stdout_line(&format!("Update check failed: {e}"));
                Some(1)
            }
        },
        "--help" | "-h" | "/?" => {
            write_stdout_line(&format_help());
            Some(0)
        }
        unknown => {
            write_stdout_line(&format!(
                "Unknown argument: {unknown}\nRun with --help for usage."
            ));
            Some(2)
        }
    }
}

fn format_help() -> String {
    let sep = if cfg!(target_os = "windows") { "\r\n" } else { "\n" };
    [
        format!("{APP_NAME} (Back Pain't) v{APP_VERSION}"),
        String::new(),
        "(no args)            : Open Back Pain't UI".to_string(),
        "--next / --silent    : Change wallpaper (respects smart pause)".to_string(),
        "--next --force       : Change wallpaper immediately".to_string(),
        "--prev               : Previous wallpaper in history".to_string(),
        "--forward            : Next wallpaper in history (fetches new if at end)".to_string(),
        "--forward --force    : Next wallpaper (ignores smart pause if fetching)".to_string(),
        "--favorite           : Save current wallpaper to Favorites".to_string(),
        "--toggle-icons       : Toggle desktop icons visibility".to_string(),
        "--remind             : Trigger a non-intrusive Back Pain't reminder".to_string(),
        "--apply <file>       : Apply a local image file".to_string(),
        "--status             : Print status JSON".to_string(),
        "--check-update       : Check GitHub Releases (JSON)".to_string(),
        "--update             : Self-update from GitHub Releases".to_string(),
        "--cleanup-legacy     : Remove legacy menus & tasks (JSON)".to_string(),
        "--install-menu       : Install desktop right-click submenu / .desktop entry".to_string(),
        "--remove-menu        : Remove desktop right-click submenu / .desktop entry".to_string(),
    ]
    .join(sep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_flag_returns_exit_code_2() {
        let args = vec!["--not-a-real-flag".to_string()];
        assert_eq!(handle_args(&args), Some(2));
    }

    #[test]
    fn empty_args_launches_gui() {
        assert_eq!(handle_args(&[]), None);
    }

    #[test]
    fn help_flag_succeeds() {
        let args = vec!["--help".to_string()];
        assert_eq!(handle_args(&args), Some(0));
    }
}
