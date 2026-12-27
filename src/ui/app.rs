use crate::config::{APP_DISPLAY_NAME, APP_VERSION, AppConfig, WallpaperSource};
use crate::engine::{self, ChangeResult};
use crate::history::{self, HistoryEntry};
use crate::i18n::{Lang, Strings, source_display_name};
use crate::logger;
use crate::os::hotkey::{HotkeyAction, HotkeyController};
use crate::os::reminder_overlay::{self, ReminderKind, ReminderPopup};
use crate::os::tray::{TrayAction, TrayController};
use crate::os::{desktop, desktop_tweaks, guards, integration, platform, theme as os_theme};
use crate::sources::{self, BrowseItem};
use crate::ui::components::{
    RADIUS_BADGE, RADIUS_LOGO, brand_amber_soft, brand_app_bg, brand_border, brand_card_bg,
    brand_sidebar_bg, ensure_brand_logo_path,
};
use crate::ui::{apply_theme_mode, reminder_window, sidebar, views};
use crate::updater::{self, UpdateCheckResult, UpdateInfo};
use gpui_kit::component::TitleBar;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavPage {
    Home,
    Explore,
    Library,
    Monitors,
    Settings,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExploreSource {
    BingDaily,
    Wallhaven,
    NasaApod,
    Wikimedia,
    Unsplash,
}

impl ExploreSource {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::BingDaily => source_display_name(WallpaperSource::BingDaily, lang),
            Self::Wallhaven => "Wallhaven",
            Self::NasaApod => source_display_name(WallpaperSource::NasaApod, lang),
            Self::Wikimedia => "Wikimedia",
            Self::Unsplash => "Unsplash",
        }
    }

    pub fn all() -> &'static [ExploreSource] {
        &[
            Self::BingDaily,
            Self::Wallhaven,
            Self::NasaApod,
            Self::Wikimedia,
            Self::Unsplash,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryTab {
    History,
    Favorites,
}

pub enum WorkerEvent {
    WallpaperChanged(ChangeResult),
    ExploreLoaded(u64, ExploreSource, Result<Vec<BrowseItem>, String>),
    ThumbnailReady(String, PathBuf),
    IntegrationRefreshed(IntegrationSnapshot),
    IntegrationActionDone(Result<String, String>),
    LegacyCleaned(integration::LegacyCleanupReport),
    UpdateChecked(Result<UpdateCheckResult, String>, bool),
    UpdateInstalled(Result<String, String>),
}

#[derive(Debug, Clone, Default)]
pub struct IntegrationSnapshot {
    pub menu_exists: bool,
    pub menu_matches: bool,
    pub legacy_menu_exists: bool,
    pub legacy_items_summary: Vec<String>,
    pub task_exists: bool,
    pub task_matches: bool,
}

impl IntegrationSnapshot {
    pub fn query() -> Self {
        let task = integration::get_task_info();
        let legacy_hkcu = integration::find_legacy_hkcu_menus();
        let legacy_hklm = integration::find_legacy_hklm_menus();
        let legacy_tasks = integration::find_legacy_tasks();
        let mut legacy_items_summary = Vec::new();
        for k in &legacy_hkcu {
            legacy_items_summary.push(format!("menu: {k}"));
        }
        for k in &legacy_hklm {
            legacy_items_summary.push(format!("menu (admin): {k}"));
        }
        for t in &legacy_tasks {
            legacy_items_summary.push(format!("task: \\{t}"));
        }
        Self {
            menu_exists: !integration::get_menu_command_hkcu().is_empty(),
            menu_matches: integration::is_menu_pointing_to_self(),
            legacy_menu_exists: !legacy_hkcu.is_empty()
                || !legacy_hklm.is_empty()
                || !legacy_tasks.is_empty(),
            legacy_items_summary,
            task_exists: task.exists,
            task_matches: integration::is_task_pointing_to_self(&task),
        }
    }
}

pub fn friendly_error(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("dns")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("connect")
        || lower.contains("network")
    {
        return "Network error. Please check your internet connection.".to_string();
    }
    if lower.contains("unsplash") && (lower.contains("key") || lower.contains("khóa")) {
        return "Unsplash requires an API key in Settings → Advanced.".to_string();
    }
    if lower.contains("thư mục ảnh không tồn tại") {
        return "Selected local folder does not exist. Please pick it again in Settings.".to_string();
    }
    if lower.contains("không tìm thấy ảnh hợp lệ") {
        return "No supported images found in the selected folder.".to_string();
    }
    if lower.contains("quá nhỏ") {
        return "Image resolution is too small for wallpaper use.".to_string();
    }
    if lower.contains("status 429") || lower.contains("429 too many") || lower.contains("rate limit") {
        return "Source is rate-limited. Please wait a moment and try again.".to_string();
    }
    if lower.contains("status 401")
        || lower.contains("401 unauthorized")
        || lower.contains("status 403")
        || lower.contains("403 forbidden")
    {
        return "Invalid API key or insufficient permissions.".to_string();
    }
    raw.to_string()
}

pub fn friendly_source_label(raw: &str, lang: Lang) -> String {
    if raw.trim().is_empty() {
        return Strings::get(lang).home_empty_title.to_string();
    }
    let s_local = source_display_name(WallpaperSource::LocalFolder, lang);
    let s_picsum = source_display_name(WallpaperSource::Picsum, lang);
    let s_bing = source_display_name(WallpaperSource::BingDaily, lang);
    let s_nasa = source_display_name(WallpaperSource::NasaApod, lang);

    if let Some(rest) = raw.strip_prefix("Local fallback:") {
        return format!("{s_local} (fallback): {}", rest.trim());
    }
    if let Some(rest) = raw.strip_prefix("Local:") {
        return format!("{s_local}: {}", rest.trim());
    }
    if let Some(rest) = raw.strip_prefix("Bing Daily 4K") {
        return format!("{s_bing}{rest}");
    }
    if let Some(rest) = raw.strip_prefix("Bing:") {
        return format!("{s_bing}: {}", rest.trim());
    }
    if let Some(rest) = raw.strip_prefix("NASA APOD") {
        return format!("{s_nasa}{rest}");
    }
    if let Some(rest) = raw.strip_prefix("NASA:") {
        return format!("{s_nasa}: {}", rest.trim());
    }
    if let Some(rest) = raw.strip_prefix("Wikimedia Commons") {
        return format!("Wikimedia{rest}");
    }
    if raw == "Picsum" || raw == "Picsum Photos" {
        return s_picsum.to_string();
    }
    raw.to_string()
}

pub struct BackPaintApp {
    pub page: NavPage,
    pub cfg: AppConfig,
    pub dark_mode: bool,
    pub busy: bool,
    pub manual_paused: bool,
    pub status_message: String,
    pub status_is_error: bool,

    // Standalone bottom-right corner overlay window handle & generation token
    pub reminder_window: Option<WindowHandle<reminder_window::ReminderOverlayWindow>>,
    reminder_gen: u64,
    pub integration_busy: bool,

    // Preview & library state
    pub current_entry: Option<HistoryEntry>,
    pub current_preview_path: Option<PathBuf>,
    pub history_items: Vec<HistoryEntry>,
    pub history_index: i32,
    pub favorite_files: Vec<PathBuf>,
    pub library_tab: LibraryTab,
    pub can_back: bool,
    pub can_forward: bool,

    // Monitors
    pub monitors: Vec<desktop::MonitorInfo>,

    // Explore
    pub explore_source: ExploreSource,
    pub explore_loading: bool,
    pub explore_error: Option<String>,
    pub explore_items: Vec<BrowseItem>,
    pub thumb_cache: HashMap<String, PathBuf>,
    pub explore_query_input: Entity<InputState>,
    explore_req_id: u64,

    // Inputs & sliders
    pub topics_input: Entity<InputState>,
    pub local_folder_input: Entity<InputState>,
    pub resolution_input: Entity<InputState>,
    pub wallhaven_key_input: Entity<InputState>,
    pub nasa_key_input: Entity<InputState>,
    pub unsplash_key_input: Entity<InputState>,
    pub hook_script_input: Entity<InputState>,
    pub menu_label_input: Entity<InputState>,
    pub hotkey_next_input: Entity<InputState>,
    pub hotkey_prev_input: Entity<InputState>,
    pub blur_slider: Entity<SliderState>,
    pub dim_slider: Entity<SliderState>,
    pub vignette_slider: Entity<SliderState>,

    // OS integration snapshot
    pub integration: IntegrationSnapshot,

    // Self-updater state
    pub update_checking: bool,
    pub update_installing: bool,
    pub available_update: Option<UpdateInfo>,
    pub update_status: Option<String>,

    // Cached smart-pause state (avoid spawning OS subprocesses on every render frame)
    cached_smart_paused: bool,
    smart_pause_checked_at: Instant,

    // Focus & background communication
    focus_handle: FocusHandle,
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
    tray: Option<TrayController>,
    hotkeys: Option<HotkeyController>,
    last_auto_rotate: Instant,
    last_reminder: Instant,
    _subscriptions: Vec<Subscription>,
}

impl BackPaintApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cfg = AppConfig::load();
        let lang = cfg.lang();
        let s = Strings::get(lang);
        let dark_mode = !os_theme::is_windows_light_theme();
        apply_theme_mode(dark_mode, cx);

        let (tx, rx) = mpsc::channel();
        let focus_handle = cx.focus_handle();

        let make_input =
            |val: &str, placeholder: &str, window: &mut Window, cx: &mut Context<Self>| {
                let v = val.to_string();
                let p = placeholder.to_string();
                cx.new(|cx| {
                    let mut state = InputState::new(window, cx).placeholder(p);
                    state.set_value(v, window, cx);
                    state
                })
            };

        let explore_query_input =
            make_input("landscape", s.explore_placeholder, window, cx);
        let topics_input = make_input(&cfg.topics, "nature, minimal, space...", window, cx);
        let local_folder_input =
            make_input(&cfg.local_folder, s.local_folder_label, window, cx);
        let resolution_input = make_input(&cfg.resolution, "Auto / 1920x1080", window, cx);
        let wallhaven_key_input = make_input(&cfg.wallhaven_api_key, "Optional", window, cx);
        let nasa_key_input = make_input(&cfg.nasa_api_key, "Optional", window, cx);
        let unsplash_key_input = make_input(&cfg.unsplash_api_key, "Access key", window, cx);
        let hook_script_input = make_input(&cfg.post_change_script, "Optional script", window, cx);
        let menu_label_input =
            make_input(&cfg.menu_label, crate::config::APP_DISPLAY_NAME, window, cx);
        let hotkey_next_input = make_input(&cfg.hotkey_next, "Ctrl+Alt+W", window, cx);
        let hotkey_prev_input = make_input(&cfg.hotkey_prev, "Ctrl+Alt+Shift+W", window, cx);

        let blur_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(20.0)
                .step(0.5)
                .default_value(cfg.effects.blur_radius)
        });
        let dim_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(70.0)
                .step(1.0)
                .default_value(cfg.effects.dim_amount * 100.0)
        });
        let vignette_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(cfg.effects.vignette_strength * 100.0)
        });

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.subscribe(
            &explore_query_input,
            |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.load_explore(this.explore_source, cx);
                }
            },
        ));
        for slider in [&blur_slider, &dim_slider, &vignette_slider] {
            subscriptions.push(cx.subscribe(slider, |this, _, event: &SliderEvent, cx| {
                if matches!(event, SliderEvent::Change(_)) {
                    this.sync_sliders_to_cfg(cx);
                    cx.notify();
                }
            }));
        }

        let tray = TrayController::new(lang).ok();
        let has_tray = tray.is_some();
        window.on_window_should_close(cx, move |window, cx| {
            let should_minimize = has_tray && AppConfig::load().close_to_tray;
            if should_minimize {
                window.minimize_window();
                false
            } else {
                cx.quit();
                true
            }
        });
        focus_handle.focus(window, cx);
        let hotkeys = HotkeyController::new(&cfg.hotkey_next, &cfg.hotkey_prev);

        let mut app = Self {
            page: NavPage::Home,
            cfg,
            dark_mode,
            busy: false,
            manual_paused: false,
            status_message: s.status_ready.to_string(),
            status_is_error: false,
            reminder_window: None,
            reminder_gen: 0,
            integration_busy: false,

            current_entry: None,
            current_preview_path: None,
            history_items: Vec::new(),
            history_index: -1,
            favorite_files: Vec::new(),
            library_tab: LibraryTab::History,
            can_back: false,
            can_forward: false,

            monitors: desktop::list_monitors(),

            explore_source: ExploreSource::BingDaily,
            explore_loading: false,
            explore_error: None,
            explore_items: Vec::new(),
            thumb_cache: HashMap::new(),
            explore_query_input,
            explore_req_id: 0,

            topics_input,
            local_folder_input,
            resolution_input,
            wallhaven_key_input,
            nasa_key_input,
            unsplash_key_input,
            hook_script_input,
            menu_label_input,
            hotkey_next_input,
            hotkey_prev_input,
            blur_slider,
            dim_slider,
            vignette_slider,

            integration: IntegrationSnapshot::default(),
            update_checking: false,
            update_installing: false,
            available_update: None,
            update_status: None,
            cached_smart_paused: false,
            smart_pause_checked_at: Instant::now() - Duration::from_secs(60),
            focus_handle,
            tx,
            rx,
            tray,
            hotkeys,
            last_auto_rotate: Instant::now(),
            last_reminder: Instant::now(),
            _subscriptions: subscriptions,
        };

        app.reload_library_state();
        app.spawn_startup_maintenance();
        app.start_poll_loop(cx);
        app
    }

    fn start_poll_loop(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let keep_going = this.update(cx, |app, cx| {
                    app.tick(cx);
                });
                if keep_going.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        let s = Strings::get(self.cfg.lang());

        while let Ok(ev) = self.rx.try_recv() {
            changed = true;
            match ev {
                WorkerEvent::WallpaperChanged(res) => {
                    self.busy = false;
                    self.status_is_error = !res.success;
                    self.status_message = if res.success {
                        if res.skipped {
                            s.status_paused.to_string()
                        } else {
                            s.status_updated.to_string()
                        }
                    } else {
                        friendly_error(&res.message)
                    };
                    self.reload_library_state();
                }
                WorkerEvent::ExploreLoaded(req_id, src, result) => {
                    if self.explore_req_id == req_id && self.explore_source == src {
                        self.explore_loading = false;
                        match result {
                            Ok(items) => {
                                self.explore_error = None;
                                self.spawn_thumbnails(&items);
                                self.explore_items = items;
                            }
                            Err(e) => {
                                self.explore_error = Some(friendly_error(&e));
                                self.explore_items.clear();
                            }
                        }
                    }
                }
                WorkerEvent::ThumbnailReady(id, path) => {
                    self.thumb_cache.insert(id, path);
                }
                WorkerEvent::IntegrationRefreshed(snap) => {
                    self.integration = snap;
                }
                WorkerEvent::IntegrationActionDone(result) => {
                    self.integration_busy = false;
                    match result {
                        Ok(msg) => {
                            self.status_is_error = false;
                            self.status_message = msg;
                        }
                        Err(err) => {
                            self.status_is_error = true;
                            self.status_message = err;
                        }
                    }
                    self.spawn_integration_refresh();
                }
                WorkerEvent::LegacyCleaned(report) => {
                    if report.removed_any() {
                        let count = report.removed_hkcu_menus.len() + report.removed_tasks.len();
                        self.status_is_error = false;
                        self.status_message = format!("Cleaned {count} legacy entries.");
                    }
                    self.spawn_integration_refresh();
                }
                WorkerEvent::UpdateChecked(result, silent) => {
                    self.update_checking = false;
                    match result {
                        Ok(check) => {
                            if check.has_update {
                                let ver = check.latest_version.clone();
                                self.available_update = check.update;
                                self.update_status = Some(format!("{}{ver}", s.update_badge_prefix));
                                if !silent {
                                    self.status_is_error = false;
                                    self.status_message =
                                        format!("{}{ver}", s.update_badge_prefix);
                                }
                            } else {
                                self.available_update = None;
                                self.update_status =
                                    Some(format!("v{}", crate::config::APP_VERSION));
                                if !silent {
                                    self.status_is_error = false;
                                    self.status_message =
                                        format!("Up to date (v{})", crate::config::APP_VERSION);
                                }
                            }
                        }
                        Err(e) => {
                            if !silent {
                                self.update_status = Some(e.clone());
                                self.status_is_error = true;
                                self.status_message = e;
                            }
                        }
                    }
                }
                WorkerEvent::UpdateInstalled(result) => {
                    self.update_installing = false;
                    match result {
                        Ok(ver) => {
                            self.status_is_error = false;
                            if cfg!(target_os = "windows") {
                                self.status_message = format!("Updated to v{ver}. Restarting...");
                                if let Some(prev) = self.reminder_window.take() {
                                    let _ = prev.update(cx, |_, window, _| window.remove_window());
                                }
                                cx.quit();
                                return;
                            } else {
                                self.available_update = None;
                                self.status_message =
                                    format!("Updated to v{ver}. Please reopen the app.");
                                self.update_status = Some(self.status_message.clone());
                            }
                        }
                        Err(e) => {
                            self.update_status = Some(e.clone());
                            self.status_is_error = true;
                            self.status_message = e;
                        }
                    }
                }
            }
        }

        // Periodically refresh cached smart-pause status (every 5s) instead of every render frame.
        if self.smart_pause_checked_at.elapsed() >= Duration::from_secs(5) {
            self.smart_pause_checked_at = Instant::now();
            let paused = guards::check_smart_pause(&self.cfg).paused;
            if paused != self.cached_smart_paused {
                self.cached_smart_paused = paused;
                changed = true;
            }
        }

        let tray_action = self.tray.as_ref().and_then(|t| t.poll_action());
        if let Some(action) = tray_action {
            changed = true;
            match action {
                TrayAction::OpenWindow => cx.activate(true),
                TrayAction::Next => self.trigger_next(true, cx),
                TrayAction::Prev => self.trigger_prev(cx),
                TrayAction::Forward => self.trigger_forward(cx),
                TrayAction::Favorite => self.trigger_favorite(cx),
                TrayAction::ToggleDesktopIcons => self.trigger_toggle_icons(cx),
                TrayAction::TogglePause => self.toggle_pause(cx),
                TrayAction::Quit => {
                    if let Some(prev) = self.reminder_window.take() {
                        let _ = prev.update(cx, |_, window, _| window.remove_window());
                    }
                    cx.quit();
                    return;
                }
            }
        }

        let hk_action = self.hotkeys.as_ref().and_then(|h| h.poll_action());
        if let Some(action) = hk_action {
            changed = true;
            match action {
                HotkeyAction::Next => self.trigger_next(true, cx),
                HotkeyAction::Prev => self.trigger_prev(cx),
            }
        }

        // Scheduled internal wallpaper rotation
        if !self.manual_paused && !self.busy && self.cfg.internal_interval_minutes > 0 {
            let interval = Duration::from_secs(self.cfg.internal_interval_minutes as u64 * 60);
            if self.last_auto_rotate.elapsed() >= interval {
                self.last_auto_rotate = Instant::now();
                self.trigger_next(false, cx);
                changed = true;
            }
        }

        // Non-intrusive Anti-Back-Pain reminder check (skips fullscreen games!)
        let elapsed_mins = (self.last_reminder.elapsed().as_secs() / 60) as u32;
        if reminder_overlay::should_fire_reminder(elapsed_mins, &self.cfg) {
            self.trigger_reminder_now(false, cx);
            changed = true;
        }

        if changed {
            cx.notify();
        }
    }

    pub fn trigger_reminder_now(&mut self, force_preview: bool, cx: &mut Context<Self>) {
        if !force_preview && guards::is_fullscreen_active() {
            return;
        }
        self.last_reminder = Instant::now();
        self.reminder_gen = self.reminder_gen.wrapping_add(1);
        let reminder_seq = self.reminder_gen;
        let lang = self.cfg.lang();
        let popup = ReminderPopup::new(ReminderKind::random(), lang);

        // Close any existing reminder popup before opening a fresh one.
        if let Some(prev) = self.reminder_window.take() {
            let _ = prev.update(cx, |_, window, _| {
                window.remove_window();
            });
        }

        reminder_window::open_reminder_overlay(popup, lang, cx, move |app, handle, cx| {
            if app.reminder_gen == reminder_seq {
                app.reminder_window = Some(handle);
            } else {
                let _ = handle.update(cx, |_, window, _| {
                    window.remove_window();
                });
            }
        });
        cx.notify();
    }

    pub fn spawn_toggle_menu(&mut self, cx: &mut Context<Self>) {
        if self.integration_busy {
            return;
        }
        self.sync_inputs_to_cfg(cx);
        self.integration_busy = true;
        let remove = self.integration.menu_matches;
        let cfg = self.cfg.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = if remove {
                integration::remove_menu_hkcu().map(|()| "OK".to_string())
            } else {
                let _ = cfg.save();
                integration::install_menu_hkcu(&cfg.menu_label).map(|()| "OK".to_string())
            }
            .map_err(|e| e.to_string());
            let _ = tx.send(WorkerEvent::IntegrationActionDone(res));
        });
        cx.notify();
    }

    pub fn spawn_enable_autostart(&mut self, cx: &mut Context<Self>) {
        if self.integration_busy {
            return;
        }
        self.integration_busy = true;
        let cfg = self.cfg.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = cfg.save();
            let res =
                integration::install_or_update_task(cfg.interval_minutes, cfg.logon_delay_seconds)
                    .map_err(|e| e.to_string());
            let _ = tx.send(WorkerEvent::IntegrationActionDone(res));
        });
        cx.notify();
    }

    pub fn spawn_disable_autostart(&mut self, cx: &mut Context<Self>) {
        if self.integration_busy {
            return;
        }
        self.integration_busy = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = integration::delete_task().map_err(|e| e.to_string());
            let _ = tx.send(WorkerEvent::IntegrationActionDone(res));
        });
        cx.notify();
    }

    pub fn spawn_cleanup_legacy(&mut self, cx: &mut Context<Self>) {
        if self.integration_busy {
            return;
        }
        self.integration_busy = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let report = integration::cleanup_legacy_non_elevated();
            let res = if report.has_remaining() {
                integration::cleanup_legacy_elevated().map_err(|e| e.to_string())
            } else {
                Ok("OK".to_string())
            };
            let _ = tx.send(WorkerEvent::IntegrationActionDone(res));
        });
        cx.notify();
    }

    pub fn set_language(&mut self, code: &str, cx: &mut Context<Self>) {
        self.cfg.language = code.to_string();
        let lang = self.cfg.lang();
        let s = Strings::get(lang);
        match self.cfg.save() {
            Ok(()) => {
                // Rebuild tray menu so labels immediately reflect the new language.
                if let Ok(new_tray) = TrayController::new(lang) {
                    self.tray = Some(new_tray);
                }
                if let Some(info) = &self.available_update {
                    self.update_status =
                        Some(format!("{}{}", s.update_badge_prefix, info.version));
                }
                self.status_is_error = false;
                self.status_message = s.status_saved.to_string();
            }
            Err(_) => {
                self.status_is_error = true;
                self.status_message = s.status_save_failed.to_string();
            }
        }
        cx.notify();
    }

    pub fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        self.manual_paused = !self.manual_paused;
        if !self.manual_paused {
            self.last_auto_rotate = Instant::now();
        }
        let s = Strings::get(self.cfg.lang());
        self.status_is_error = false;
        self.status_message = if self.manual_paused {
            s.status_paused.to_string()
        } else {
            s.status_resumed.to_string()
        };
        cx.notify();
    }

    pub fn trigger_toggle_icons(&mut self, cx: &mut Context<Self>) {
        let s = Strings::get(self.cfg.lang());
        let ok = desktop_tweaks::toggle_desktop_icons();
        self.status_is_error = !ok;
        self.status_message = if ok {
            s.status_icons_toggled.to_string()
        } else {
            s.status_icons_unsupported.to_string()
        };
        cx.notify();
    }

    pub fn reload_library_state(&mut self) {
        let hdata = history::load();
        self.history_index = hdata.current_index;
        self.current_entry = usize::try_from(hdata.current_index)
            .ok()
            .and_then(|i| hdata.items.get(i).cloned());
        self.can_back = hdata.current_index > 0 && !hdata.items.is_empty();
        self.can_forward =
            hdata.current_index >= 0 && (hdata.current_index as usize + 1) < hdata.items.len();

        let hist_path = self
            .current_entry
            .as_ref()
            .map(history::entry_image_path)
            .filter(|p| p.exists());
        let fallback_wp = logger::wallpaper_path();
        self.current_preview_path =
            hist_path.or_else(|| fallback_wp.exists().then_some(fallback_wp));

        if let Some(entry) = self.current_entry.as_mut()
            && entry.dominant_colors.is_empty()
            && let Some(p) = self.current_preview_path.as_ref()
            && let Ok(bytes) = std::fs::read(p)
            && let Ok(img) = image::load_from_memory(&bytes)
        {
            let (pal, lum) = crate::image_ops::extract_palette(&img, 5);
            entry.dominant_colors = pal;
            entry.luminance = lum;
        }

        self.history_items = hdata.items;
        self.favorite_files = history::list_favorites();
        self.monitors = desktop::list_monitors();
    }

    fn sync_sliders_to_cfg(&mut self, cx: &App) {
        self.cfg.effects.blur_radius = self.blur_slider.read(cx).value().end();
        self.cfg.effects.dim_amount = self.dim_slider.read(cx).value().end() / 100.0;
        self.cfg.effects.vignette_strength = self.vignette_slider.read(cx).value().end() / 100.0;
    }

    pub fn sync_inputs_to_cfg(&mut self, cx: &App) {
        self.cfg.topics = self.topics_input.read(cx).value().to_string();
        self.cfg.local_folder = self.local_folder_input.read(cx).value().to_string();
        let res = self.resolution_input.read(cx).value().trim().to_string();
        self.cfg.resolution = if res.is_empty() {
            "Auto".to_string()
        } else {
            res
        };
        self.cfg.wallhaven_api_key = self.wallhaven_key_input.read(cx).value().to_string();
        self.cfg.nasa_api_key = self.nasa_key_input.read(cx).value().to_string();
        self.cfg.unsplash_api_key = self.unsplash_key_input.read(cx).value().to_string();
        self.cfg.post_change_script = self.hook_script_input.read(cx).value().to_string();
        self.cfg.menu_label = self.menu_label_input.read(cx).value().to_string();
        self.cfg.hotkey_next = self.hotkey_next_input.read(cx).value().to_string();
        self.cfg.hotkey_prev = self.hotkey_prev_input.read(cx).value().to_string();
        self.sync_sliders_to_cfg(cx);
        self.cfg.normalize();
    }

    pub fn save_config(&mut self, cx: &mut Context<Self>) {
        self.sync_inputs_to_cfg(cx);
        let s = Strings::get(self.cfg.lang());
        match self.cfg.save() {
            Ok(()) => {
                if let Some(hk) = self.hotkeys.as_mut() {
                    hk.update(&self.cfg.hotkey_next, &self.cfg.hotkey_prev);
                }
                self.status_is_error = false;
                self.status_message = s.status_saved.to_string();
            }
            Err(_) => {
                self.status_is_error = true;
                self.status_message = s.status_save_failed.to_string();
            }
        }
        cx.notify();
    }

    pub fn reset_defaults(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cfg = AppConfig::default();
        self.topics_input
            .update(cx, |s, cx| s.set_value(cfg.topics.clone(), window, cx));
        self.local_folder_input
            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.resolution_input
            .update(cx, |s, cx| s.set_value(cfg.resolution.clone(), window, cx));
        self.wallhaven_key_input
            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.nasa_key_input
            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.unsplash_key_input
            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.hook_script_input
            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.menu_label_input
            .update(cx, |s, cx| s.set_value(cfg.menu_label.clone(), window, cx));
        self.hotkey_next_input
            .update(cx, |s, cx| s.set_value(cfg.hotkey_next.clone(), window, cx));
        self.hotkey_prev_input
            .update(cx, |s, cx| s.set_value(cfg.hotkey_prev.clone(), window, cx));
        self.blur_slider.update(cx, |s, cx| s.set_value(0.0, window, cx));
        self.dim_slider.update(cx, |s, cx| s.set_value(0.0, window, cx));
        self.vignette_slider
            .update(cx, |s, cx| s.set_value(0.0, window, cx));
        self.cfg = cfg;
        let _ = self.cfg.save();
        if let Some(hk) = self.hotkeys.as_mut() {
            hk.update(&self.cfg.hotkey_next, &self.cfg.hotkey_prev);
        }
        let lang = self.cfg.lang();
        if let Ok(new_tray) = TrayController::new(lang) {
            self.tray = Some(new_tray);
        }
        let s = Strings::get(lang);
        self.status_is_error = false;
        self.status_message = s.status_reset.to_string();
        cx.notify();
    }

    pub fn notify_copied(&mut self, hex: &str, cx: &mut Context<Self>) {
        let s = Strings::get(self.cfg.lang());
        self.status_is_error = false;
        self.status_message = format!("{} {hex}", s.status_copied_prefix);
        cx.notify();
    }

    pub fn trigger_next(&mut self, force: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.sync_inputs_to_cfg(cx);
        let _ = self.cfg.save();
        let s = Strings::get(self.cfg.lang());
        self.busy = true;
        self.status_is_error = false;
        self.status_message = s.status_changing.to_string();
        self.last_auto_rotate = Instant::now();
        let mut cfg = self.cfg.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = engine::apply_next(&mut cfg, force);
            let _ = tx.send(WorkerEvent::WallpaperChanged(res));
        });
        cx.notify();
    }

    pub fn trigger_prev(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status_is_error = false;
        self.status_message = Strings::get(self.cfg.lang()).status_changing.to_string();
        let cfg = self.cfg.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = engine::apply_previous(&cfg);
            let _ = tx.send(WorkerEvent::WallpaperChanged(res));
        });
        cx.notify();
    }

    pub fn trigger_forward(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status_is_error = false;
        self.status_message = Strings::get(self.cfg.lang()).status_changing.to_string();
        let mut cfg = self.cfg.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = engine::apply_forward(&mut cfg);
            let _ = tx.send(WorkerEvent::WallpaperChanged(res));
        });
        cx.notify();
    }

    pub fn trigger_apply_history(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status_is_error = false;
        self.status_message = Strings::get(self.cfg.lang()).status_changing.to_string();
        let cfg = self.cfg.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = engine::apply_history_index(&cfg, index);
            let _ = tx.send(WorkerEvent::WallpaperChanged(res));
        });
        cx.notify();
    }

    pub fn trigger_apply_file(
        &mut self,
        path: PathBuf,
        label: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status_is_error = false;
        self.status_message = Strings::get(self.cfg.lang()).status_changing.to_string();
        let cfg = self.cfg.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = engine::apply_local_file(&cfg, &path, label.as_deref());
            let _ = tx.send(WorkerEvent::WallpaperChanged(res));
        });
        cx.notify();
    }

    pub fn trigger_apply_url(&mut self, item: BrowseItem, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status_is_error = false;
        let prefix = Strings::get(self.cfg.lang()).loading.trim_end_matches("...");
        self.status_message = format!("{prefix} \"{}\"...", item.title);
        let cfg = self.cfg.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = engine::apply_url(&cfg, &item.full_url, &item.title, &item.copyright);
            let _ = tx.send(WorkerEvent::WallpaperChanged(res));
        });
        cx.notify();
    }

    pub fn trigger_favorite(&mut self, cx: &mut Context<Self>) {
        let wp = logger::wallpaper_path();
        let s = Strings::get(self.cfg.lang());
        match history::save_favorite(&wp, self.current_entry.as_ref()) {
            Ok(_) => {
                self.status_is_error = false;
                self.status_message = s.status_fav_saved.to_string();
                self.favorite_files = history::list_favorites();
            }
            Err(_) => {
                self.status_is_error = true;
                self.status_message = s.status_fav_empty.to_string();
            }
        }
        cx.notify();
    }

    pub fn load_explore(&mut self, src: ExploreSource, cx: &mut Context<Self>) {
        self.explore_source = src;
        self.explore_loading = true;
        self.explore_error = None;
        self.explore_req_id = self.explore_req_id.wrapping_add(1);
        let req_id = self.explore_req_id;
        self.sync_inputs_to_cfg(cx);
        let query = self.explore_query_input.read(cx).value().to_string();
        let cfg = self.cfg.clone();
        let res = crate::config::resolve_resolution(&cfg.resolution);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let loaded = match src {
                ExploreSource::BingDaily => sources::bing::browse(&cfg),
                ExploreSource::Wallhaven => sources::wallhaven::browse(&cfg, &query, res),
                ExploreSource::NasaApod => sources::nasa::browse(&cfg),
                ExploreSource::Wikimedia => sources::wikimedia::browse(&query),
                ExploreSource::Unsplash => sources::unsplash::browse(&cfg, &query),
            }
            .map_err(|e| e.to_string());
            let _ = tx.send(WorkerEvent::ExploreLoaded(req_id, src, loaded));
        });
        cx.notify();
    }

    fn spawn_thumbnails(&self, items: &[BrowseItem]) {
        let thumbs_dir = logger::thumbnails_dir();
        for item in items.iter().take(18) {
            let id = item.id.clone();
            let url = item.thumb_url.clone();
            if url.is_empty() {
                continue;
            }
            let hash = updater::sha256_hex(url.as_bytes());
            let file_name = format!("{}.jpg", &hash[..16]);
            let dst = thumbs_dir.join(file_name);
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                if dst.exists() {
                    let _ = tx.send(WorkerEvent::ThumbnailReady(id, dst));
                    return;
                }
                if let Ok(bytes) = sources::download_bytes_with_retry(&url, 15, 0)
                    && let Ok(img) = image::load_from_memory(&bytes)
                {
                    let small = img.thumbnail(400, 260).to_rgb8();
                    if let Ok(jpg) = crate::image_ops::encode_jpeg(&small, 82)
                        && crate::config::atomic_write_bytes(&dst, &jpg).is_ok()
                    {
                        let _ = tx.send(WorkerEvent::ThumbnailReady(id, dst));
                    }
                }
            });
        }
    }

    pub fn spawn_integration_refresh(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let snap = IntegrationSnapshot::query();
            let _ = tx.send(WorkerEvent::IntegrationRefreshed(snap));
        });
    }

    fn spawn_startup_maintenance(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            updater::cleanup_old_binary();
            integration::refresh_menu_icon_if_registered();
            let report = integration::cleanup_legacy_non_elevated();
            if report.removed_any() {
                let _ = tx.send(WorkerEvent::LegacyCleaned(report));
            } else {
                let snap = IntegrationSnapshot::query();
                let _ = tx.send(WorkerEvent::IntegrationRefreshed(snap));
            }
            std::thread::sleep(Duration::from_secs(2));
            let res = updater::check_for_update().map_err(|e| e.to_string());
            let _ = tx.send(WorkerEvent::UpdateChecked(res, true));
        });
    }

    pub fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        if self.update_checking || self.update_installing {
            return;
        }
        self.update_checking = true;
        self.update_status = Some(Strings::get(self.cfg.lang()).checking.to_string());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = updater::check_for_update().map_err(|e| e.to_string());
            let _ = tx.send(WorkerEvent::UpdateChecked(res, false));
        });
        cx.notify();
    }

    pub fn install_update(&mut self, cx: &mut Context<Self>) {
        if self.update_installing {
            return;
        }
        let Some(info) = self.available_update.clone() else {
            return;
        };
        self.update_installing = true;
        self.status_is_error = false;
        let prefix = Strings::get(self.cfg.lang()).updating.trim_end_matches("...");
        self.status_message = format!("{prefix} v{}...", info.version);
        self.update_status = Some(self.status_message.clone());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let target_exe = integration::exe_path();
            let res = updater::download_and_stage(&info, &target_exe)
                .and_then(|staged| updater::apply_staged_update(&staged, &target_exe, true))
                .map(|()| info.version)
                .map_err(|e| e.to_string());
            let _ = tx.send(WorkerEvent::UpdateInstalled(res));
        });
        cx.notify();
    }

    pub fn open_releases_page(&self) {
        let url = self
            .available_update
            .as_ref()
            .map(|u| u.html_url.clone())
            .unwrap_or_else(updater::releases_page_url);
        platform::open_url(&url);
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        apply_theme_mode(self.dark_mode, cx);
        cx.notify();
    }

    pub fn navigate(&mut self, page: NavPage, cx: &mut Context<Self>) {
        self.page = page;
        if page == NavPage::Explore && self.explore_items.is_empty() && !self.explore_loading {
            self.load_explore(self.explore_source, cx);
            return;
        }
        if page == NavPage::Library {
            self.reload_library_state();
        } else if page == NavPage::Monitors {
            self.monitors = desktop::list_monitors();
        } else if page == NavPage::Advanced {
            self.spawn_integration_refresh();
        }
        cx.notify();
    }

    pub fn open_current_in_explorer(&self) {
        platform::reveal_file(&logger::wallpaper_path());
    }

    pub fn open_favorites_dir(&self) {
        platform::open_directory(&logger::favorites_dir());
    }

    pub fn open_log_file(&mut self, cx: &mut Context<Self>) {
        let log = logger::log_path();
        if log.exists() {
            platform::open_file(&log);
        } else {
            self.status_is_error = false;
            self.status_message = Strings::get(self.cfg.lang()).status_no_logs.to_string();
            cx.notify();
        }
    }

    pub fn active_pause_reason(&self) -> bool {
        self.manual_paused || self.cached_smart_paused
    }
}

