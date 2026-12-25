use crate::history;
use crate::ui::app::{LibraryTab, WallcraftApp, friendly_source_label};
use crate::ui::components::{badge, card, page_header};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render(app: &mut WallcraftApp, cx: &mut Context<WallcraftApp>) -> impl IntoElement {
    let tab = app.library_tab;
    let busy = app.busy;
    let hist_items = app.history_items.clone();
    let hist_cur = app.history_index;
    let fav_files = app.favorite_files.clone();

    v_flex()
        .size_full()
        .gap_4()
        .overflow_y_scrollbar()
        .child(page_header(
            "Bộ sưu tập",
            "Những hình nền bạn đã dùng gần đây và mục yêu thích",
            cx,
        ))
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("lib_tab_hist")
                                .small()
                                .label(format!("Đã dùng ({})", hist_items.len()))
                                .icon(IconName::Images)
                                .when(tab == LibraryTab::History, |b| b.primary())
                                .when(tab != LibraryTab::History, |b| b.outline())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.library_tab = LibraryTab::History;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("lib_tab_fav")
                                .small()
                                .label(format!("Yêu thích ({})", fav_files.len()))
                                .icon(IconName::Star)
                                .when(tab == LibraryTab::Favorites, |b| b.primary())
                                .when(tab != LibraryTab::Favorites, |b| b.outline())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.library_tab = LibraryTab::Favorites;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    Button::new("lib_open_favs")
                        .outline()
                        .small()
                        .icon(IconName::FolderOpen)
                        .label("Mở thư mục")
                        .on_click(cx.listener(|this, _, _, _| {
                            this.open_favorites_dir();
                        })),
                ),
        )
        .child(match tab {
            LibraryTab::History => {
                if hist_items.is_empty() {
                    card(cx)
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("Chưa có hình nền nào trong mục Đã dùng."),
                        )
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_3()
                        .children(hist_items.into_iter().enumerate().rev().map(|(idx, entry)| {
                            let img_path = history::entry_image_path(&entry);
                            let is_cur = idx as i32 == hist_cur;
                            let display_title = friendly_source_label(&entry.source_label);
                            v_flex()
                                .w(px(252.))
                                .rounded(px(10.))
                                .overflow_hidden()
                                .bg(cx.theme().group_box)
                                .border_1()
                                .border_color(if is_cur {
                                    cx.theme().primary
                                } else {
                                    cx.theme().border
                                })
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(142.))
                                        .bg(cx.theme().muted)
                                        .child(if img_path.exists() {
                                            img(img_path)
                                                .size_full()
                                                .object_fit(ObjectFit::Cover)
                                                .into_any_element()
                                        } else {
                                            div().into_any_element()
                                        }),
                                )
                                .child(
                                    v_flex()
                                        .p_2p5()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .truncate()
                                                .child(display_title),
                                        )
                                        .child(
                                            h_flex()
                                                .justify_between()
                                                .items_center()
                                                .child(if is_cur {
                                                    badge("Đang dùng", cx).into_any_element()
                                                } else {
                                                    div().into_any_element()
                                                })
                                                .child(
                                                    h_flex()
                                                        .gap_1()
                                                        .child(
                                                            Button::new(SharedString::from(
                                                                format!("hist_apply_{idx}"),
                                                            ))
                                                            .small()
                                                            .outline()
                                                            .label("Đặt lại")
                                                            .disabled(busy)
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.trigger_apply_history(
                                                                        idx, cx,
                                                                    );
                                                                },
                                                            )),
                                                        )
                                                        .child(
                                                            Button::new(SharedString::from(
                                                                format!("hist_del_{idx}"),
                                                            ))
                                                            .small()
                                                            .outline()
                                                            .icon(IconName::Trash)
                                                            .tooltip("Xóa")
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    history::delete_index(idx);
                                                                    this.reload_library_state();
                                                                    cx.notify();
                                                                },
                                                            )),
                                                        ),
                                                ),
                                        ),
                                )
                        }))
                        .into_any_element()
                }
            }
            LibraryTab::Favorites => {
                if fav_files.is_empty() {
                    card(cx)
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("Chưa có ảnh yêu thích nào. Bấm \"Yêu thích\" ở Trang chủ để lưu."),
                        )
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_3()
                        .children(fav_files.into_iter().enumerate().map(|(i, path)| {
                            let file_stem = path
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Hình nền")
                                .replace('_', " ");
                            let apply_path = path.clone();
                            let del_path = path.clone();
                            let label_for_apply = file_stem.clone();
                            v_flex()
                                .w(px(252.))
                                .rounded(px(10.))
                                .overflow_hidden()
                                .bg(cx.theme().group_box)
                                .border_1()
                                .border_color(cx.theme().border)
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(142.))
                                        .bg(cx.theme().muted)
                                        .child(img(path).size_full().object_fit(ObjectFit::Cover)),
                                )
                                .child(
                                    h_flex()
                                        .p_2p5()
                                        .gap_2()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .flex_1()
                                                .text_xs()
                                                .truncate()
                                                .child(file_stem),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1()
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "fav_apply_{i}"
                                                    )))
                                                    .small()
                                                    .primary()
                                                    .label("Đặt nền")
                                                    .disabled(busy)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.trigger_apply_file(
                                                                apply_path.clone(),
                                                                Some(label_for_apply.clone()),
                                                                cx,
                                                            );
                                                        },
                                                    )),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "fav_del_{i}"
                                                    )))
                                                    .small()
                                                    .outline()
                                                    .icon(IconName::Trash)
                                                    .tooltip("Xóa")
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            let _ = std::fs::remove_file(&del_path);
                                                            this.reload_library_state();
                                                            cx.notify();
                                                        },
                                                    )),
                                                ),
                                        ),
                                )
                        }))
                        .into_any_element()
                }
            }
        })
}
