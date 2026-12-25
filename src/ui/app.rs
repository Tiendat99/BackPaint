use crate::config::{AppConfig, WallpaperSource};
use crate::engine::{self, ChangeResult};
use crate::history::{self, HistoryEntry};
use crate::logger;
use crate::os::hotkey::{HotkeyAction, HotkeyController};
use crate::os::tray::{TrayAction, TrayController};
use crate::os::{desktop, guards, integration, theme as os_theme};
use crate::sources::{self, BrowseItem};
use crate::ui::{apply_theme_mode, sidebar, views};
use crate::updater::{self, UpdateCheckResult, UpdateInfo};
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
    pub fn label(self) -> &'static str {
        match self {
            Self::BingDaily => "Bing hôm nay",
            Self::Wallhaven => "Wallhaven",
            Self::NasaApod => "Vũ trụ (NASA)",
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
    ExploreLoaded(ExploreSource, Result<Vec<BrowseItem>, String>),
    ThumbnailReady(String, PathBuf),
    IntegrationRefreshed(IntegrationSnapshot),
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
    pub task_disallow_battery: bool,
}

impl IntegrationSnapshot {
    pub fn query() -> Self {
        let task = integration::get_task_info();
        let legacy_hkcu = integration::find_legacy_hkcu_menus();
        let legacy_hklm = integration::find_legacy_hklm_menus();
        let legacy_tasks = integration::find_legacy_tasks();
        let mut legacy_items_summary = Vec::new();
        for k in &legacy_hkcu {
            legacy_items_summary.push(format!("Menu cũ: {k}"));
        }
        for k in &legacy_hklm {
            legacy_items_summary.push(format!("Menu cũ (Admin): {k}"));
        }
        for t in &legacy_tasks {
            legacy_items_summary.push(format!("Tác vụ lịch cũ: \\{t}"));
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
            task_disallow_battery: task.disallow_on_batteries,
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
        return "Không thể kết nối mạng. Vui lòng kiểm tra Internet và thử lại.".to_string();
    }
    if lower.contains("khóa truy cập") || lower.contains("cần khóa truy cập riêng") {
        return "Nguồn Unsplash cần khóa truy cập riêng trong Cài đặt → Tùy chọn nâng cao."
            .to_string();
    }
    if lower.contains("thư mục ảnh không tồn tại") {
        return "Thư mục ảnh đã chọn không tồn tại. Hãy chọn lại trong Cài đặt.".to_string();
    }
    if lower.contains("không tìm thấy ảnh hợp lệ") {
        return "Không tìm thấy ảnh phù hợp trong thư mục đã chọn.".to_string();
    }
    if lower.contains("quá nhỏ") {
        return "Ảnh có kích thước quá nhỏ, không phù hợp làm hình nền.".to_string();
    }
    if lower.contains("dns")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("connect")
        || lower.contains("network")
    {
        return "Không thể kết nối mạng. Vui lòng kiểm tra Internet và thử lại.".to_string();
    }
    if lower.contains("429") || lower.contains("rate limit") {
        return "Nguồn ảnh đang bận. Vui lòng đợi một lát rồi thử lại.".to_string();
    }
    if lower.contains("401") || lower.contains("403") {
        return "Khóa truy cập không hợp lệ hoặc không đủ quyền.".to_string();
    }
    "Chưa thể tải hình nền. Vui lòng thử lại sau.".to_string()
}

pub fn friendly_source_label(raw: &str) -> String {
    if raw.trim().is_empty() {
        return "Chưa có hình nền".to_string();
    }
    raw.replace("Local fallback: ", "Ảnh trên máy: ")
        .replace("Local: ", "Ảnh của tôi: ")
        .replace("Favorite: ", "Yêu thích: ")
        .replace("Bing Daily 4K", "Bing hôm nay")
        .replace("NASA APOD", "Vũ trụ (NASA)")
        .replace("Wikimedia Commons", "Wikimedia")
        .replace("Picsum Photos", "Ngẫu nhiên")
        .replace("Picsum", "Ngẫu nhiên")
}

pub struct BackPaintApp {
    pub page: NavPage,
    pub cfg: AppConfig,
    pub dark_mode: bool,
    pub busy: bool,
    pub manual_paused: bool,
    pub status_message: String,
    pub status_is_error: bool,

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

