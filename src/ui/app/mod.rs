mod actions;
mod state;
mod view;
mod workers;

pub use state::{
    ExploreSource, IntegrationSnapshot, LibraryTab, NavPage, WorkerEvent, friendly_source_label,
    ordered_wallpaper_sources,
};

use crate::config::{APP_DISPLAY_NAME, AppConfig};
use crate::history::HistoryEntry;
use crate::i18n::Strings;
use crate::logger;
use crate::os::hotkey::HotkeyController;
use crate::os::tray::TrayController;
use crate::os::{desktop, theme as os_theme};
use crate::sources::BrowseItem;
use crate::ui::{apply_theme_mode, reminder_window};
use crate::updater::UpdateInfo;
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::input::InputState;
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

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
    pub(super) reminder_gen: u64,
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
    pub(super) explore_req_id: u64,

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

    // Cached smart-pause state (refreshed on background thread every 5s)
    pub(super) cached_smart_paused: bool,
    pub(super) smart_pause_checking: bool,
    pub(super) smart_pause_checked_at: Instant,
    pub(super) close_to_tray_flag: Arc<AtomicBool>,

    // Focus & background communication
    pub(super) focus_handle: FocusHandle,
    pub(super) tx: Sender<WorkerEvent>,
    pub(super) rx: Receiver<WorkerEvent>,
    pub(super) tray: Option<TrayController>,
    pub(super) hotkeys: Option<HotkeyController>,
    pub(super) last_auto_rotate: Instant,
    pub(super) last_reminder: Instant,
    pub(super) _subscriptions: Vec<Subscription>,
}

impl BackPaintApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cfg = AppConfig::load();
        let lang = cfg.lang();
        let s = Strings::get(lang);
        let dark_mode = cfg
            .dark_mode
            .unwrap_or_else(|| !os_theme::is_system_light_theme());
        apply_theme_mode(dark_mode, cx);

        let (tx, rx) = mpsc::channel();
        let focus_handle = cx.focus_handle();

        let make_input =
            |val: &str, placeholder: &str, masked: bool, window: &mut Window, cx: &mut Context<Self>| {
                let v = val.to_string();
                let p = placeholder.to_string();
                cx.new(|cx| {
                    let mut state = InputState::new(window, cx).placeholder(p);
                    if masked {
                        state = state.masked(true);
                    }
                    state.set_value(v, window, cx);
                    state
                })
            };

        let explore_query_input =
            make_input("landscape", s.explore_placeholder, false, window, cx);
        let topics_input = make_input(&cfg.topics, "nature, minimal, space...", false, window, cx);
        let local_folder_input =
            make_input(&cfg.local_folder, s.local_folder_label, false, window, cx);
        let resolution_input = make_input(&cfg.resolution, "Auto / 1920x1080", false, window, cx);
        let wallhaven_key_input = make_input(&cfg.wallhaven_api_key, "Optional", true, window, cx);
        let nasa_key_input = make_input(&cfg.nasa_api_key, "Optional", true, window, cx);
        let unsplash_key_input = make_input(&cfg.unsplash_api_key, "Access key", true, window, cx);
        let hook_script_input =
            make_input(&cfg.post_change_script, "Optional script", false, window, cx);
        let menu_label_input =
            make_input(&cfg.menu_label, APP_DISPLAY_NAME, false, window, cx);
        let hotkey_next_input = make_input(&cfg.hotkey_next, "Ctrl+Alt+W", false, window, cx);
        let hotkey_prev_input =
            make_input(&cfg.hotkey_prev, "Ctrl+Alt+Shift+W", false, window, cx);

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
        let close_to_tray_flag = Arc::new(AtomicBool::new(cfg.close_to_tray));
        let close_flag_cb = Arc::clone(&close_to_tray_flag);
        window.on_window_should_close(cx, move |window, cx| {
            let should_minimize = has_tray && close_flag_cb.load(Ordering::Relaxed);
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

        let app = Self {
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

            monitors: Vec::new(),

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
            smart_pause_checking: false,
            smart_pause_checked_at: Instant::now() - Duration::from_secs(60),
            close_to_tray_flag,
            focus_handle,
            tx,
            rx,
            tray,
            hotkeys,
            last_auto_rotate: Instant::now(),
            last_reminder: Instant::now(),
            _subscriptions: subscriptions,
        };

        app.spawn_reload_library();
        app.spawn_startup_maintenance();
        app.start_poll_loop(cx);
        app
    }

    /// Saves `self.cfg`, logging any failure and surfacing `status_save_failed` in the UI.
    pub fn persist_cfg(&mut self, cx: &mut Context<Self>) -> bool {
        match self.cfg.save() {
            Ok(()) => true,
            Err(e) => {
                logger::warn(&format!("Failed to save config: {e}"));
                let s = Strings::get(self.cfg.lang());
                self.status_is_error = true;
                self.status_message = s.status_save_failed.to_string();
                cx.notify();
                false
            }
        }
    }

    pub fn active_pause_reason(&self) -> bool {
        self.manual_paused || self.cached_smart_paused
    }
}
