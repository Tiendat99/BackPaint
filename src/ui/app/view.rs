use super::state::NavPage;
use super::BackPaintApp;
use crate::config::{APP_DISPLAY_NAME, APP_VERSION, WallpaperSource};
use crate::i18n::source_display_name;
use crate::ui::components::{
    RADIUS_BADGE, RADIUS_LOGO, brand_amber_soft, brand_app_bg, brand_border, brand_card_bg,
    brand_sidebar_bg, ensure_brand_logo_path,
};
use crate::ui::{sidebar, views};
use gpui_kit::component::TitleBar;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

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
