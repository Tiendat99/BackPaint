use crate::i18n::{Lang, Strings};
use crate::os::reminder_overlay::ReminderPopup;
use crate::ui::components::{
    RADIUS_CONTROL, RADIUS_OVERLAY, RADIUS_STICKER, brand_amber, brand_app_bg, brand_border,
    brand_card_bg,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use std::time::Duration;

const POPUP_WIDTH: f32 = 348.0;
const POPUP_HEIGHT: f32 = 124.0;
const SCREEN_MARGIN: f32 = 18.0;
const TASKBAR_RESERVE: f32 = 52.0;

pub struct ReminderOverlayWindow {
    popup: ReminderPopup,
    lang: Lang,
}

impl ReminderOverlayWindow {
    pub fn new(popup: ReminderPopup, lang: Lang, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let secs = popup.duration_secs.max(3);
        let handle = window.window_handle();
        cx.spawn(async move |_, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(secs))
                .await;
            cx.update(|cx| {
                let _ = handle.update(cx, |_, window, _| {
                    window.remove_window();
                });
            });
        })
        .detach();

        Self { popup, lang }
    }
}

impl Render for ReminderOverlayWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = Strings::get(self.lang);
        let gif_path = self.popup.gif_path.clone();
        let message = self.popup.message;

        div()
            .id("reminder_overlay_root")
            .size_full()
            .bg(brand_card_bg(true))
            .border_1()
            .border_color(brand_border(true))
            .rounded(px(RADIUS_OVERLAY))
            .overflow_hidden()
            .cursor_pointer()
            .on_click(cx.listener(|_, _, window, _| {
                window.remove_window();
            }))
            .child(
                h_flex()
                    .size_full()
                    .items_center()
                    .child(
                        div()
                            .w(px(4.))
                            .h_full()
                            .flex_shrink_0()
                            .bg(brand_amber()),
                    )
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .px_3()
                            .py_2p5()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .w(px(68.))
                                    .h(px(68.))
                                    .flex_shrink_0()
                                    .rounded(px(RADIUS_STICKER))
                                    .overflow_hidden()
                                    .bg(brand_app_bg(true))
                                    .child(img(gif_path).size_full().object_fit(ObjectFit::Cover)),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(brand_amber())
                                                    .truncate()
                                                    .child(s.reminder_badge),
                                            )
                                            .child(
                                                div()
                                                    .id("reminder_close_btn")
                                                    .flex_shrink_0()
                                                    .px_1()
                                                    .py_0p5()
                                                    .rounded(px(RADIUS_CONTROL))
                                                    .text_color(rgb(0x94a3b8))
                                                    .hover(|st| {
                                                        st.bg(rgba(0xffffff18))
                                                            .text_color(rgb(0xf8fafc))
                                                    })
                                                    .on_click(cx.listener(|_, _, window, cx| {
                                                        cx.stop_propagation();
                                                        window.remove_window();
                                                    }))
                                                    .child(IconName::Close),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .line_height(px(16.))
                                            .max_h(px(48.))
                                            .overflow_hidden()
                                            .text_color(rgb(0xf1f5f9))
                                            .child(message),
                                    )
                                    .child(
                                        div()
                                            .id("reminder_dismiss_text")
                                            .self_start()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0x94a3b8))
                                            .hover(|st| st.text_color(brand_amber()))
                                            .on_click(cx.listener(|_, _, window, cx| {
                                                cx.stop_propagation();
                                                window.remove_window();
                                            }))
                                            .child(s.dismiss),
                                    ),
                            ),
                    ),
            )
    }
}

/// Computes bottom-right screen bounds for the overlay popup, avoiding the taskbar area.
fn popup_bounds(cx: &App) -> Bounds<Pixels> {
    let display = cx.primary_display();
    let (area, uses_visible) = match display {
        Some(d) => {
            let full = d.bounds();
            let vis = d.visible_bounds();
            let smaller = vis.size.height < full.size.height || vis.size.width < full.size.width;
            (if smaller { vis } else { full }, smaller)
        }
        None => (
            Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.))),
            false,
        ),
    };

    let bottom_pad = if uses_visible {
        SCREEN_MARGIN
    } else {
        TASKBAR_RESERVE
    };
    let x = area.origin.x + area.size.width - px(POPUP_WIDTH + SCREEN_MARGIN);
    let y = area.origin.y + area.size.height - px(POPUP_HEIGHT + bottom_pad);

    Bounds::new(point(x, y), size(px(POPUP_WIDTH), px(POPUP_HEIGHT)))
}

/// Opens a standalone bottom-right corner overlay window playing the animated GIF sticker.
/// Never steals focus, never shows in Alt-Tab or taskbar, and auto-dismisses cleanly.
pub fn open_reminder_overlay<T: 'static>(
    popup: ReminderPopup,
    lang: Lang,
    cx: &mut Context<T>,
    on_opened: impl FnOnce(&mut T, WindowHandle<ReminderOverlayWindow>, &mut Context<T>) + 'static,
) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(popup_bounds(cx))),
        titlebar: None,
        focus: false,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        ..Default::default()
    };

    let fallback_popup = popup.clone();
    let task = cx.open_window(options, move |window, cx| {
        cx.new(|cx| ReminderOverlayWindow::new(popup, lang, window, cx))
    });

    cx.spawn(async move |this, cx| match task.await {
        Ok(handle) => {
            let _ = this.update(cx, |app, cx| {
                on_opened(app, handle, cx);
            });
        }
        Err(e) => {
            crate::logger::warn(&format!("Failed to open reminder overlay window: {e}"));
            crate::os::reminder_overlay::show_native_reminder(&fallback_popup);
        }
    })
    .detach();
}
