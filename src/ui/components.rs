use crate::image_ops::parse_hex_color;
use crate::ui::app::BackPaintApp;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

// Restrained border-radius design tokens (crisp & modern, zero corner clipping)
pub const RADIUS_CARD: f32 = 6.0;
pub const RADIUS_PREVIEW: f32 = 3.0;
pub const RADIUS_CONTROL: f32 = 4.0;
pub const RADIUS_BADGE: f32 = 3.0;
pub const RADIUS_LOGO: f32 = 4.0;
pub const RADIUS_OVERLAY: f32 = 6.0;
pub const RADIUS_STICKER: f32 = 4.0;

// Back Pain't brand palette derived directly from assets/app.ico
pub fn brand_amber() -> Hsla {
    rgb(0xf59e0b).into()
}

pub fn brand_amber_hover() -> Hsla {
    rgb(0xd97706).into()
}

pub fn brand_amber_soft(dark: bool) -> Hsla {
    if dark {
        rgba(0xf59e0b24).into()
    } else {
        rgba(0xf59e0b1f).into()
    }
}

pub fn brand_app_bg(dark: bool) -> Hsla {
    if dark {
        rgb(0x0f172a).into()
    } else {
        rgb(0xf8fafc).into()
    }
}

pub fn brand_sidebar_bg(dark: bool) -> Hsla {
    if dark {
        rgb(0x162032).into()
    } else {
        rgb(0xf1f5f9).into()
    }
}

pub fn brand_card_bg(dark: bool) -> Hsla {
    if dark {
        rgb(0x1e293b).into()
    } else {
        rgb(0xffffff).into()
    }
}

pub fn brand_border(dark: bool) -> Hsla {
    if dark {
        rgb(0x2d3b4f).into()
    } else {
        rgb(0xe2e8f0).into()
    }
}

pub fn brand_dark_text() -> Hsla {
    rgb(0x0f172a).into()
}

/// Extract the embedded 128x128 brand PNG into app data dir once per process, refreshing if bytes changed.
pub fn ensure_brand_logo_path() -> std::path::PathBuf {
    static LOGO_PATH: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    LOGO_PATH
        .get_or_init(|| {
            const LOGO_PNG: &[u8] = include_bytes!("../../assets/logo_128.png");
            let path = crate::logger::app_data_dir().join("logo_128.png");
            let needs_write = match std::fs::read(&path) {
                Ok(existing) => existing != LOGO_PNG,
                Err(_) => true,
            };
            if needs_write {
                let _ = crate::config::atomic_write_bytes(&path, LOGO_PNG);
            }
            path
        })
        .clone()
}

pub fn page_header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    cx: &App,
) -> impl IntoElement {
    v_flex()
        .gap_0p5()
        .min_w_0()
        .child(
            div()
                .text_lg()
                .font_weight(FontWeight::BOLD)
                .text_color(cx.theme().foreground)
                .child(title.into()),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(subtitle.into()),
        )
}

pub fn card(dark: bool) -> Div {
    v_flex()
        .p_3p5()
        .gap_2p5()
        .rounded(px(RADIUS_CARD))
        .bg(brand_card_bg(dark))
        .border_1()
        .border_color(brand_border(dark))
}

pub fn section_title(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .w(px(3.))
                .h(px(13.))
                .rounded(px(1.5))
                .bg(brand_amber()),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().foreground)
                .child(text.into()),
        )
}

pub fn badge(text: impl Into<SharedString>, dark: bool) -> impl IntoElement {
    div()
        .px_1p5()
        .py_0p5()
        .rounded(px(RADIUS_BADGE))
        .bg(brand_amber_soft(dark))
        .border_1()
        .border_color(rgba(0xf59e0b55))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(if dark {
            rgb(0xfbbf24)
        } else {
            rgb(0xb45309)
        })
        .child(text.into())
}

pub fn primary_action_pill(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .cursor_pointer()
        .flex_shrink_0()
        .h(px(28.))
        .px_3p5()
        .rounded(px(RADIUS_CONTROL))
        .bg(brand_amber())
        .hover(|s| s.bg(brand_amber_hover()))
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(brand_dark_text())
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .on_click(on_click)
        .child(label.into())
}

/// Uniform-height selectable chip pill used across all filter/option groups.
pub fn chip_pill(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
    dark: bool,
    cx: &App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .cursor_pointer()
        .flex_shrink_0()
        .h(px(27.))
        .px_2p5()
        .rounded(px(RADIUS_CONTROL))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .when(active, |el| {
            el.bg(brand_amber())
                .border_color(brand_amber())
                .font_weight(FontWeight::BOLD)
                .text_color(brand_dark_text())
        })
        .when(!active, |el| {
            el.bg(brand_app_bg(dark))
                .border_color(brand_border(dark))
                .text_color(cx.theme().foreground)
                .hover(|st| {
                    st.border_color(rgba(0xf59e0b88))
                        .bg(brand_amber_soft(dark))
                })
        })
        .on_click(on_click)
        .child(label.into())
}

pub fn color_swatch(
    hex: String,
    dark: bool,
    cx: &mut Context<BackPaintApp>,
) -> impl IntoElement + use<> {
    let rgb_val = parse_hex_color(&hex).unwrap_or((80, 90, 110));
    let (h, s, l) = rgb_to_hsl(rgb_val.0, rgb_val.1, rgb_val.2);
    let color = hsla(h, s, l, 1.0);
    let label = hex.clone();
    let copy_hex = hex.clone();
    let toast_hex = hex.clone();

    h_flex()
        .id(SharedString::from(format!("swatch_{hex}")))
        .cursor_pointer()
        .items_center()
        .gap_1p5()
        .px_2()
        .py_1()
        .rounded(px(RADIUS_CONTROL))
        .bg(brand_app_bg(dark))
        .border_1()
        .border_color(brand_border(dark))
        .hover(|st| st.border_color(brand_amber()))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copy_hex.clone()));
            this.notify_copied(&toast_hex, cx);
        }))
        .child(
            div()
                .w(px(12.))
                .h(px(12.))
                .rounded(px(2.))
                .bg(color)
                .border_1()
                .border_color(brand_border(dark)),
        )
        .child(div().text_xs().text_color(cx.theme().foreground).child(label))
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - rf).abs() < f32::EPSILON {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < f32::EPSILON {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    (h / 6.0, s, l)
}
