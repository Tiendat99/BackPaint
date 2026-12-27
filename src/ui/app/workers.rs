use super::state::{
    IntegrationSnapshot, LibrarySnapshot, MAX_CONCURRENT_THUMBNAILS, WorkerEvent, friendly_error,
    log_save_err, should_yield_to_os_scheduler,
};
use super::BackPaintApp;
use crate::config::APP_VERSION;
use crate::history;
use crate::i18n::Strings;
use crate::logger;
use crate::os::hotkey::HotkeyAction;
use crate::os::tray::TrayAction;
use crate::os::{desktop, guards, integration};
use crate::sources::{self, BrowseItem};
use crate::updater;
use gpui_kit::*;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

impl BackPaintApp {
    pub(super) fn start_poll_loop(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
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

    pub(super) fn tick(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;

        while let Ok(ev) = self.rx.try_recv() {
            let (ev_changed, quit) = self.handle_worker_event(ev, cx);
            if quit {
                return;
            }
            if ev_changed {
                changed = true;
            }
        }

        // Refresh cached smart-pause status on a background thread (never block UI thread).
        if !self.smart_pause_checking
            && self.smart_pause_checked_at.elapsed() >= Duration::from_secs(5)
        {
            self.smart_pause_checked_at = Instant::now();
            self.smart_pause_checking = true;
            let cfg = self.cfg.clone();
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let paused = guards::check_smart_pause(&cfg).paused;
                let _ = tx.send(WorkerEvent::SmartPauseChecked(paused));
            });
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

        // Scheduled internal wallpaper rotation (yield when an active periodic OS
        // scheduler task already points to this binary to avoid double-rotating).
        if !self.manual_paused
            && !self.busy
            && self.cfg.interval_minutes > 0
            && !should_yield_to_os_scheduler(&self.integration)
        {
            let interval = Duration::from_secs(self.cfg.interval_minutes.max(1) as u64 * 60);
            if self.last_auto_rotate.elapsed() >= interval {
                self.last_auto_rotate = Instant::now();
                self.trigger_next(false, cx);
                changed = true;
            }
        }

        // Non-intrusive Anti-Back-Pain reminder check (uses cached smart-pause fullscreen state).
        let elapsed_mins = (self.last_reminder.elapsed().as_secs() / 60) as u32;
        if self.cfg.reminder_enabled
            && self.cfg.reminder_interval_minutes > 0
            && elapsed_mins >= self.cfg.reminder_interval_minutes
            && !self.cached_smart_paused
        {
            self.trigger_reminder_now(false, cx);
            changed = true;
        }

        if changed {
            cx.notify();
        }
    }

