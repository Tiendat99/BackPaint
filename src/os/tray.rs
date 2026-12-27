use crate::config::APP_DISPLAY_NAME;
use crate::i18n::{Lang, Strings};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    OpenWindow,
    Next,
    Prev,
    Forward,
    Favorite,
    ToggleDesktopIcons,
    TogglePause,
    Quit,
}

pub struct TrayController {
    _tray: TrayIcon,
    id_open: tray_icon::menu::MenuId,
    id_next: tray_icon::menu::MenuId,
    id_prev: tray_icon::menu::MenuId,
    id_forward: tray_icon::menu::MenuId,
    id_fav: tray_icon::menu::MenuId,
    id_toggle_icons: tray_icon::menu::MenuId,
    id_pause: tray_icon::menu::MenuId,
    id_quit: tray_icon::menu::MenuId,
}

impl TrayController {
    pub fn new(lang: Lang) -> anyhow::Result<Self> {
        #[cfg(target_os = "linux")]
        {
            if std::env::var("DISPLAY").is_err() && std::env::var("WAYLAND_DISPLAY").is_err() {
                return Err(anyhow::anyhow!("No display available for system tray"));
            }
            // tray-icon / muda require GTK Rust bindings to be initialized on Linux before Menu::new().
            gtk::init().map_err(|e| anyhow::anyhow!("GTK initialization failed: {e}"))?;
        }
        let s = Strings::get(lang);
        let menu = Menu::new();
        let m_open = MenuItem::new(s.open_app, true, None);
        let m_next = MenuItem::new(s.new_wallpaper, true, None);
        let m_prev = MenuItem::new(s.prev_wallpaper, true, None);
        let m_forward = MenuItem::new(s.next_wallpaper, true, None);
        let m_fav = MenuItem::new(s.save_favorite, true, None);
        let m_toggle_icons = MenuItem::new(s.toggle_desktop_icons, true, None);
        let m_pause = MenuItem::new(s.toggle_pause, true, None);
        let m_quit = MenuItem::new(s.quit, true, None);

        menu.append(&m_open)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&m_next)?;
        menu.append(&m_prev)?;
        menu.append(&m_forward)?;
        menu.append(&m_fav)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&m_toggle_icons)?;
        menu.append(&m_pause)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&m_quit)?;

        let icon = load_tray_icon();
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(APP_DISPLAY_NAME)
            .with_icon(icon)
            .build()?;

        Ok(Self {
            _tray: tray,
            id_open: m_open.id().clone(),
            id_next: m_next.id().clone(),
            id_prev: m_prev.id().clone(),
            id_forward: m_forward.id().clone(),
            id_fav: m_fav.id().clone(),
            id_toggle_icons: m_toggle_icons.id().clone(),
            id_pause: m_pause.id().clone(),
            id_quit: m_quit.id().clone(),
        })
    }

    pub fn poll_action(&self) -> Option<TrayAction> {
        #[cfg(target_os = "linux")]
        {
            let mut count = 0;
            while gtk::events_pending() && count < 32 {
                gtk::main_iteration_do(false);
                count += 1;
            }
        }
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            let id = &ev.id;
            if id == &self.id_open {
                return Some(TrayAction::OpenWindow);
            } else if id == &self.id_next {
                return Some(TrayAction::Next);
            } else if id == &self.id_prev {
                return Some(TrayAction::Prev);
            } else if id == &self.id_forward {
                return Some(TrayAction::Forward);
            } else if id == &self.id_fav {
                return Some(TrayAction::Favorite);
            } else if id == &self.id_toggle_icons {
                return Some(TrayAction::ToggleDesktopIcons);
            } else if id == &self.id_pause {
                return Some(TrayAction::TogglePause);
            } else if id == &self.id_quit {
                return Some(TrayAction::Quit);
            }
        }
        None
    }
}

fn load_tray_icon() -> Icon {
    const PNG_BYTES: &[u8] = include_bytes!("../../assets/logo_128.png");
    if let Ok(img) = image::load_from_memory(PNG_BYTES) {
        let rgba = img
            .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        if let Ok(icon) = Icon::from_rgba(rgba.into_raw(), 32, 32) {
            return icon;
        }
    }
    // Fallback solid slate-blue square matching brand palette
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for _ in 0..(16 * 16) {
        pixels.extend_from_slice(&[30, 41, 59, 255]);
    }
    Icon::from_rgba(pixels, 16, 16).expect("fallback tray icon")
}
