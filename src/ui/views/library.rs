use crate::history;
use crate::i18n::Strings;
use crate::ui::app::{BackPaintApp, LibraryTab, friendly_source_label};
use crate::ui::components::{
    RADIUS_CARD, badge, brand_amber, brand_app_bg, brand_border, brand_card_bg, card, chip_pill,
    page_header,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

pub fn render(app: &mut BackPaintApp, cx: &mut Context<BackPaintApp>) -> impl IntoElement {
    let lang = app.cfg.lang();
    let s = Strings::get(lang);
    let dark = app.dark_mode;
    let tab = app.library_tab;
    let busy = app.busy;
    let hist_items = app.history_items.clone();
    let hist_cur = app.history_index;
    let fav_files = app.favorite_files.clone();

    v_flex()
        .size_full()
        .min_h_0()
        .gap_3()
        .pb_4()
        .overflow_y_scrollbar()
        .child(page_header(s.nav_library, s.library_subtitle, cx))
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .flex_wrap()
                .gap_2()
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(chip_pill(
                            "lib_tab_hist",
                            format!("{} ({})", s.tab_history, hist_items.len()),
                            tab == LibraryTab::History,
                            dark,
                            cx,
                            cx.listener(|this, _, _, cx| {
                                this.library_tab = LibraryTab::History;
                                cx.notify();
                            }),
                        ))
                        .child(chip_pill(
                            "lib_tab_fav",
                            format!("{} ({})", s.tab_favorites, fav_files.len()),
                            tab == LibraryTab::Favorites,
                            dark,
                            cx,
                            cx.listener(|this, _, _, cx| {
                                this.library_tab = LibraryTab::Favorites;
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    Button::new("lib_open_favs")
                        .outline()
                        .small()
                        .icon(IconName::FolderOpen)
                        .label(s.open_folder)
                        .on_click(cx.listener(|this, _, _, _| {
                            this.open_favorites_dir();
                        })),
                ),
        )
        .child(match tab {
            LibraryTab::History => {
                if hist_items.is_empty() {
                    card(dark)
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(s.empty_history),
                        )
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2p5()
                        .children(hist_items.into_iter().enumerate().rev().map(|(idx, entry)| {
                            let img_path = history::entry_image_path(&entry);
                            let is_cur = idx as i32 == hist_cur;
                            let display_title = friendly_source_label(&entry.source_label, lang);
                            v_flex()
                                .w(px(262.))
                                .rounded(px(RADIUS_CARD))
                                .overflow_hidden()
                                .bg(brand_card_bg(dark))
                                .border_1()
                                .border_color(if is_cur {
                                    brand_amber()
                                } else {
                                    brand_border(dark)
                                })
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(148.))
                                        .bg(brand_app_bg(dark))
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
                                        .px_2p5()
                                        .py_2()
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
                                                    badge(s.in_use, dark).into_any_element()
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
                                                            .label(s.reapply)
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
                                                            .tooltip(s.delete)
                                                                    .disabled(busy)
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
                    card(dark)
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(s.empty_favorites),
                        )
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2p5()
                        .children(fav_files.into_iter().enumerate().map(|(i, path)| {
                            let file_stem = path
                                .file_stem()
                                .and_then(|st| st.to_str())
                                .unwrap_or("Wallpaper")
                                .replace('_', " ");
                            let apply_path = path.clone();
                            let del_path = path.clone();
                            let label_for_apply = file_stem.clone();
                            v_flex()
                                .w(px(262.))
                                .rounded(px(RADIUS_CARD))
                                .overflow_hidden()
                                .bg(brand_card_bg(dark))
                                .border_1()
                                .border_color(brand_border(dark))
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(148.))
                                        .bg(brand_app_bg(dark))
                                        .child(img(path).size_full().object_fit(ObjectFit::Cover)),
                                )
                                .child(
                                    h_flex()
                                        .px_2p5()
                                        .py_2()
                                        .gap_2()
                                        .justify_between()
                                        .items_center()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_xs()
                                                .truncate()
                                                .child(file_stem),
                                        )
                                        .child(
                                            h_flex()
                                                .flex_shrink_0()
                                                .gap_1()
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "fav_apply_{i}"
                                                    )))
                                                    .small()
                                                    .outline()
                                                    .label(s.apply_wallpaper)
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
                                                    .tooltip(s.delete)
                                                    .disabled(busy)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            if let Err(e) = std::fs::remove_file(&del_path) {
                                                                this.status_is_error = true;
                                                                this.status_message = e.to_string();
                                                            }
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
