use crate::config::{APP_DISPLAY_NAME, APP_VERSION};
use crate::i18n::Strings;
use crate::ui::app::{BackPaintApp, NavPage};
use crate::ui::components::{
    brand_amber, brand_amber_hover, brand_amber_soft, brand_border, brand_dark_text,
    brand_sidebar_bg, ensure_brand_logo_path,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render(app: &BackPaintApp, cx: &mut Context<BackPaintApp>) -> impl IntoElement {
    let s = Strings::get(app.cfg.lang());
    let dark = app.dark_mode;
    let logo_path = ensure_brand_logo_path();

    let mut nav_items: Vec<(NavPage, &'static str, IconName)> = vec![
        (NavPage::Home, s.nav_home, IconName::Image),
        (NavPage::Explore, s.nav_explore, IconName::Compass),
        (NavPage::Library, s.nav_library, IconName::Images),
    ];

    if app.monitors.len() > 1 {
        nav_items.push((NavPage::Monitors, s.nav_monitors, IconName::Monitor));
    }

    nav_items.push((NavPage::Settings, s.nav_settings, IconName::Settings));

    let is_paused = app.active_pause_reason();
    let settings_active = matches!(app.page, NavPage::Settings | NavPage::Advanced);

    v_flex()
        .w(px(224.))
        .h_full()
        .flex_shrink_0()
        .bg(brand_sidebar_bg(dark))
        .border_r_1()
        .border_color(brand_border(dark))
        .p_3()
        .gap_3()
        .child(
            h_flex()
                .items_center()
                .gap_2p5()
                .px_2()
                .py_2()
                .child(
                    div()
                        .w(px(36.))
                        .h(px(36.))
                        .rounded(px(9.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(rgba(0xf59e0b66))
                        .child(img(logo_path).size_full().object_fit(ObjectFit::Cover)),
                )
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(cx.theme().foreground)
                                .child(APP_DISPLAY_NAME),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if dark { rgb(0xfbbf24) } else { rgb(0xb45309) })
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
                        .id(SharedString::from(format!("nav_{target:?}")))
                        .cursor_pointer()
                        .rounded(px(8.))
                        .px_3()
                        .py_2()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .text_sm()
                        .when(active, |el| {
                            el.bg(brand_amber_soft(dark))
                                .border_1()
                                .border_color(rgba(0xf59e0b55))
                                .text_color(if dark {
                                    rgb(0xfbbf24)
                                } else {
                                    rgb(0xb45309)
                                })
                                .font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(!active, |el| {
                            el.text_color(cx.theme().muted_foreground)
                                .hover(|st| {
                                    st.bg(brand_amber_soft(dark))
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
                .border_color(brand_border(dark))
                .when_some(app.available_update.clone(), |el, upd| {
                    el.child(
                        Button::new("sidebar_update_available")
                            .outline()
                            .small()
                            .w_full()
                            .icon(IconName::ArrowRight)
                            .label(format!("{}{}", s.update_badge_prefix, upd.version))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.navigate(NavPage::Settings, cx);
                            })),
                    )
                })
                .child(
                    h_flex()
                        .px_2p5()
                        .py_1()
                        .rounded(px(6.))
                        .bg(if dark {
                            rgba(0x0f172a88)
                        } else {
                            rgba(0xe2e8f088)
                        })
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(7.))
                                .h(px(7.))
                                .rounded(px(4.))
                                .bg(if app.busy {
                                    brand_amber()
                                } else if is_paused {
                                    rgb(0x94a3b8).into()
                                } else {
                                    rgb(0x34d399).into()
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(if app.busy {
                                    s.status_changing
                                } else if is_paused {
                                    s.status_paused
                                } else {
                                    s.status_ready
                                }),
                        ),
                )
                .child(
                    div()
                        .id("sidebar_next")
                        .cursor_pointer()
                        .w_full()
                        .py_2()
                        .px_3()
                        .rounded(px(8.))
                        .bg(if app.busy {
                            rgb(0xb45309).into()
                        } else {
                            brand_amber()
                        })
                        .hover(|st| st.bg(brand_amber_hover()))
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(brand_dark_text())
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.trigger_next(true, cx);
                        }))
                        .child(IconName::Zap)
                        .child(if app.busy {
                            s.loading
                        } else {
                            s.change_now
                        }),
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
                                    s.resume
                                } else {
                                    s.pause
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_pause(cx);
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
                                .tooltip(s.theme_tooltip)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_theme(cx);
                                })),
                        ),
                ),
        )
}
