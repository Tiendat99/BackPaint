use super::state::{ExploreSource, NavPage, WorkerEvent};
use super::BackPaintApp;
use crate::config::AppConfig;
use crate::engine;
use crate::history;
use crate::i18n::Strings;
use crate::logger;
use crate::os::reminder_overlay::{ReminderKind, ReminderPopup};
use crate::os::{desktop_tweaks, guards, integration, platform};
use crate::sources::{self, BrowseItem};
use crate::ui::{apply_theme_mode, reminder_window};
use crate::updater;
use gpui_kit::*;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Instant;

impl BackPaintApp {
    pub fn trigger_reminder_now(&mut self, force_preview: bool, cx: &mut Context<Self>) {
        self.last_reminder = Instant::now();
        let lang = self.cfg.lang();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            if !force_preview && guards::is_fullscreen_active() {
                return;
            }
            let popup = ReminderPopup::new(ReminderKind::random(), lang);
            let _ = tx.send(WorkerEvent::ReminderReady(popup));
        });
        cx.notify();
    }

    pub(super) fn open_reminder_popup(&mut self, popup: ReminderPopup, cx: &mut Context<Self>) {
        self.reminder_gen = self.reminder_gen.wrapping_add(1);
        let reminder_seq = self.reminder_gen;
        let lang = self.cfg.lang();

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
    }

    pub fn set_language(&mut self, code: &str, cx: &mut Context<Self>) {
        self.cfg.language = code.to_string();
        let lang = self.cfg.lang();
        let s = Strings::get(lang);
        if self.persist_cfg(cx) {
            // Update existing tray menu labels in-place without recreating tray or re-running GTK init.
            if let Some(tray) = &self.tray {
                tray.update_labels(lang);
            }
            if let Some(info) = &self.available_update {
                self.update_status = Some(format!("{}{}", s.update_badge_prefix, info.version));
            }
            self.status_is_error = false;
            self.status_message = s.status_saved.to_string();
        }
        cx.notify();
    }

    pub fn set_close_to_tray(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.cfg.close_to_tray = enabled;
        self.close_to_tray_flag.store(enabled, Ordering::Relaxed);
        self.persist_cfg(cx);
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
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let ok = desktop_tweaks::toggle_desktop_icons();
            let _ = tx.send(WorkerEvent::IconsToggled(ok));
        });
        cx.notify();
    }

    pub fn reload_library_state(&mut self) {
        self.spawn_reload_library();
    }

    pub(super) fn sync_sliders_to_cfg(&mut self, cx: &App) {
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
        if self.persist_cfg(cx) {
            self.close_to_tray_flag
                .store(self.cfg.close_to_tray, Ordering::Relaxed);
            let hk_warnings = self
                .hotkeys
                .as_mut()
                .map(|hk| hk.update(&self.cfg.hotkey_next, &self.cfg.hotkey_prev))
                .unwrap_or_default();
            if hk_warnings.is_empty() {
                self.status_is_error = false;
                self.status_message = s.status_saved.to_string();
            } else {
                self.status_is_error = true;
                self.status_message = hk_warnings.join(" | ");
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
        self.blur_slider
            .update(cx, |s, cx| s.set_value(0.0, window, cx));
        self.dim_slider
            .update(cx, |s, cx| s.set_value(0.0, window, cx));
        self.vignette_slider
            .update(cx, |s, cx| s.set_value(0.0, window, cx));
        self.close_to_tray_flag
            .store(cfg.close_to_tray, Ordering::Relaxed);
        self.cfg = cfg;
        let saved = self.persist_cfg(cx);
        if let Some(hk) = self.hotkeys.as_mut() {
            let _ = hk.update(&self.cfg.hotkey_next, &self.cfg.hotkey_prev);
        }
        let lang = self.cfg.lang();
        if let Some(tray) = &self.tray {
            tray.update_labels(lang);
        }
        if saved {
            let s = Strings::get(lang);
            self.status_is_error = false;
            self.status_message = s.status_reset.to_string();
        }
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
        let saved = self.persist_cfg(cx);
        let s = Strings::get(self.cfg.lang());
        self.busy = true;
        if saved {
            self.status_is_error = false;
            self.status_message = s.status_changing.to_string();
        }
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
            let res = engine::apply_forward(&mut cfg, true);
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
            if !item.download_location.is_empty() {
                sources::unsplash::notify_download(&cfg, &item.download_location);
            }
            let res = engine::apply_url(&cfg, &item.full_url, &item.title, &item.copyright);
            let _ = tx.send(WorkerEvent::WallpaperChanged(res));
        });
        cx.notify();
    }

    pub fn trigger_favorite(&mut self, cx: &mut Context<Self>) {
        let wp = logger::wallpaper_path();
        let entry = self.current_entry.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = history::save_favorite(&wp, entry.as_ref());
            let _ = tx.send(WorkerEvent::FavoriteSaved(res));
        });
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
        self.cfg.dark_mode = Some(self.dark_mode);
        self.persist_cfg(cx);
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
            self.spawn_reload_library();
        } else if page == NavPage::Monitors {
            self.spawn_refresh_monitors();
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
}