impl Render for BackPaintApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.cfg.lang();
        let dark = self.dark_mode;
        let status_color = if self.status_is_error {
            cx.theme().danger
        } else {
            cx.theme().muted_foreground
        };
        let source_label = source_display_name(WallpaperSource::from_i32(self.cfg.source), lang);
        let logo_path = ensure_brand_logo_path();

        v_flex()
            .id("backpaint_root")
            .track_focus(&self.focus_handle)
            .size_full()
            .overflow_hidden()
            .bg(brand_app_bg(dark))
            .text_color(cx.theme().foreground)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                // Only handle unmodified keys when root (not a text input) has focus
                if !this.focus_handle.is_focused(window)
                    || ev.keystroke.modifiers.control
                    || ev.keystroke.modifiers.alt
                    || ev.keystroke.modifiers.platform
                    || ev.keystroke.modifiers.shift
                {
                    return;
                }
                match ev.keystroke.key.as_str() {
                    "left" => this.trigger_prev(cx),
                    "right" => this.trigger_forward(cx),
                    "space" => this.trigger_next(true, cx),
                    "f" => this.trigger_favorite(cx),
                    "i" => this.trigger_toggle_icons(cx),
                    _ => {}
                }
            }))
            .child(
                TitleBar::new()
                    .bg(brand_sidebar_bg(dark))
                    .border_color(brand_border(dark))
                    .text_color(cx.theme().foreground)
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(18.))
                                    .h(px(18.))
                                    .flex_shrink_0()
                                    .rounded(px(RADIUS_LOGO))
                                    .overflow_hidden()
                                    .child(img(logo_path).size_full().object_fit(ObjectFit::Contain)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(cx.theme().foreground)
                                    .child(APP_DISPLAY_NAME),
                            )
                            .child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(px(RADIUS_BADGE))
                                    .bg(brand_amber_soft(dark))
                                    .text_xs()
                                    .text_color(if dark {
                                        rgb(0xfbbf24)
                                    } else {
                                        rgb(0xb45309)
                                    })
                                    .child(format!("v{APP_VERSION}")),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(sidebar::render(self, cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .overflow_hidden()
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .overflow_hidden()
                                    .p_5()
                                    .child(match self.page {
                                        NavPage::Home => {
                                            views::home::render(self, cx).into_any_element()
                                        }
                                        NavPage::Explore => {
                                            views::explore::render(self, cx).into_any_element()
                                        }
                                        NavPage::Library => {
                                            views::library::render(self, cx).into_any_element()
                                        }
                                        NavPage::Monitors => {
                                            views::monitors::render(self, cx).into_any_element()
                                        }
                                        NavPage::Settings => {
                                            views::settings::render(self, cx).into_any_element()
                                        }
                                        NavPage::Advanced => {
                                            views::advanced::render(self, cx).into_any_element()
                                        }
                                    }),
                            )
                            .child(
                                h_flex()
                                    .h(px(28.))
                                    .flex_shrink_0()
                                    .px_5()
                                    .gap_2()
                                    .items_center()
                                    .justify_between()
                                    .border_t_1()
                                    .border_color(brand_border(dark))
                                    .bg(brand_card_bg(dark))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(status_color)
                                            .truncate()
                                            .child(self.status_message.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .text_color(if dark {
                                                rgb(0xfbbf24)
                                            } else {
                                                rgb(0xb45309)
                                            })
                                            .child(source_label),
                                    ),
                            ),
                    ),
            )
    }
}
