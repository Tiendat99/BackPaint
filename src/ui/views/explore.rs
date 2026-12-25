use crate::ui::app::{ExploreSource, BackPaintApp};
use crate::ui::components::{card, page_header};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render(app: &mut BackPaintApp, cx: &mut Context<BackPaintApp>) -> impl IntoElement {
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
        .child(page_header(
            "Khám phá",
            "Chọn một bức ảnh bạn thích để đặt làm hình nền",
            cx,
        ))
        .child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .children(ExploreSource::all().iter().copied().map(|src| {
                    let is_active = src == active_src;
                    let btn = Button::new(SharedString::from(format!("exsrc_{}", src.label())))
                        .small()
                        .label(src.label());
                    let btn = if is_active { btn.primary() } else { btn.outline() };
                    btn.on_click(cx.listener(move |this, _, _, cx| {
                        this.load_explore(src, cx);
                    }))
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
                        .primary()
                        .small()
                        .icon(IconName::Search)
                        .label(if loading { "Đang tải..." } else { "Tìm ảnh" })
                        .disabled(loading)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.load_explore(active_src, cx);
                        })),
                ),
        )
        .when_some(error, |el, err_msg| {
            el.child(
                card(cx).child(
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
                            .w(px(252.))
                            .h(px(195.))
                            .rounded(px(10.))
                            .bg(cx.theme().muted)
                            .border_1()
                            .border_color(cx.theme().border)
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
                                        .primary()
                                        .small()
                                        .label("Đặt nền")
                                        .disabled(busy)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.trigger_apply_url(apply_item.clone(), cx);
                                        })),
                                ),
                        )
                })),
        )
}
