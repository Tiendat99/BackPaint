use crate::config::APP_VERSION;
use crate::i18n::{Lang, Strings, fit_label};
use crate::ui::app::{BackPaintApp, NavPage};
use crate::ui::components::{
    RADIUS_CARD, badge, brand_amber, brand_border, brand_card_bg, card, chip_pill, page_header,
    primary_action_pill, section_title,
};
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
    (0, ""),
    (30, "30m"),
    (60, "1h"),
    (180, "3h"),
    (360, "6h"),
    (1440, "24h"),
];

const REMINDER_INTERVALS: [(u32, &str); 5] = [
    (20, "20m"),
    (30, "30m"),
    (45, "45m"),
    (60, "60m"),
    (90, "90m"),
];

const FITS: [&str; 5] = ["Fill", "Fit", "Stretch", "Center", "Tile"];

pub fn render(app: &mut BackPaintApp, cx: &mut Context<BackPaintApp>) -> impl IntoElement {
    let lang = app.cfg.lang();
    let s = Strings::get(lang);
    let dark = app.dark_mode;
    let blur_val = app.cfg.effects.blur_radius;
    let dim_pct = (app.cfg.effects.dim_amount * 100.0).round();
    let vig_pct = (app.cfg.effects.vignette_strength * 100.0).round();

    v_flex()
        .size_full()
        .min_h_0()
        .gap_3()
        .pb_4()
        .overflow_y_scrollbar()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .gap_3()
                .child(page_header(s.nav_settings, s.settings_subtitle, cx))
                .child(primary_action_pill(
                    "settings_save",
                    s.save_changes,
                    cx.listener(|this, _, _, cx| {
                        this.save_config(cx);
                    }),
                )),
        )
        // Language
        .child(
            card(dark).child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(220.))
                            .gap_0p5()
                            .child(section_title(s.language, cx))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(s.language_desc),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .gap_1p5()
                            .flex_wrap()
                            .children(Lang::ALL.iter().copied().map(|(code, label)| {
                                let active = app.cfg.language.eq_ignore_ascii_case(code);
                                chip_pill(
                                    SharedString::from(format!("lang_{code}")),
                                    label,
                                    active,
                                    dark,
                                    cx,
                                    cx.listener(move |this, _, _, cx| {
                                        this.set_language(code, cx);
                                    }),
                                )
                            })),
                    ),
            ),
        )
        // Anti-Back-Pain Reminders
        .child(
            card(dark)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(px(220.))
                                .gap_0p5()
                                .child(section_title(s.section_reminders, cx))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(s.reminders_desc),
                                ),
                        )
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .gap_3()
                                .items_center()
                                .child(
                                    Button::new("btn_preview_reminder")
                                        .outline()
                                        .small()
                                        .icon(IconName::Eye)
                                        .label(s.preview_reminder)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.trigger_reminder_now(true, cx);
                                        })),
                                )
                                .child(
                                    Switch::new("sw_reminders")
                                        .checked(app.cfg.reminder_enabled)
                                        .label(s.reminders_enable)
                                        .on_change(cx.listener(|this, &v, _, cx| {
                                            this.cfg.reminder_enabled = v;
                                            this.persist_cfg(cx);
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .children(REMINDER_INTERVALS.into_iter().map(|(mins, label)| {
                            chip_pill(
                                SharedString::from(format!("rem_iv_{mins}")),
                                label,
                                app.cfg.reminder_interval_minutes == mins,
                                dark,
                                cx,
                                cx.listener(move |this, _, _, cx| {
                                    this.cfg.reminder_interval_minutes = mins;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                }),
                            )
                        })),
                )
                .when(app.cfg.reminder_enabled && !app.cfg.close_to_tray, |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(brand_amber())
                            .child(s.reminder_tray_note.replace("{close_to_tray}", s.close_to_tray)),
                    )
                }),
        )
        // Desktop Tweaks
        .child(
            card(dark)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .child(section_title(s.desktop_tweaks, cx))
                        .child(
                            Button::new("settings_toggle_icons")
                                .outline()
                                .small()
                                .icon(IconName::Monitor)
                                .label(s.toggle_desktop_icons)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.trigger_toggle_icons(cx);
                                })),
                        ),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            Switch::new("sw_tod_filter")
                                .checked(app.cfg.time_of_day_filter)
                                .label(s.time_of_day_filter)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.time_of_day_filter = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_overlay")
                                .checked(app.cfg.overlay_enabled)
                                .label(s.overlay_enabled)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.overlay_enabled = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        ),
                )
                .when(app.cfg.overlay_enabled, |el| {
                    el.child(
                        h_flex()
                            .gap_5()
                            .flex_wrap()
                            .pl_4()
                            .pt_1()
                            .border_t_1()
                            .border_color(brand_border(dark))
                            .child(
                            Switch::new("sw_ov_clock")
                                .checked(app.cfg.overlay_show_clock)
                                .label(format!("{} {}", s.overlay_clock, s.overlay_clock_snapshot))
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.overlay_show_clock = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_ov_date")
                                .checked(app.cfg.overlay_show_date)
                                .label(s.overlay_date)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.overlay_show_date = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_ov_rem")
                                .checked(app.cfg.overlay_show_reminder)
                                .label(s.overlay_reminder)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.overlay_show_reminder = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        ),
                    )
                }),
        )
        // Wallpaper & Local Folder
        .child(
            card(dark)
                .child(section_title(s.section_source, cx))
                .child(
                    h_flex()
                        .gap_2()
                        .items_end()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(s.local_folder_label),
                                )
                                .child(Input::new(&app.local_folder_input)),
                        )
                        .child(
                            Button::new("browse_local")
                                .outline()
                                .flex_shrink_0()
                                .icon(IconName::FolderOpen)
                                .label(s.choose_folder)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                        let p = folder.to_string_lossy().to_string();
                                        this.cfg.local_folder = p.clone();
                                        this.local_folder_input.update(cx, |st, cx| {
                                            st.set_value(p, window, cx);
                                        });
                                        this.persist_cfg(cx);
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
                                .child(s.topics_label),
                        )
                        .child(Input::new(&app.topics_input)),
                )
                .child(
                    h_flex()
                        .gap_5()
                        .flex_wrap()
                        .pt_1()
                        .child(
                            Switch::new("sw_local_random")
                                .checked(app.cfg.local_random)
                                .label(s.local_random)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.local_random = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_local_rec")
                                .checked(app.cfg.local_recursive)
                                .label(s.local_recursive)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.local_recursive = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_fallback")
                                .checked(app.cfg.fallback_to_local)
                                .label(s.fallback_local)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.fallback_to_local = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        ),
                ),
        )
        // Display & Theme
        .child(
            card(dark)
                .child(section_title(s.section_display, cx))
                .child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .items_center()
                        .children(FITS.into_iter().map(|fit| {
                            chip_pill(
                                SharedString::from(format!("fit_{fit}")),
                                fit_label(fit, lang),
                                app.cfg.fit_style == fit,
                                dark,
                                cx,
                                cx.listener(move |this, _, _, cx| {
                                    this.cfg.fit_style = fit.to_string();
                                    this.persist_cfg(cx);
                                    cx.notify();
                                }),
                            )
                        })),
                )
                .child(
                    h_flex()
                        .gap_5()
                        .flex_wrap()
                        .pt_1()
                        .child(
                            Switch::new("sw_lock")
                                .checked(app.cfg.set_lock_screen)
                                .label(s.set_lock_screen)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.set_lock_screen = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_accent")
                                .checked(app.cfg.sync_accent_color)
                                .label(s.sync_accent)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.sync_accent_color = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_auto_theme")
                                .checked(app.cfg.auto_theme_from_image)
                                .label(s.auto_theme)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.auto_theme_from_image = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        ),
                ),
        )
        // Auto-Change & Smart Pause
        .child(
            card(dark)
                .child(section_title(s.section_schedule, cx))
                .child(
                    h_flex()
                        .gap_1p5()
                        .flex_wrap()
                        .children(INTERVALS.into_iter().map(|(mins, raw_lbl)| {
                            let lbl = if mins == 0 {
                                s.interval_on_startup
                            } else {
                                raw_lbl
                            };
                            chip_pill(
                                SharedString::from(format!("iv_{mins}")),
                                lbl,
                                app.cfg.interval_minutes == mins,
                                dark,
                                cx,
                                cx.listener(move |this, _, _, cx| {
                                    this.cfg.interval_minutes = mins;
                                    this.cfg.internal_interval_minutes = mins.max(0) as u32;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                }),
                            )
                        })),
                )
                .child(
                    h_flex()
                        .gap_5()
                        .flex_wrap()
                        .pt_1()
                        .child(
                            Switch::new("sw_pause_bat")
                                .checked(app.cfg.pause_on_battery_low)
                                .label(s.pause_battery)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.pause_on_battery_low = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Switch::new("sw_pause_fs")
                                .checked(app.cfg.pause_on_fullscreen)
                                .label(s.pause_fullscreen)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.pause_on_fullscreen = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        ),
                ),
        )
        // Image Effects
        .child(
            card(dark)
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(section_title(s.section_effects, cx))
                        .child(
                            Switch::new("sw_fx")
                                .checked(app.cfg.effects.enabled)
                                .label(s.effects_toggle)
                                .on_change(cx.listener(|this, &v, _, cx| {
                                    this.cfg.effects.enabled = v;
                                    this.persist_cfg(cx);
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .gap_5()
                        .child(slider_row(
                            format!("{}: {blur_val:.1}", s.blur_label),
                            Slider::new(&app.blur_slider),
                            cx,
                        ))
                        .child(slider_row(
                            format!("{}: {dim_pct:.0}%", s.dim_label),
                            Slider::new(&app.dim_slider),
                            cx,
                        ))
                        .child(slider_row(
                            format!("{}: {vig_pct:.0}%", s.vignette_label),
                            Slider::new(&app.vignette_slider),
                            cx,
                        )),
                ),
        )
        // Updates
        .child({
            let avail = app.available_update.clone();
            let checking = app.update_checking;
            let installing = app.update_installing;
            let status_text = app
                .update_status
                .clone()
                .unwrap_or_else(|| format!("v{APP_VERSION}"));
            card(dark).child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(section_title(s.section_updates, cx))
                                    .child(badge(format!("v{APP_VERSION}"), dark)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if avail.is_some() {
                                        brand_amber()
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
                                        .label(s.release_notes)
                                        .on_click(cx.listener(|this, _, _, _| {
                                            this.open_releases_page();
                                        })),
                                )
                                .child(
                                    Button::new("btn_update_install")
                                        .primary()
                                        .small()
                                        .label(if installing {
                                            s.updating.to_string()
                                        } else {
                                            format!("{} v{} ({size_str})", s.update, info.version)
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
                                        s.checking
                                    } else {
                                        s.check_updates
                                    })
                                    .disabled(checking || installing)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.check_for_updates(cx);
                                    })),
                            ),
                    ),
            )
        })
        // Advanced link card
        .child(
            div()
                .id("open_advanced_card")
                .cursor_pointer()
                .p_3p5()
                .rounded(px(RADIUS_CARD))
                .bg(brand_card_bg(dark))
                .border_1()
                .border_color(brand_border(dark))
                .hover(|st| st.border_color(brand_amber()))
                .flex()
                .items_center()
                .justify_between()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.navigate(NavPage::Advanced, cx);
                }))
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(section_title(s.nav_advanced, cx))
                        .child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(s.advanced_desc),
                        ),
                )
                .child(IconName::ArrowRight),
        )
}

fn slider_row(
    label: impl Into<SharedString>,
    slider: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(slider)
}
