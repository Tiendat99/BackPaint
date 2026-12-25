use crate::config::WallpaperSource;
use crate::ui::app::{WallcraftApp, friendly_source_label};
use crate::ui::components::{badge, card, color_swatch, page_header, section_title};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render(app: &mut WallcraftApp, cx: &mut Context<WallcraftApp>) -> impl IntoElement {
    let entry = app.current_entry.clone();
    let preview_path = app.current_preview_path.clone();
    let active_source = app.cfg.source_enum();
    let can_back = app.can_back;
    let can_fwd = app.can_forward;
    let busy = app.busy;

    let title_text = entry
        .as_ref()
        .map(|e| friendly_source_label(&e.source_label))
        .unwrap_or_else(|| "Chưa có hình nền nào".to_string());
    let fit_text = WallpaperSource::fit_style_label(&app.cfg.fit_style);
    let copyright_text = entry
        .as_ref()
        .map(|e| e.copyright.clone())
        .unwrap_or_default();
    let palette = entry
        .as_ref()
        .map(|e| e.dominant_colors.clone())
        .unwrap_or_default();

    v_flex()
        .size_full()
        .gap_4()
        .overflow_y_scrollbar()
        .child(page_header(
            "Trang chủ",
            "Xem trước và đổi hình nền chỉ với một lần bấm",
            cx,
        ))
        .child(
            card(cx)
                .child(
                    div()
                        .w_full()
                        .h(px(248.))
                        .rounded(px(10.))
                        .overflow_hidden()
                        .bg(cx.theme().muted)
                        .border_1()
                        .border_color(cx.theme().border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(match preview_path {
                            Some(path) => img(path)
                                .size_full()
                                .object_fit(ObjectFit::Cover)
                                .into_any_element(),
                            None => div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("Bấm \"Đổi ngay\" ở thanh bên trái để bắt đầu")
                                .into_any_element(),
                        }),
                )
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title_text),
                                )
                                .child(h_flex().gap_2().child(badge(fit_text, cx)))
                                .when(!copyright_text.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(copyright_text),
                                    )
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .child(
                                    Button::new("home_prev")
                                        .outline()
                                        .small()
                                        .icon(IconName::ArrowLeft)
                                        .label("Trước")
                                        .disabled(busy || !can_back)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.trigger_prev(cx);
                                        })),
                                )
                                .child(
                                    Button::new("home_fwd")
                                        .outline()
                                        .small()
                                        .icon(IconName::ArrowRight)
                                        .label("Tiếp")
                                        .disabled(busy || !can_fwd)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.trigger_forward(cx);
                                        })),
                                )
                                .child(
                                    Button::new("home_fav")
                                        .outline()
                                        .small()
                                        .icon(IconName::Star)
                                        .label("Yêu thích")
                                        .disabled(busy)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.trigger_favorite(cx);
                                        })),
                                )
                                .child(
                                    Button::new("home_open")
                                        .outline()
                                        .small()
                                        .icon(IconName::FolderOpen)
                                        .tooltip("Mở vị trí file ảnh")
                                        .on_click(cx.listener(|this, _, _, _| {
                                            this.open_current_in_explorer();
                                        })),
                                ),
                        ),
                )
                .when(!palette.is_empty(), |el| {
                    let mut swatch_els = Vec::with_capacity(palette.len());
                    for hex in palette {
                        swatch_els.push(color_swatch(hex, cx));
                    }
                    el.child(
                        v_flex()
                            .gap_1p5()
                            .pt_2p5()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Bảng màu (bấm để sao chép)"),
                            )
                            .child(h_flex().gap_2().flex_wrap().children(swatch_els)),
                    )
                }),
        )
        .child(
            card(cx)
                .child(section_title("Nguồn ảnh mặc định", cx))
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .children(WallpaperSource::all().iter().copied().map(|src| {
                            let is_active = src == active_source;
                            let btn =
                                Button::new(SharedString::from(format!("qsrc_{}", src.as_i32())))
                                    .small()
                                    .label(src.display_name());
                            let btn = if is_active { btn.primary() } else { btn.outline() };
                            btn.on_click(cx.listener(move |this, _, _, cx| {
                                this.cfg.source = src.as_i32();
                                let _ = this.cfg.save();
                                this.status_is_error = false;
                                this.status_message =
                                    format!("Đã chọn nguồn {}.", src.display_name());
                                cx.notify();
                            }))
                        })),
                ),
        )
}
