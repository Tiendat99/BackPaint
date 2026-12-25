use crate::config::{APP_DISPLAY_NAME, AppConfig};
use crate::i18n::Strings;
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
    pub fn new() -> anyhow::Result<Self> {
        #[cfg(target_os = "linux")]
        {
            if std::env::var("DISPLAY").is_err() && std::env::var("WAYLAND_DISPLAY").is_err() {
                return Err(anyhow::anyhow!("No display available for system tray"));
            }
        }
        let s = Strings::get(AppConfig::load().lang());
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
        let ev = MenuEvent::receiver().try_recv().ok()?;
        let id = &ev.id;
        if id == &self.id_open {
            Some(TrayAction::OpenWindow)
        } else if id == &self.id_next {
            Some(TrayAction::Next)
        } else if id == &self.id_prev {
            Some(TrayAction::Prev)
        } else if id == &self.id_forward {
            Some(TrayAction::Forward)
        } else if id == &self.id_fav {
            Some(TrayAction::Favorite)
        } else if id == &self.id_toggle_icons {
            Some(TrayAction::ToggleDesktopIcons)
        } else if id == &self.id_pause {
            Some(TrayAction::TogglePause)
        } else if id == &self.id_quit {
            Some(TrayAction::Quit)
        } else {
            None
        }
    }
}

fn load_tray_icon() -> Icon {
    const ICO_BYTES: &[u8] = include_bytes!("../../assets/app.ico");
    if let Ok(img) = image::load_from_memory(ICO_BYTES) {
        let rgba = img.resize_exact(32, 32, image::imageops::FilterType::Lanczos3).to_rgba8();
        if let Ok(icon) = Icon::from_rgba(rgba.into_raw(), 32, 32) {
            return icon;
        }
    }
    // Fallback solid blue square
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for _ in 0..(16 * 16) {
        pixels.extend_from_slice(&[24, 92, 198, 255]);
    }
    Icon::from_rgba(pixels, 16, 16).expect("fallback tray icon")
}
