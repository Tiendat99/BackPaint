pub mod app;
pub mod components;
pub mod reminder_window;
pub mod sidebar;
pub mod views;

pub use app::BackPaintApp;

use gpui_kit::component::TitleBar;
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::*;
use std::sync::Arc;

pub fn apply_theme_mode(dark: bool, cx: &mut App) {
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);
}

fn load_window_icon() -> Option<Arc<image::RgbaImage>> {
    const LOGO_PNG: &[u8] = include_bytes!("../../assets/logo_128.png");
    image::load_from_memory(LOGO_PNG)
        .ok()
        .map(|im| Arc::new(im.to_rgba8()))
}

pub fn run_app() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            let mut titlebar = TitleBar::title_bar_options();
            titlebar.title = Some(crate::config::APP_DISPLAY_NAME.into());
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1100.), px(700.)),
                    cx,
                ))),
                window_min_size: Some(size(px(860.), px(560.))),
                window_decorations: Some(WindowDecorations::Client),
                app_id: Some(crate::config::APP_NAME.to_string()),
                icon: load_window_icon(),
                titlebar: Some(titlebar),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                window.set_window_title(crate::config::APP_DISPLAY_NAME);
                cx.new(|cx| BackPaintApp::new(window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
