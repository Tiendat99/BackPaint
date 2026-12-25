use crate::i18n::Strings;
use crate::ui::app::{BackPaintApp, ExploreSource};
use crate::ui::components::{
    brand_amber, brand_app_bg, brand_border, brand_card_bg, card, page_header,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render(app: &mut BackPaintApp, cx: &mut Context<BackPaintApp>) -> impl IntoElement {
    let lang = app.cfg.lang();
    let s = Strings::get(lang);
    let dark = app.dark_mode;
    let active_src = app.explore_source;
    let loading = app.explore_loading;
    let error = app.explore_error.clone();
    let items = app.explore_items.clone();
    let thumbs = app.thumb_cache.clone();
    let busy = app.busy;
    let needs_query = matches!(
        active_src,
        ExploreSource::Wallhaven | ExploreSource::Wikimedia | ExploreSource::Unsplash
    );

    v_flex()
        .size_full()
        .gap_4()
        .overflow_y_scrollbar()
        .child(page_header(s.nav_explore, s.explore_subtitle, cx))
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .children(ExploreSource::all().iter().copied().map(|src| {
                    let is_active = src == active_src;
                    let lbl = src.label(lang);
                    if is_active {
                        div()
                            .id(SharedString::from(format!("exsrc_{src:?}")))
                            .cursor_pointer()
                            .px_3()
                            .py_1()
                            .rounded(px(7.))
                            .bg(brand_amber())
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0x0f172a))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.load_explore(src, cx);
                            }))
                            .child(lbl)
                            .into_any_element()
                    } else {
                        Button::new(SharedString::from(format!("exsrc_{src:?}")))
                            .small()
                            .outline()
                            .label(lbl)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.load_explore(src, cx);
                            }))
                            .into_any_element()
                    }
                })),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .when(needs_query, |el| {
                    el.child(div().flex_1().child(Input::new(&app.explore_query_input)))
                })
                .child(
                    Button::new("explore_fetch")
                        .outline()
                        .small()
                        .icon(IconName::Search)
                        .label(if loading { s.loading } else { s.search })
                        .disabled(loading)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.load_explore(active_src, cx);
                        })),
                ),
        )
        .when_some(error, |el, err_msg| {
            el.child(
                card(dark).child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(err_msg),
                ),
            )
        })
        .when(loading && items.is_empty(), |el| {
            el.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .children((0..6).map(|_| {
                        v_flex()
                            .w(px(258.))
                            .h(px(195.))
                            .rounded(px(10.))
                            .bg(brand_card_bg(dark))
                            .border_1()
                            .border_color(brand_border(dark))
                    })),
            )
        })
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_3()
                .children(items.into_iter().map(|item| {
                    let thumb_path = thumbs.get(&item.id).cloned();
                    let apply_item = item.clone();
                    v_flex()
                        .w(px(258.))
                        .rounded(px(10.))
                        .overflow_hidden()
                        .bg(brand_card_bg(dark))
                        .border_1()
                        .border_color(brand_border(dark))
                        .child(
                            div()
                                .w_full()
                                .h(px(145.))
                                .bg(brand_app_bg(dark))
                                .child(match thumb_path {
                                    Some(p) => img(p)
                                        .size_full()
                                        .object_fit(ObjectFit::Cover)
                                        .into_any_element(),
                                    None => div().size_full().into_any_element(),
                                }),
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
                                        .font_weight(FontWeight::MEDIUM)
                                        .truncate()
                                        .child(item.title),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("apply_{}", item.id)))
                                        .outline()
                                        .small()
                                        .label(s.apply_wallpaper)
                                        .disabled(busy)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.trigger_apply_url(apply_item.clone(), cx);
                                        })),
                                ),
                        )
                })),
        )
}