    // Background communication & subscriptions
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
    tray: Option<TrayController>,
    hotkeys: Option<HotkeyController>,
    last_auto_rotate: Instant,
    _subscriptions: Vec<Subscription>,
}

impl BackPaintApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cfg = AppConfig::load();
        let dark_mode = !os_theme::is_windows_light_theme();
        apply_theme_mode(dark_mode, cx);

        let (tx, rx) = mpsc::channel();

        let make_input = |val: &str, placeholder: &str, window: &mut Window, cx: &mut Context<Self>| {
            let v = val.to_string();
            let p = placeholder.to_string();
            cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder(p);
                state.set_value(v, window, cx);
                state
            })
        };

        let explore_query_input =
            make_input("landscape", "Tìm ảnh theo chủ đề (vd: thiên nhiên, núi, tối giản)...", window, cx);
        let topics_input =
            make_input(&cfg.topics, "thiên nhiên, núi, không gian...", window, cx);
        let local_folder_input =
            make_input(&cfg.local_folder, r"Chọn thư mục ảnh trên máy", window, cx);
        let resolution_input = make_input(&cfg.resolution, "Auto hoặc 1920x1080", window, cx);
        let wallhaven_key_input =
            make_input(&cfg.wallhaven_api_key, "Để trống nếu không có", window, cx);
        let nasa_key_input =
            make_input(&cfg.nasa_api_key, "Để trống để dùng mặc định", window, cx);
        let unsplash_key_input =
            make_input(&cfg.unsplash_api_key, "Dán khóa truy cập Unsplash", window, cx);
        let hook_script_input =
            make_input(&cfg.post_change_script, "Tùy chọn: tệp lệnh chạy sau khi đổi", window, cx);
        let menu_label_input =
            make_input(&cfg.menu_label, "Đổi hình nền tiếp theo", window, cx);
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

        // Live UX subscriptions (Enter to search + real-time slider updates)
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

        // Handle close-to-tray when enabled
        window.on_window_should_close(cx, |window, cx| {
            let close_to_tray = AppConfig::load().close_to_tray;
            if close_to_tray {
                window.minimize_window();
                let _ = cx;
                false
            } else {
                true
            }
        });

        let tray = TrayController::new().ok();
        let hotkeys = HotkeyController::new(&cfg.hotkey_next, &cfg.hotkey_prev);

        let mut app = Self {
            page: NavPage::Home,
            cfg,
            dark_mode,
            busy: false,
            manual_paused: false,
            status_message: "Sẵn sàng.".to_string(),
            status_is_error: false,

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
            tx,
            rx,
            tray,
            hotkeys,
            last_auto_rotate: Instant::now(),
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
                    .timer(Duration::from_millis(200))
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

        while let Ok(ev) = self.rx.try_recv() {
            changed = true;
            match ev {
                WorkerEvent::WallpaperChanged(res) => {
                    self.busy = false;
                    self.status_is_error = !res.success;
                    self.status_message = if res.success {
                        if res.skipped {
                            "Đã tạm dừng tự động đổi.".to_string()
                        } else {
                            "Đã cập nhật hình nền.".to_string()
                        }
                    } else {
                        friendly_error(&res.message)
                    };
                    self.reload_library_state();
                }
                WorkerEvent::ExploreLoaded(src, result) => {
                    if self.explore_source == src {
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
                WorkerEvent::LegacyCleaned(report) => {
                    if report.removed_any() {
                        let count = report.removed_hkcu_menus.len() + report.removed_tasks.len();
                        self.status_is_error = false;
                        self.status_message = format!(
                            "Đã tự động dọn {count} mục menu/tác vụ lịch của phiên bản cũ."
                        );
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
                                self.update_status = Some(format!("Đã có phiên bản mới v{ver}"));
                                if !silent {
                                    self.status_is_error = false;
                                    self.status_message = format!(
                                        "Phát hiện phiên bản mới v{ver}. Mở Cài đặt để cập nhật."
                                    );
                                }
                            } else {
                                self.available_update = None;
                                self.update_status = Some(format!(
                                    "Đang dùng bản mới nhất (v{})",
                                    crate::config::APP_VERSION
                                ));
                                if !silent {
                                    self.status_is_error = false;
                                    self.status_message = format!(
                                        "Bạn đang dùng phiên bản mới nhất (v{}).",
                                        crate::config::APP_VERSION
                                    );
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
                            self.status_message =
                                format!("Đã cập nhật lên v{ver}. Đang khởi động lại...");
                            cx.quit();
                            return;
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

        let tray_action = self.tray.as_ref().and_then(|t| t.poll_action());
        if let Some(action) = tray_action {
            changed = true;
            match action {
                TrayAction::OpenWindow => cx.activate(true),
                TrayAction::Next => self.trigger_next(true, cx),
                TrayAction::Prev => self.trigger_prev(cx),
                TrayAction::Forward => self.trigger_forward(cx),
                TrayAction::Favorite => self.trigger_favorite(cx),
                TrayAction::ToggleDesktopIcons => {
                    let ok = crate::os::desktop_tweaks::toggle_desktop_icons();
                    let s = crate::i18n::Strings::get(self.config.lang());
                    self.status_message = if ok {
                        s.icons_toggled.to_string()
                    } else {
                        "Could not toggle desktop icons.".to_string()
                    };
                }
                TrayAction::TogglePause => {
                    self.manual_paused = !self.manual_paused;
                    self.status_message = if self.manual_paused {
                        "Đã tạm dừng tự động đổi.".to_string()
                    } else {
                        "Đã tiếp tục tự động đổi.".to_string()
                    };
                }
                TrayAction::Quit => {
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

        if !self.manual_paused && !self.busy && self.cfg.internal_interval_minutes > 0 {
            let interval = Duration::from_secs(self.cfg.internal_interval_minutes as u64 * 60);
            if self.last_auto_rotate.elapsed() >= interval {
                self.last_auto_rotate = Instant::now();
                self.trigger_next(false, cx);
                changed = true;
            }
        }

        if changed {
            cx.notify();
        }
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
        self.cfg.resolution = if res.is_empty() { "Auto".to_string() } else { res };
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
        match self.cfg.save() {
            Ok(()) => {
                if let Some(hk) = self.hotkeys.as_mut() {
                    hk.update(&self.cfg.hotkey_next, &self.cfg.hotkey_prev);
                }
                self.status_is_error = false;
                self.status_message = "Đã lưu cài đặt.".to_string();
            }
            Err(_) => {
                self.status_is_error = true;
                self.status_message = "Chưa lưu được cài đặt. Vui lòng thử lại.".to_string();
            }
        }
        cx.notify();
    }

    pub fn reset_defaults(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cfg = AppConfig::default();
        self.topics_input.update(cx, |s, cx| s.set_value(cfg.topics.clone(), window, cx));
        self.local_folder_input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.resolution_input.update(cx, |s, cx| s.set_value(cfg.resolution.clone(), window, cx));
        self.wallhaven_key_input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.nasa_key_input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.unsplash_key_input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.hook_script_input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.menu_label_input.update(cx, |s, cx| s.set_value(cfg.menu_label.clone(), window, cx));
        self.hotkey_next_input.update(cx, |s, cx| s.set_value(cfg.hotkey_next.clone(), window, cx));
        self.hotkey_prev_input.update(cx, |s, cx| s.set_value(cfg.hotkey_prev.clone(), window, cx));
        self.blur_slider.update(cx, |s, cx| s.set_value(0.0, window, cx));
        self.dim_slider.update(cx, |s, cx| s.set_value(0.0, window, cx));
        self.vignette_slider.update(cx, |s, cx| s.set_value(0.0, window, cx));
        self.cfg = cfg;
        let _ = self.cfg.save();
        self.status_is_error = false;
        self.status_message = "Đã khôi phục cài đặt mặc định.".to_string();
        cx.notify();
    }

    pub fn notify_copied(&mut self, hex: &str, cx: &mut Context<Self>) {
        self.status_is_error = false;
        self.status_message = format!("Đã sao chép màu {hex}.");
        cx.notify();
    }

    pub fn trigger_next(&mut self, force: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.sync_inputs_to_cfg(cx);
        let _ = self.cfg.save();
        self.busy = true;
        self.status_is_error = false;
        self.status_message = "Đang đổi hình nền...".to_string();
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
        self.status_message = "Đang quay lại ảnh trước...".to_string();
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
        self.status_message = "Đang chuyển sang ảnh tiếp theo...".to_string();
        let cfg = self.cfg.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = engine::apply_forward(&cfg);
            let _ = tx.send(WorkerEvent::WallpaperChanged(res));
        });
        cx.notify();
    }

    pub fn trigger_apply_history(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status_message = "Đang đặt hình nền...".to_string();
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
        self.status_message = "Đang đặt hình nền...".to_string();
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
        self.status_message = format!("Đang tải \"{}\"...", item.title);
        let cfg = self.cfg.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let label = item.title.clone();
            let res = engine::apply_url(&cfg, &item.full_url, &label, &item.copyright);
            let _ = tx.send(WorkerEvent::WallpaperChanged(res));
        });
        cx.notify();
    }

    pub fn trigger_favorite(&mut self, cx: &mut Context<Self>) {
        let wp = logger::wallpaper_path();
        match history::save_favorite(&wp, self.current_entry.as_ref()) {
            Ok(_) => {
                self.status_is_error = false;
                self.status_message = "Đã thêm vào mục Yêu thích.".to_string();
                self.favorite_files = history::list_favorites();
            }
            Err(_) => {
                self.status_is_error = true;
                self.status_message = "Chưa có hình nền nào để lưu.".to_string();
            }
        }
        cx.notify();
    }

    pub fn load_explore(&mut self, src: ExploreSource, cx: &mut Context<Self>) {
        self.explore_source = src;
        self.explore_loading = true;
        self.explore_error = None;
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
            let _ = tx.send(WorkerEvent::ExploreLoaded(src, loaded));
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
            let file_name = format!(
                "{}.jpg",
                id.chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                    .collect::<String>()
            );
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

    /// Runs non-blocking startup tasks: removes leftover `.old` binaries from updates,
    /// cleans legacy HKCU menus / non-elevated scheduled tasks, refreshes OS snapshot,
    /// and silently checks GitHub for a newer release.
    fn spawn_startup_maintenance(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            updater::cleanup_old_binary();
            let report = integration::cleanup_legacy_non_elevated();
            if report.removed_any() {
                let _ = tx.send(WorkerEvent::LegacyCleaned(report));
            } else {
                let snap = IntegrationSnapshot::query();
                let _ = tx.send(WorkerEvent::IntegrationRefreshed(snap));
            }
            // Silent background update check after a brief pause so startup stays snappy.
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
        self.update_status = Some("Đang kiểm tra bản cập nhật...".to_string());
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
        self.status_message = format!("Đang tải bản cập nhật v{}...", info.version);
        self.update_status = Some(format!("Đang tải và xác thực v{}...", info.version));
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
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("cmd.exe")
                .args(["/C", "start", "", &url])
                .creation_flags(0x0800_0000)
                .spawn();
        }
        #[cfg(not(target_os = "windows"))]
        let _ = url;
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
        let path = logger::wallpaper_path();
        if path.exists() {
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("explorer.exe")
                    .raw_arg(format!("/select,\"{}\"", path.display()))
                    .spawn();
            }
            #[cfg(not(target_os = "windows"))]
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", path.display()))
                .spawn();
        }
    }

    pub fn open_favorites_dir(&self) {
        let dir = logger::favorites_dir();
        let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
    }

    pub fn open_log_file(&mut self, cx: &mut Context<Self>) {
        let log = logger::log_path();
        if log.exists() {
            let _ = std::process::Command::new("notepad.exe").arg(log).spawn();
        } else {
            self.status_is_error = false;
            self.status_message = "Chưa có nhật ký hoạt động.".to_string();
            cx.notify();
        }
    }

    pub fn active_pause_reason(&self) -> bool {
        self.manual_paused || guards::check_smart_pause(&self.cfg).paused
    }
}

impl Render for BackPaintApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status_color = if self.status_is_error {
            cx.theme().danger
        } else {
            cx.theme().muted_foreground
        };

        let source_label = WallpaperSource::from_i32(self.cfg.source).display_name();

        h_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(sidebar::render(self, cx))
            .child(
                v_flex()
                    .flex_1()
                    .h_full()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_1()
                            .w_full()
                            .overflow_hidden()
                            .p_6()
                            .child(match self.page {
                                NavPage::Home => views::home::render(self, cx).into_any_element(),
                                NavPage::Explore => views::explore::render(self, cx).into_any_element(),
                                NavPage::Library => views::library::render(self, cx).into_any_element(),
                                NavPage::Monitors => views::monitors::render(self, cx).into_any_element(),
                                NavPage::Settings => views::settings::render(self, cx).into_any_element(),
                                NavPage::Advanced => views::advanced::render(self, cx).into_any_element(),
                            }),
                    )
                    .child(
                        h_flex()
                            .h(px(34.))
                            .px_6()
                            .items_center()
                            .justify_between()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .bg(cx.theme().group_box)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(status_color)
                                    .truncate()
                                    .child(self.status_message.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(source_label),
                            ),
                    ),
            )
    }
}
