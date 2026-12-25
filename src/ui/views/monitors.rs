use crate::config::WallpaperSource;
use crate::ui::app::WallcraftApp;
use crate::ui::components::{badge, card, page_header, section_title};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const MODES: [(&str, &str, &str); 3] = [
    ("Same", "Một ảnh chung", "Cùng một hình nền trên tất cả màn hình"),
    (
        "PerMonitor",
        "Mỗi màn hình một ảnh",
        "Tùy chỉnh nguồn ảnh riêng cho từng màn hình",
    ),
    (
        "Span",
        "Trải dài liền mạch",
        "Một bức ảnh rộng nối liền qua các màn hình",
    ),
];

const FITS: [&str; 5] = ["Fill", "Fit", "Stretch", "Center", "Tile"];

pub fn render(app: &mut WallcraftApp, cx: &mut Context<WallcraftApp>) -> impl IntoElement {
    let cur_mode = app.cfg.monitor_mode.clone();
    let monitors = app.monitors.clone();

    v_flex()
        .size_full()
        .gap_4()
        .overflow_y_scrollbar()
        .child(page_header(
            "Màn hình",
            "Chọn cách hiển thị hình nền trên các màn hình của bạn",
            cx,
        ))
        .child(
            card(cx)
                .child(section_title("Cách bố trí", cx))
                .child(
                    h_flex()
                        .gap_2p5()
                        .flex_wrap()
                        .children(MODES.into_iter().map(|(key, label, desc)| {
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
                                    cx.theme().primary
                                } else {
                                    cx.theme().border
                                })
                                .bg(if active {
                                    cx.theme().accent
                                } else {
                                    cx.theme().background
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.cfg.monitor_mode = key.to_string();
                                    let _ = this.cfg.save();
                                    this.status_message = format!("Đã chọn chế độ: {label}.");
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
            card(cx)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(section_title(
                            format!("Màn hình đang kết nối ({})", monitors.len()),
                            cx,
                        ))
                        .child(
                            Button::new("mon_refresh")
                                .outline()
                                .small()
                                .icon(IconName::Monitor)
                                .label("Cập nhật")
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
                        .bg(cx.theme().background)
                        .border_1()
                        .border_color(cx.theme().border)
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
                                                .child(mon.label()),
                                        ),
                                )
                                .when(mon.is_primary, |el| el.child(badge("Màn hình chính", cx))),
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
                                            .child("Hiển thị:"),
                                    )
                                    .children(FITS.into_iter().map(|fit| {
                                        let m_id = mid_fit.clone();
                                        let btn = Button::new(SharedString::from(format!(
                                            "mfit_{}_{fit}",
                                            mon.index
                                        )))
                                        .small()
                                        .label(WallpaperSource::fit_style_label(fit));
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
                                            .child("Nguồn ảnh:"),
                                    )
                                    .children(WallpaperSource::all().iter().copied().map(|s| {
                                        let m_id = mid_src.clone();
                                        let btn = Button::new(SharedString::from(format!(
                                            "msrc_{}_{}",
                                            mon.index,
                                            s.as_i32()
                                        )))
                                        .small()
                                        .label(s.display_name());
                                        let btn = if cur_src == s.as_i32() {
                                            btn.primary()
                                        } else {
                                            btn.outline()
                                        };
                                        btn.on_click(cx.listener(move |this, _, _, cx| {
                                            this.cfg
                                                .per_monitor_sources
                                                .insert(m_id.clone(), s.as_i32());
                                            let _ = this.cfg.save();
                                            cx.notify();
                                        }))
                                    })),
                            )
                        })
                }))),
        )
}
