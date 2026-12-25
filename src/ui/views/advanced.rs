use crate::config::{APP_DISPLAY_NAME, APP_VERSION};
use crate::i18n::Strings;
use crate::os::integration;
use crate::ui::app::{BackPaintApp, NavPage};
use crate::ui::components::{
    badge, brand_border, card, page_header, primary_action_pill, section_title,
};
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
    let s = Strings::get(app.cfg.lang());
    let dark = app.dark_mode;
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
                                .label(s.nav_settings)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.navigate(NavPage::Settings, cx);
                                })),
                        )
                        .child(page_header(s.nav_advanced, s.advanced_subtitle, cx)),
                )
                .child(primary_action_pill(
                    "adv_save",
                    s.save,
                    cx.listener(|this, _, _, cx| {
                        this.save_config(cx);
                    }),
                )),
        )
        // OS integration
        .child(
            card(dark)
                .child(section_title(s.section_os_integration, cx))
                .child(
                    h_flex()
                        .gap_3()
                        .items_end()
                        .child(
                            div()
                                .flex_1()
                                .child(field_row(s.menu_label_field, Input::new(&app.menu_label_input), cx)),
                        )
                        .child(badge(
                            if snap.menu_matches {
                                s.enabled
                            } else if snap.menu_exists {
                                s.menu_needs_update
                            } else {
                                s.disabled
                            },
                            dark,
                        ))
                        .child(
                            Button::new("btn_menu_toggle")
                                .outline()
                                .small()
                                .label(if snap.menu_matches { s.remove } else { s.enable })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.sync_inputs_to_cfg(cx);
                                    if this.integration.menu_matches {
                                        let _ = integration::remove_menu_hkcu();
                                    } else {
                                        let _ = this.cfg.save();
                                        let _ = integration::install_menu_hkcu(&this.cfg.menu_label);
                                    }
                                    this.spawn_integration_refresh();
                                    cx.notify();
                                })),
                        ),
                )
                .when(snap.legacy_menu_exists, |el| {
                    let details = format!(
                        "{} {}",
                        s.legacy_found_prefix,
                        snap.legacy_items_summary.join(", ")
                    );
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
                                    .label(s.cleanup)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let report = integration::cleanup_legacy_non_elevated();
                                        if report.has_remaining() {
                                            match integration::cleanup_legacy_elevated() {
                                                Ok(m) => {
                                                    this.status_is_error = false;
                                                    this.status_message = m;
                                                }
                                                Err(e) => {
                                                    this.status_is_error = true;
                                                    this.status_message = e.to_string();
                                                }
                                            }
                                        } else {
                                            this.status_is_error = false;
                                            this.status_message = "OK".to_string();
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
                        .border_color(brand_border(dark))
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(div().text_sm().child(s.autostart_label))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(if snap.task_matches {
                                            s.enabled
                                        } else if snap.task_exists {
                                            s.menu_needs_update
                                        } else {
                                            s.disabled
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
                                        .label(if snap.task_matches { s.update } else { s.enable })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let _ = this.cfg.save();
                                            let _ = integration::install_or_update_task(
                                                this.cfg.interval_minutes,
                                                this.cfg.logon_delay_seconds,
                                            );
                                            this.spawn_integration_refresh();
                                            cx.notify();
                                        })),
                                )
                                .when(snap.task_exists, |el| {
                                    el.child(
                                        Button::new("btn_task_del")
                                            .outline()
                                            .small()
                                            .label(s.disable)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let _ = integration::delete_task();
                                                this.spawn_integration_refresh();
                                                cx.notify();
                                            })),
                                    )
                                }),
                        ),
                )
                .child(
                    Switch::new("sw_close_tray")
                        .checked(app.cfg.close_to_tray)
                        .label(s.close_to_tray)
                        .on_change(cx.listener(|this, &v, _, cx| {
                            this.cfg.close_to_tray = v;
                            let _ = this.cfg.save();
                            cx.notify();
                        })),
                ),
        )
        // Hotkeys & custom resolution
        .child(
            card(dark)
                .child(section_title(s.section_hotkeys, cx))
                .child(
                    h_flex()
                        .gap_3()
                        .child(div().flex_1().child(field_row(s.hotkey_next_label, Input::new(&app.hotkey_next_input), cx)))
                        .child(div().flex_1().child(field_row(s.hotkey_prev_label, Input::new(&app.hotkey_prev_input), cx)))
                        .child(div().flex_1().child(field_row(s.resolution_label, Input::new(&app.resolution_input), cx))),
                ),
        )
        // Optional access keys
        .child(
            card(dark)
                .child(section_title(s.section_keys, cx))
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(s.keys_hint),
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
            card(dark)
                .child(section_title(s.section_hook, cx))
                .child(
                    h_flex()
                        .gap_3()
                        .items_end()
                        .child(div().flex_1().child(Input::new(&app.hook_script_input)))
                        .child(
                            Button::new("browse_hook")
                                .outline()
                                .small()
                                .label(s.choose_file)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    if let Some(file) = rfd::FileDialog::new()
                                        .add_filter("Script", &["ps1", "bat", "cmd", "sh", "exe"])
                                        .pick_file()
                                    {
                                        let p = file.to_string_lossy().to_string();
                                        this.cfg.post_change_script = p.clone();
                                        this.hook_script_input.update(cx, |st, cx| {
                                            st.set_value(p, window, cx);
                                        });
                                        cx.notify();
                                    }
                                })),
                        ),
                ),
        )
        // About & Diagnostics
        .child(
            card(dark).child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(section_title(format!("{APP_DISPLAY_NAME} v{APP_VERSION}"), cx))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(s.about_desc),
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
                                    .label(s.view_log)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_log_file(cx);
                                    })),
                            )
                            .child(
                                Button::new("adv_reset")
                                    .outline()
                                    .small()
                                    .label(s.reset_defaults)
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
