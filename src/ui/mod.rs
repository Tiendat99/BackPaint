pub mod app;
pub mod components;
pub mod sidebar;
pub mod views;

pub use app::BackPaintApp;

use crate::config::APP_DISPLAY_NAME;
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::*;

pub fn apply_theme_mode(dark: bool, cx: &mut App) {
    let mode = if dark { ThemeMode::Dark } else { ThemeMode::Light };
    Theme::change(mode, None, cx);
}

pub fn run_app() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1140.), px(730.)),
                    cx,
                ))),
                window_min_size: Some(size(px(880.), px(580.))),
                titlebar: Some(TitlebarOptions {
                    title: Some(APP_DISPLAY_NAME.into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| BackPaintApp::new(window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
