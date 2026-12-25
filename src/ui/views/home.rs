use crate::config::WallpaperSource;
use crate::i18n::{Strings, fit_label, source_display_name};
use crate::ui::app::{BackPaintApp, friendly_source_label};
use crate::ui::components::{
    badge, brand_amber, brand_app_bg, brand_border, card, color_swatch, page_header,
    primary_action_pill, section_title,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render(app: &mut BackPaintApp, cx: &mut Context<BackPaintApp>) -> impl IntoElement {
    let lang = app.cfg.lang();
    let s = Strings::get(lang);
    let dark = app.dark_mode;
    let entry = app.current_entry.clone();
    let preview_path = app.current_preview_path.clone();
    let active_source = app.cfg.source_enum();
    let can_back = app.can_back;
    let can_fwd = app.can_forward;
    let busy = app.busy;

    let title_text = entry
        .as_ref()
        .map(|e| friendly_source_label(&e.source_label, lang))
        .unwrap_or_else(|| s.home_empty_title.to_string());
    let fit_text = fit_label(&app.cfg.fit_style, lang);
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
        .child(
            h_flex()
                .justify_between()
                .items_end()
                .flex_wrap()
                .gap_2()
                .child(page_header(s.nav_home, s.home_subtitle, cx))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(s.shortcuts_hint),
                ),
        )
        .child(
            card(dark)
                .child(
                    div()
                        .w_full()
                        .h(px(300.))
                        .rounded(px(10.))
                        .overflow_hidden()
                        .bg(brand_app_bg(dark))
                        .border_1()
                        .border_color(brand_border(dark))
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
                                .child(s.home_empty_hint)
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
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(badge(fit_text, dark))
                                        .when(app.cfg.time_of_day_filter, |el| {
                                            el.child(badge("Dynamic", dark))
                                        })
                                        .when(app.cfg.overlay_enabled, |el| {
                                            el.child(badge("Overlay", dark))
                                        }),
                                )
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
                                .items_center()
                                .child(
                                    Button::new("home_prev")
                                        .outline()
                                        .small()
                                        .icon(IconName::ArrowLeft)
                                        .label(s.prev_short)
                                        .disabled(busy || !can_back)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.trigger_prev(cx);
                                        })),
                                )
                                .child(primary_action_pill(
                                    "home_new",
                                    s.new_wallpaper,
                                    cx.listener(|this, _, _, cx| {
                                        this.trigger_next(true, cx);
                                    }),
                                ))
                                .child(
                                    Button::new("home_fwd")
                                        .outline()
                                        .small()
                                        .icon(IconName::ArrowRight)
                                        .label(s.next_short)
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
                                        .label(s.favorite_short)
                                        .disabled(busy)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.trigger_favorite(cx);
                                        })),
                                )
                                .child(
                                    Button::new("home_icons")
                                        .outline()
                                        .small()
                                        .icon(IconName::Monitor)
                                        .label(s.icons_short)
                                        .tooltip(s.toggle_desktop_icons)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.trigger_toggle_icons(cx);
                                        })),
                                )
                                .child(
                                    Button::new("home_open")
                                        .outline()
                                        .small()
                                        .icon(IconName::FolderOpen)
                                        .tooltip(s.open_file_location)
                                        .on_click(cx.listener(|this, _, _, _| {
                                            this.open_current_in_explorer();
                                        })),
                                ),
                        ),
                )
                .when(!palette.is_empty(), |el| {
                    let mut swatch_els = Vec::with_capacity(palette.len());
                    for hex in palette {
                        swatch_els.push(color_swatch(hex, dark, cx));
                    }
                    el.child(
                        v_flex()
                            .gap_1p5()
                            .pt_2p5()
                            .border_t_1()
                            .border_color(brand_border(dark))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(s.palette_hint),
                            )
                            .child(h_flex().gap_2().flex_wrap().children(swatch_els)),
                    )
                }),
        )
        .child(
            card(dark)
                .child(section_title(s.default_source, cx))
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .children(WallpaperSource::all().iter().copied().map(|src| {
                            let is_active = src == active_source;
                            let lbl = source_display_name(src, lang);
                            if is_active {
                                div()
                                    .id(SharedString::from(format!("qsrc_{}", src.as_i32())))
                                    .cursor_pointer()
                                    .px_3()
                                    .py_1()
                                    .rounded(px(7.))
                                    .bg(brand_amber())
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0x0f172a))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.cfg.source = src.as_i32();
                                        let _ = this.cfg.save();
                                        cx.notify();
                                    }))
                                    .child(lbl)
                                    .into_any_element()
                            } else {
                                Button::new(SharedString::from(format!("qsrc_{}", src.as_i32())))
                                    .small()
                                    .outline()
                                    .label(lbl)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.cfg.source = src.as_i32();
                                        let _ = this.cfg.save();
                                        this.status_is_error = false;
                                        this.status_message = format!("→ {lbl}");
                                        cx.notify();
                                    }))
                                    .into_any_element()
                            }
                        })),
                ),
        )
}