    fn handle_worker_event(&mut self, ev: WorkerEvent, cx: &mut Context<Self>) -> (bool, bool) {
        let s = Strings::get(self.cfg.lang());
        let mut changed = true;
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
                self.spawn_reload_library();
            }
            WorkerEvent::ExploreLoaded(req_id, src, result) => {
                if self.explore_req_id == req_id && self.explore_source == src {
                    self.explore_loading = false;
                    match result {
                        Ok(items) => {
                            self.explore_error = None;
                            self.spawn_thumbnails(req_id, &items);
                            self.explore_items = items;
                        }
                        Err(e) => {
                            self.explore_error = Some(friendly_error(&e));
                            self.explore_items.clear();
                        }
                    }
                }
            }
            WorkerEvent::ThumbnailReady(req_id, id, path) => {
                if self.explore_req_id == req_id {
                    self.thumb_cache.insert(id, path);
                }
            }
            WorkerEvent::LibraryReloaded(snap) => {
                self.history_items = snap.history_items;
                self.history_index = snap.history_index;
                self.current_entry = snap.current_entry;
                self.current_preview_path = snap.current_preview_path;
                self.can_back = snap.can_back;
                self.can_forward = snap.can_forward;
                self.favorite_files = snap.favorite_files;
                self.monitors = snap.monitors;
            }
            WorkerEvent::MonitorsRefreshed(monitors) => {
                self.monitors = monitors;
            }
            WorkerEvent::SmartPauseChecked(paused) => {
                self.smart_pause_checking = false;
                if paused != self.cached_smart_paused {
                    self.cached_smart_paused = paused;
                } else {
                    changed = false;
                }
            }
            WorkerEvent::IconsToggled(ok) => {
                self.status_is_error = !ok;
                self.status_message = if ok {
                    s.status_icons_toggled.to_string()
                } else {
                    s.status_icons_unsupported.to_string()
                };
            }
            WorkerEvent::FavoriteSaved(result) => match result {
                Ok(_) => {
                    self.status_is_error = false;
                    self.status_message = s.status_fav_saved.to_string();
                    self.spawn_reload_library();
                }
                Err(err) => {
                    self.status_is_error = true;
                    self.status_message = if err.contains("No current wallpaper") {
                        s.status_fav_empty.to_string()
                    } else {
                        err
                    };
                }
            },
            WorkerEvent::ReminderReady(popup) => {
                self.open_reminder_popup(popup, cx);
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
                    self.status_message = format!("{} ({count})", s.cleanup);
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
                            self.update_status = Some(format!("v{APP_VERSION}"));
                            if !silent {
                                self.status_is_error = false;
                                self.status_message =
                                    format!("v{APP_VERSION} ({})", s.status_ready);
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
                            format!("{} v{ver}", s.updating.trim_end_matches("..."));
                        if let Some(prev) = self.reminder_window.take() {
                            let _ = prev.update(cx, |_, window, _| window.remove_window());
                        }
                        cx.quit();
                        return (true, true);
                    }
                    Err(e) => {
                        self.update_status = Some(e.clone());
                        self.status_is_error = true;
                        self.status_message = e;
                    }
                }
            }
        }
        (changed, false)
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
                if let Err(e) = cfg.save() {
                    log_save_err("toggle_menu", &e);
                }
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
            if let Err(e) = cfg.save() {
                log_save_err("enable_autostart", &e);
            }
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

    pub fn spawn_reload_library(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let hdata = history::load();
            let mut current_entry = usize::try_from(hdata.current_index)
                .ok()
                .and_then(|i| hdata.items.get(i).cloned());
            let can_back = hdata.current_index > 0 && !hdata.items.is_empty();
            let can_forward =
                hdata.current_index >= 0 && (hdata.current_index as usize + 1) < hdata.items.len();

            let hist_path = current_entry
                .as_ref()
                .map(history::entry_image_path)
                .filter(|p| p.exists());
            let fallback_wp = logger::wallpaper_path();
            let current_preview_path =
                hist_path.or_else(|| fallback_wp.exists().then_some(fallback_wp));

            if let Some(entry) = current_entry.as_mut()
                && entry.dominant_colors.is_empty()
                && let Some(p) = current_preview_path.as_ref()
                && let Ok(bytes) = std::fs::read(p)
                && let Ok(img) = crate::image_ops::decode_with_limits(&bytes, "jpg")
            {
                let (pal, lum) = crate::image_ops::extract_palette(&img, 5);
                entry.dominant_colors = pal;
                entry.luminance = lum;
            }

            let snap = LibrarySnapshot {
                history_items: hdata.items,
                history_index: hdata.current_index,
                current_entry,
                current_preview_path,
                can_back,
                can_forward,
                favorite_files: history::list_favorites(),
                monitors: desktop::list_monitors(),
            };
            let _ = tx.send(WorkerEvent::LibraryReloaded(snap));
        });
    }

    pub fn spawn_refresh_monitors(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let monitors = desktop::list_monitors();
            let _ = tx.send(WorkerEvent::MonitorsRefreshed(monitors));
        });
    }

    pub(super) fn spawn_thumbnails(&self, req_id: u64, items: &[BrowseItem]) {
        let thumbs_dir = logger::thumbnails_dir();
        let jobs: VecDeque<(String, String, PathBuf)> = items
            .iter()
            .take(18)
            .filter(|i| !i.thumb_url.is_empty())
            .map(|item| {
                let hash = updater::sha256_hex(item.thumb_url.as_bytes());
                let dst = thumbs_dir.join(format!("{}.jpg", &hash[..16]));
                (item.id.clone(), item.thumb_url.clone(), dst)
            })
            .collect();
        if jobs.is_empty() {
            return;
        }
        let worker_count = jobs.len().min(MAX_CONCURRENT_THUMBNAILS);
        let queue = Arc::new(Mutex::new(jobs));
        for _ in 0..worker_count {
            let q = Arc::clone(&queue);
            let tx = self.tx.clone();
            std::thread::spawn(move || loop {
                let next_job = q.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
                let Some((id, url, dst)) = next_job else {
                    break;
                };
                if dst.exists() {
                    let _ = tx.send(WorkerEvent::ThumbnailReady(req_id, id, dst));
                    continue;
                }
                if let Ok(bytes) = sources::download_bytes_with_limit(
                    &url,
                    15,
                    0,
                    10 * 1024 * 1024,
                ) && let Ok(img) = crate::image_ops::decode_with_limits(&bytes, "jpg")
                {
                    let small = img.thumbnail(400, 260).to_rgb8();
                    if let Ok(jpg) = crate::image_ops::encode_jpeg(&small, 82)
                        && crate::config::atomic_write_bytes(&dst, &jpg).is_ok()
                    {
                        let _ = tx.send(WorkerEvent::ThumbnailReady(req_id, id, dst));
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

    pub(super) fn spawn_startup_maintenance(&self) {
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
}
