use crate::image_ops::parse_hex_color;
use crate::ui::app::BackPaintApp;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

pub fn page_header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    cx: &App,
) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .text_color(cx.theme().foreground)
                .child(title.into()),
        )
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(subtitle.into()),
        )
}

pub fn card(cx: &App) -> Div {
    v_flex()
        .p_4()
        .gap_3()
        .rounded(px(12.))
        .bg(cx.theme().group_box)
        .border_1()
        .border_color(cx.theme().border)
}

pub fn section_title(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().foreground)
        .child(text.into())
}

pub fn badge(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .px_2()
        .py_0p5()
        .rounded(px(6.))
        .bg(cx.theme().muted)
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

pub fn color_swatch(hex: String, cx: &mut Context<BackPaintApp>) -> impl IntoElement + use<> {
    let rgb = parse_hex_color(&hex).unwrap_or((80, 90, 110));
    let (h, s, l) = rgb_to_hsl(rgb.0, rgb.1, rgb.2);
    let color = hsla(h, s, l, 1.0);
    let label = hex.clone();
    let copy_hex = hex.clone();
    let toast_hex = hex.clone();

    h_flex()
        .id(SharedString::from(format!("swatch_{hex}")))
        .cursor_pointer()
        .items_center()
        .gap_1p5()
        .px_2p5()
        .py_1()
        .rounded(px(8.))
        .bg(cx.theme().muted)
        .border_1()
        .border_color(cx.theme().border)
        .hover(|st| st.border_color(cx.theme().primary))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copy_hex.clone()));
            this.notify_copied(&toast_hex, cx);
        }))
        .child(
            div()
                .w(px(14.))
                .h(px(14.))
                .rounded(px(4.))
                .bg(color)
                .border_1()
                .border_color(cx.theme().border),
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
