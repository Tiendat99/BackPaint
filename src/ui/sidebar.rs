use crate::config::{APP_NAME, APP_VERSION};
use crate::ui::app::{NavPage, BackPaintApp};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render(app: &BackPaintApp, cx: &mut Context<BackPaintApp>) -> impl IntoElement {
    let mut nav_items: Vec<(NavPage, &'static str, IconName)> = vec![
        (NavPage::Home, "Trang chủ", IconName::Image),
        (NavPage::Explore, "Khám phá", IconName::Compass),
        (NavPage::Library, "Bộ sưu tập", IconName::Images),
    ];

    // Only surface multi-monitor tab when the user actually has more than 1 monitor.
    if app.monitors.len() > 1 {
        nav_items.push((NavPage::Monitors, "Màn hình", IconName::Monitor));
    }

    nav_items.push((NavPage::Settings, "Cài đặt", IconName::Settings));

    let is_paused = app.active_pause_reason();
    let settings_active = matches!(app.page, NavPage::Settings | NavPage::Advanced);

    v_flex()
        .w(px(216.))
        .h_full()
        .flex_shrink_0()
        .bg(cx.theme().sidebar)
        .border_r_1()
        .border_color(cx.theme().sidebar_border)
        .p_3()
        .gap_3()
        .child(
            h_flex()
                .items_center()
                .gap_2p5()
                .px_2()
                .py_2p5()
                .child(
                    div()
                        .w(px(28.))
                        .h(px(28.))
                        .rounded(px(8.))
                        .bg(cx.theme().primary)
                        .text_color(cx.theme().primary_foreground)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(IconName::Sparkles),
                )
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().foreground)
                                .child(APP_NAME),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("v{APP_VERSION}")),
                        ),
                ),
        )
        .child(
            v_flex()
                .gap_1()
                .flex_1()
                .children(nav_items.into_iter().map(|(target, label, icon)| {
                    let active =
                        app.page == target || (target == NavPage::Settings && settings_active);
                    div()
                        .id(SharedString::from(format!("nav_{label}")))
                        .cursor_pointer()
                        .rounded(px(8.))
                        .px_3()
                        .py_2()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .text_sm()
                        .when(active, |el| {
                            el.bg(cx.theme().sidebar_accent)
                                .text_color(cx.theme().sidebar_accent_foreground)
                                .font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(!active, |el| {
                            el.text_color(cx.theme().muted_foreground)
                                .hover(|s| {
                                    s.bg(cx.theme().list_hover)
                                        .text_color(cx.theme().foreground)
                                })
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.navigate(target, cx);
                        }))
                        .child(icon)
                        .child(label)
                })),
        )
        .child(
            v_flex()
                .gap_2()
                .pt_3()
                .border_t_1()
                .border_color(cx.theme().sidebar_border)
                .when_some(app.available_update.clone(), |el, upd| {
                    el.child(
                        Button::new("sidebar_update_available")
                            .outline()
                            .small()
                            .w_full()
                            .icon(IconName::ArrowRight)
                            .label(format!("Bản mới v{}", upd.version))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.navigate(NavPage::Settings, cx);
                            })),
                    )
                })
                .child(
                    div()
                        .px_2p5()
                        .py_1()
                        .rounded(px(6.))
                        .bg(cx.theme().muted)
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(if app.busy {
                            "Đang đổi hình nền..."
                        } else if is_paused {
                            "Đang tạm dừng"
                        } else {
                            "Sẵn sàng"
                        }),
                )
                .child(
                    Button::new("sidebar_next")
                        .primary()
                        .w_full()
                        .icon(IconName::Zap)
                        .label(if app.busy { "Đang đổi..." } else { "Đổi ngay" })
                        .disabled(app.busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.trigger_next(true, cx);
                        })),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(
                            Button::new("btn_toggle_pause")
                                .outline()
                                .small()
                                .flex_1()
                                .icon(if app.manual_paused {
                                    IconName::Play
                                } else {
                                    IconName::Pause
                                })
                                .label(if app.manual_paused {
                                    "Tiếp tục"
                                } else {
                                    "Tạm dừng"
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.manual_paused = !this.manual_paused;
                                    this.status_message = if this.manual_paused {
                                        "Đã tạm dừng tự động đổi.".to_string()
                                    } else {
                                        "Đã tiếp tục tự động đổi.".to_string()
                                    };
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("btn_theme_toggle")
                                .outline()
                                .small()
                                .icon(if app.dark_mode {
                                    IconName::Sun
                                } else {
                                    IconName::Moon
                                })
                                .tooltip("Đổi giao diện Sáng / Tối")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_theme(cx);
                                })),
                        ),
                ),
        )
}
