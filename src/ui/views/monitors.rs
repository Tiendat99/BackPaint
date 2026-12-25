use crate::config::WallpaperSource;
use crate::i18n::{Strings, fit_label, source_display_name};
use crate::ui::app::BackPaintApp;
use crate::ui::components::{
    badge, brand_amber, brand_amber_soft, brand_app_bg, brand_border, card, page_header,
    section_title,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const FITS: [&str; 5] = ["Fill", "Fit", "Stretch", "Center", "Tile"];

pub fn render(app: &mut BackPaintApp, cx: &mut Context<BackPaintApp>) -> impl IntoElement {
    let lang = app.cfg.lang();
    let s = Strings::get(lang);
    let dark = app.dark_mode;
    let cur_mode = app.cfg.monitor_mode.clone();
    let monitors = app.monitors.clone();

    let modes: [(&str, &str, &str); 3] = [
        ("Same", s.mode_same, s.mode_same_desc),
        ("PerMonitor", s.mode_per_mon, s.mode_per_mon_desc),
        ("Span", s.mode_span, s.mode_span_desc),
    ];

    v_flex()
        .size_full()
        .gap_4()
        .overflow_y_scrollbar()
        .child(page_header(s.nav_monitors, s.monitors_subtitle, cx))
        .child(
            card(dark)
                .child(section_title(s.monitor_layout, cx))
                .child(
                    h_flex()
                        .gap_2p5()
                        .flex_wrap()
                        .children(modes.into_iter().map(|(key, label, desc)| {
                            let active = cur_mode == key;
                            v_flex()
                                .id(SharedString::from(format!("mm_{key}")))
                                .cursor_pointer()
                                .flex_1()
                                .min_w(px(195.))
                                .p_3p5()
                                .gap_1()
                                .rounded(px(10.))
                                .border_1()
                                .border_color(if active {
                                    brand_amber()
                                } else {
                                    brand_border(dark)
                                })
                                .bg(if active {
                                    brand_amber_soft(dark)
                                } else {
                                    brand_app_bg(dark)
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.cfg.monitor_mode = key.to_string();
                                    let _ = this.cfg.save();
                                    this.status_message = label.to_string();
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(desc),
                                )
                        })),
                ),
        )
        .child(
            card(dark)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(section_title(
                            format!("{} ({})", s.connected_monitors, monitors.len()),
                            cx,
                        ))
                        .child(
                            Button::new("mon_refresh")
                                .outline()
                                .small()
                                .icon(IconName::Monitor)
                                .label(s.refresh)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.monitors = crate::os::desktop::list_monitors();
                                    cx.notify();
                                })),
                        ),
                )
                .child(v_flex().gap_2p5().children(monitors.into_iter().map(|mon| {
                    let mid = mon.id.clone();
                    let cur_fit = app
                        .cfg
                        .per_monitor_fit
                        .get(&mid)
                        .cloned()
                        .unwrap_or_else(|| app.cfg.fit_style.clone());
                    let cur_src = app
                        .cfg
                        .per_monitor_sources
                        .get(&mid)
                        .copied()
                        .unwrap_or(app.cfg.source);

                    v_flex()
                        .p_3()
                        .gap_2()
                        .rounded(px(10.))
                        .bg(brand_app_bg(dark))
                        .border_1()
                        .border_color(brand_border(dark))
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(IconName::Monitor)
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(mon.label(s.primary_monitor)),
                                        ),
                                )
                                .when(mon.is_primary, |el| el.child(badge(s.primary_monitor, dark))),
                        )
                        .when(cur_mode == "PerMonitor", |el| {
                            let mid_fit = mid.clone();
                            let mid_src = mid.clone();
                            el.child(
                                h_flex()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(s.display_label),
                                    )
                                    .children(FITS.into_iter().map(|fit| {
                                        let m_id = mid_fit.clone();
                                        let btn = Button::new(SharedString::from(format!(
                                            "mfit_{}_{fit}",
                                            mon.index
                                        )))
                                        .small()
                                        .label(fit_label(fit, lang));
                                        let btn = if cur_fit == fit {
                                            btn.primary()
                                        } else {
                                            btn.outline()
                                        };
                                        btn.on_click(cx.listener(move |this, _, _, cx| {
                                            this.cfg
                                                .per_monitor_fit
                                                .insert(m_id.clone(), fit.to_string());
                                            let _ = this.cfg.save();
                                            cx.notify();
                                        }))
                                    })),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(s.source_label),
                                    )
                                    .children(WallpaperSource::all().iter().copied().map(|src| {
                                        let m_id = mid_src.clone();
                                        let btn = Button::new(SharedString::from(format!(
                                            "msrc_{}_{}",
                                            mon.index,
                                            src.as_i32()
                                        )))
                                        .small()
                                        .label(source_display_name(src, lang));
                                        let btn = if cur_src == src.as_i32() {
                                            btn.primary()
                                        } else {
                                            btn.outline()
                                        };
                                        btn.on_click(cx.listener(move |this, _, _, cx| {
                                            this.cfg
                                                .per_monitor_sources
                                                .insert(m_id.clone(), src.as_i32());
                                            let _ = this.cfg.save();
                                            cx.notify();
                                        }))
                                    })),
                            )
                        })
                }))),
        )
}
