use crate::config::{APP_VERSION, WallpaperSource};
use crate::ui::app::{NavPage, BackPaintApp};
use crate::ui::components::{badge, card, page_header, section_title};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const INTERVALS: [(i32, &str); 6] = [
    (0, "Khi mở máy"),
    (30, "30 phút"),
    (60, "1 giờ"),
    (180, "3 giờ"),
    (360, "6 giờ"),
    (1440, "Mỗi ngày"),
];

const FITS: [&str; 5] = ["Fill", "Fit", "Stretch", "Center", "Tile"];

pub fn render(app: &mut BackPaintApp, cx: &mut Context<BackPaintApp>) -> impl IntoElement {
    let blur_val = app.cfg.effects.blur_radius;
    let dim_pct = (app.cfg.effects.dim_amount * 100.0).round();
    let vig_pct = (app.cfg.effects.vignette_strength * 100.0).round();

    v_flex()
        .size_full()
        .gap_4()
        .overflow_y_scrollbar()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(page_header(
                    "Cài đặt",
                    "Tùy chỉnh đơn giản cách BackPaint chọn và hiển thị hình nền",
                    cx,
                ))
                .child(
                    Button::new("settings_save")
                        .primary()
                        .icon(IconName::Check)
                        .label("Lưu thay đổi")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_config(cx);
                        })),
                ),
        )
        // Basic source & personal folder
        .child(
            card(cx)
                .child(section_title("Hình nền & Thư mục ảnh", cx))
                .child(
                    h_flex()
                        .gap_3()
                        .items_end()
                        .child(
                            div().flex_1().child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("Thư mục ảnh của tôi"),
                                    )
                                    .child(Input::new(&app.local_folder_input)),
                            ),
                        )
                        .child(
                            Button::new("browse_local")
                                .outline()
                                .icon(IconName::FolderOpen)
                                .label("Chọn thư mục")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                        let s = folder.to_string_lossy().to_string();
                                        this.cfg.local_folder = s.clone();
                                        this.local_folder_input.update(cx, |st, cx| {
                                            st.set_value(s, window, cx);
                                        });
                                        cx.notify();
                                    }
                                })),
                        ),
                )
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Chủ đề yêu thích (cách nhau bằng dấu phẩy)"),
                        )
                        .child(Input::new(&app.topics_input)),
                )
                .child(
                    h_flex()
                        .gap_4()
                        .flex_wrap()
                        .child(
                            Switch::new("sw_local_random")
                                .checked(app.cfg.local_random)
                                .label("Chọn ngẫu nhiên")
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.local_random = v;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_local_rec")
                                .checked(app.cfg.local_recursive)
                                .label("Quét cả thư mục con")
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.local_recursive = v;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_fallback")
                                .checked(app.cfg.fallback_to_local)
                                .label("Dùng ảnh trên máy khi mất mạng")
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.fallback_to_local = v;
                                    cx.notify();
                                })),
                        ),
                ),
        )
        // Display & personalisation
        .child(
            card(cx)
                .child(section_title("Hiển thị", cx))
                .child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .items_center()
                        .children(FITS.into_iter().map(|fit| {
                            let active = app.cfg.fit_style == fit;
                            let btn = Button::new(SharedString::from(format!("fit_{fit}")))
                                .small()
                                .label(WallpaperSource::fit_style_label(fit));
                            let btn = if active { btn.primary() } else { btn.outline() };
                            btn.on_click(cx.listener(move |this, _, _, cx| {
                                this.cfg.fit_style = fit.to_string();
                                cx.notify();
                            }))
                        })),
                )
                .child(
                    h_flex()
                        .gap_4()
                        .flex_wrap()
                        .child(
                            Switch::new("sw_lock")
                                .checked(app.cfg.set_lock_screen)
                                .label("Áp dụng cho màn hình khóa")
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.set_lock_screen = v;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_accent")
                                .checked(app.cfg.sync_accent_color)
                                .label("Đồng bộ màu nhấn Windows")
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.sync_accent_color = v;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_auto_theme")
                                .checked(app.cfg.auto_theme_from_image)
                                .label("Tự đổi giao diện Sáng / Tối theo ảnh")
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.auto_theme_from_image = v;
                                    cx.notify();
                                })),
                        ),
                ),
        )
        // Auto-change & pause
        .child(
            card(cx)
                .child(section_title("Tự động đổi hình nền", cx))
                .child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .children(INTERVALS.into_iter().map(|(mins, label)| {
                            let active = app.cfg.interval_minutes == mins;
                            let btn = Button::new(SharedString::from(format!("iv_{mins}")))
                                .small()
                                .label(label);
                            let btn = if active { btn.primary() } else { btn.outline() };
                            btn.on_click(cx.listener(move |this, _, _, cx| {
                                this.cfg.interval_minutes = mins;
                                this.cfg.internal_interval_minutes = mins.max(0) as u32;
                                cx.notify();
                            }))
                        })),
                )
                .child(
                    h_flex()
                        .gap_4()
                        .flex_wrap()
                        .child(
                            Switch::new("sw_pause_bat")
                                .checked(app.cfg.pause_on_battery_low)
                                .label("Tạm dừng khi pin yếu")
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.pause_on_battery_low = v;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_pause_fs")
                                .checked(app.cfg.pause_on_fullscreen)
                                .label("Tạm dừng khi chơi game / xem toàn màn hình")
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.pause_on_fullscreen = v;
                                    cx.notify();
                                })),
                        ),
                ),
        )
        // Effects
        .child(
            card(cx)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(section_title("Hiệu ứng ảnh nhẹ", cx))
                        .child(
                            Switch::new("sw_fx")
                                .checked(app.cfg.effects.enabled)
                                .label("Bật hiệu ứng")
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.effects.enabled = v;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .gap_5()
                        .child(slider_row(format!("Làm mờ: {blur_val:.1}"), Slider::new(&app.blur_slider), cx))
                        .child(slider_row(format!("Làm tối: {dim_pct:.0}%"), Slider::new(&app.dim_slider), cx))
                        .child(slider_row(format!("Tối viền góc: {vig_pct:.0}%"), Slider::new(&app.vignette_slider), cx)),
                ),
        )
        // Self-update card
        .child({
            let avail = app.available_update.clone();
            let checking = app.update_checking;
            let installing = app.update_installing;
            let status_text = app
                .update_status
                .clone()
                .unwrap_or_else(|| format!("Phiên bản hiện tại: v{APP_VERSION}"));
            card(cx).child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(section_title("Cập nhật ứng dụng", cx))
                                    .child(badge(format!("v{APP_VERSION}"), cx)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if avail.is_some() {
                                        cx.theme().primary
                                    } else {
                                        cx.theme().muted_foreground
                                    })
                                    .child(status_text),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .flex_wrap()
                            .when_some(avail, |el, info| {
                                let size_str = crate::updater::format_bytes(info.asset_size);
                                el.child(
                                    Button::new("btn_update_notes")
                                        .outline()
                                        .small()
                                        .label("Ghi chú")
                                        .on_click(cx.listener(|this, _, _, _| {
                                            this.open_releases_page();
                                        })),
                                )
                                .child(
                                    Button::new("btn_update_install")
                                        .primary()
                                        .small()
                                        .label(if installing {
                                            "Đang cập nhật...".to_string()
                                        } else {
                                            format!("Cập nhật v{} ({size_str})", info.version)
                                        })
                                        .disabled(installing || checking)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.install_update(cx);
                                        })),
                                )
                            })
                            .child(
                                Button::new("btn_check_update")
                                    .outline()
                                    .small()
                                    .label(if checking {
                                        "Đang kiểm tra..."
                                    } else {
                                        "Kiểm tra cập nhật"
                                    })
                                    .disabled(checking || installing)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.check_for_updates(cx);
                                    })),
                            ),
                    ),
            )
        })
        // Link to hidden Advanced menu
        .child(
            div()
                .id("open_advanced_card")
                .cursor_pointer()
                .p_4()
                .rounded(px(12.))
                .bg(cx.theme().group_box)
                .border_1()
                .border_color(cx.theme().border)
                .hover(|s| s.border_color(cx.theme().primary))
                .flex()
                .items_center()
                .justify_between()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.navigate(NavPage::Advanced, cx);
                }))
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(section_title("Tùy chọn nâng cao", cx))
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Phím tắt, menu chuột phải, tự khởi động, khóa truy cập riêng & nhật ký"),
                        ),
                )
                .child(IconName::ArrowRight),
        )
}

fn slider_row(label: impl Into<SharedString>, slider: impl IntoElement, cx: &App) -> impl IntoElement {
    v_flex()
        .flex_1()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(slider)
}
