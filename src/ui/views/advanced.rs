use crate::config::{APP_NAME, APP_VERSION};
use crate::os::integration;
use crate::ui::app::{NavPage, BackPaintApp};
use crate::ui::components::{badge, card, page_header, section_title};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render(app: &mut BackPaintApp, cx: &mut Context<BackPaintApp>) -> impl IntoElement {
    let snap = app.integration.clone();

    v_flex()
        .size_full()
        .gap_4()
        .overflow_y_scrollbar()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(
                            Button::new("adv_back")
                                .outline()
                                .small()
                                .icon(IconName::ArrowLeft)
                                .label("Cài đặt")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.navigate(NavPage::Settings, cx);
                                })),
                        )
                        .child(page_header(
                            "Tùy chọn nâng cao",
                            "Các thiết lập bổ sung dành cho người dùng chuyên sâu",
                            cx,
                        )),
                )
                .child(
                    Button::new("adv_save")
                        .primary()
                        .icon(IconName::Check)
                        .label("Lưu")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_config(cx);
                        })),
                ),
        )
        // Windows shortcuts & startup
        .child(
            card(cx)
                .child(section_title("Tích hợp Windows", cx))
                .child(
                    h_flex()
                        .gap_3()
                        .items_end()
                        .child(
                            div()
                                .flex_1()
                                .child(field_row("Nhãn menu chuột phải màn hình nền", Input::new(&app.menu_label_input), cx)),
                        )
                        .child(badge(
                            if snap.menu_matches {
                                "Đã bật"
                            } else if snap.menu_exists {
                                "Cần cập nhật"
                            } else {
                                "Chưa bật"
                            },
                            cx,
                        ))
                        .child(
                            Button::new("btn_menu_toggle")
                                .outline()
                                .small()
                                .label(if snap.menu_matches { "Gỡ" } else { "Bật / Cập nhật" })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.sync_inputs_to_cfg(cx);
                                    if this.integration.menu_matches {
                                        let _ = integration::remove_menu_hkcu();
                                        this.status_message = "Đã gỡ khỏi menu chuột phải.".to_string();
                                    } else {
                                        let _ = this.cfg.save();
                                        match integration::install_menu_hkcu(&this.cfg.menu_label) {
                                            Ok(()) => {
                                                this.status_is_error = false;
                                                this.status_message = "Đã thêm vào menu chuột phải.".to_string();
                                            }
                                            Err(_) => {
                                                this.status_is_error = true;
                                                this.status_message = "Không thể cập nhật menu chuột phải.".to_string();
                                            }
                                        }
                                    }
                                    this.spawn_integration_refresh();
                                    cx.notify();
                                })),
                        ),
                )
                .when(snap.legacy_menu_exists, |el| {
                    let details = if snap.legacy_items_summary.is_empty() {
                        "Phát hiện mục menu/tác vụ lịch cũ cần dọn dẹp".to_string()
                    } else {
                        format!(
                            "Phát hiện mục cũ cần dọn: {}",
                            snap.legacy_items_summary.join(", ")
                        )
                    };
                    el.child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(cx.theme().warning)
                                    .child(details),
                            )
                            .child(
                                Button::new("btn_clean_old_menu")
                                    .outline()
                                    .small()
                                    .label("Dọn dẹp")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let report = integration::cleanup_legacy_non_elevated();
                                        if report.has_remaining() {
                                            match integration::cleanup_legacy_elevated() {
                                                Ok(m) => {
                                                    this.status_is_error = false;
                                                    this.status_message = m;
                                                }
                                                Err(_) => {
                                                    this.status_is_error = true;
                                                    this.status_message =
                                                        "Đã hủy hoặc chưa dọn được mục cũ."
                                                            .to_string();
                                                }
                                            }
                                        } else {
                                            this.status_is_error = false;
                                            this.status_message = if report.removed_any() {
                                                "Đã dọn dẹp sạch các mục menu và tác vụ lịch cũ."
                                                    .to_string()
                                            } else {
                                                "Không còn mục cũ nào cần dọn dẹp.".to_string()
                                            };
                                        }
                                        this.spawn_integration_refresh();
                                        cx.notify();
                                    })),
                            ),
                    )
                })
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .pt_2()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(div().text_sm().child("Tự chạy khi mở máy"))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if snap.task_matches {
                                            if snap.task_disallow_battery {
                                                "Đang bật (cần cập nhật để chạy khi dùng pin)"
                                            } else {
                                                "Đang bật"
                                            }
                                        } else if snap.task_exists {
                                            "Đang dùng cấu hình cũ — bấm cập nhật để đồng bộ"
                                        } else {
                                            "Đang tắt"
                                        }),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("btn_task_save")
                                        .outline()
                                        .small()
                                        .label(if snap.task_matches { "Cập nhật" } else { "Bật" })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let _ = this.cfg.save();
                                            match integration::install_or_update_task(
                                                this.cfg.interval_minutes,
                                                this.cfg.logon_delay_seconds,
                                            ) {
                                                Ok(_) => {
                                                    this.status_is_error = false;
                                                    this.status_message = "Đã bật tự chạy cùng Windows.".to_string();
                                                }
                                                Err(_) => {
                                                    this.status_is_error = true;
                                                    this.status_message = "Không thể cập nhật tác vụ khởi động.".to_string();
                                                }
                                            }
                                            this.spawn_integration_refresh();
                                            cx.notify();
                                        })),
                                )
                                .when(snap.task_exists, |el| {
                                    el.child(
                                        Button::new("btn_task_del")
                                            .outline()
                                            .small()
                                            .label("Tắt")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                match integration::delete_task() {
                                                    Ok(_) => {
                                                        this.status_is_error = false;
                                                        this.status_message = "Đã tắt tự chạy cùng Windows.".to_string();
                                                    }
                                                    Err(_) => {
                                                        this.status_is_error = true;
                                                        this.status_message = "Không thể tắt tác vụ khởi động.".to_string();
                                                    }
                                                }
                                                this.spawn_integration_refresh();
                                                cx.notify();
                                            })),
                                    )
                                }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_4()
                        .flex_wrap()
                        .child(
                            Switch::new("sw_close_tray")
                                .checked(app.cfg.close_to_tray)
                                .label("Thu gọn xuống khay hệ thống khi đóng cửa sổ")
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.close_to_tray = v;
                                    let _ = this.cfg.save();
                                    cx.notify();
                                })),
                        ),
                ),
        )
        // Hotkeys & custom resolution
        .child(
            card(cx)
                .child(section_title("Phím tắt & Kích thước tải về", cx))
                .child(
                    h_flex()
                        .gap_3()
                        .child(div().flex_1().child(field_row("Đổi ảnh tiếp theo", Input::new(&app.hotkey_next_input), cx)))
                        .child(div().flex_1().child(field_row("Quay lại ảnh trước", Input::new(&app.hotkey_prev_input), cx)))
                        .child(div().flex_1().child(field_row("Kích thước tải về", Input::new(&app.resolution_input), cx))),
                ),
        )
        // Optional access keys
        .child(
            card(cx)
                .child(section_title("Khóa truy cập riêng (không bắt buộc)", cx))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Chỉ cần nhập nếu bạn muốn dùng tài khoản riêng cho nguồn ảnh tương ứng."),
                )
                .child(
                    h_flex()
                        .gap_3()
                        .child(div().flex_1().child(field_row("Wallhaven", Input::new(&app.wallhaven_key_input), cx)))
                        .child(div().flex_1().child(field_row("NASA", Input::new(&app.nasa_key_input), cx)))
                        .child(div().flex_1().child(field_row("Unsplash", Input::new(&app.unsplash_key_input), cx))),
                ),
        )
        // Post-change script
        .child(
            card(cx)
                .child(section_title("Tệp lệnh chạy sau khi đổi hình nền", cx))
                .child(
                    h_flex()
                        .gap_3()
                        .items_end()
                        .child(div().flex_1().child(Input::new(&app.hook_script_input)))
                        .child(
                            Button::new("browse_hook")
                                .outline()
                                .small()
                                .label("Chọn tệp...")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    if let Some(file) = rfd::FileDialog::new()
                                        .add_filter("Tệp lệnh", &["ps1", "bat", "cmd", "exe"])
                                        .pick_file()
                                    {
                                        let s = file.to_string_lossy().to_string();
                                        this.cfg.post_change_script = s.clone();
                                        this.hook_script_input.update(cx, |st, cx| {
                                            st.set_value(s, window, cx);
                                        });
                                        cx.notify();
                                    }
                                })),
                        ),
                ),
        )
        // Diagnostics, Reset & About
        .child(
            card(cx)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(section_title(format!("Giới thiệu {APP_NAME}"), cx))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("Phiên bản {APP_VERSION} · Trình quản lý hình nền nhẹ & nhanh")),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("adv_open_log")
                                        .outline()
                                        .small()
                                        .icon(IconName::FileText)
                                        .label("Xem nhật ký")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.open_log_file(cx);
                                        })),
                                )
                                .child(
                                    Button::new("adv_reset")
                                        .outline()
                                        .small()
                                        .label("Khôi phục mặc định")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.reset_defaults(window, cx);
                                        })),
                                ),
                        ),
                ),
        )
}

fn field_row(label: impl Into<SharedString>, input: impl IntoElement, cx: &App) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(input)
}
