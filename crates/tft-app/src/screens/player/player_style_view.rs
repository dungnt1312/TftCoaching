//! "Thẻ Người Chơi" pills and "Phong Cách Chơi" slider rows of the player page, drawn from
//! `tft_core::player_style_tags` (pure data → coloured elements).

use crate::design_tokens::{text_size, tokens};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::player_style_tags::{PlayStyle, PlayerStyle, TagTone};

const DOT_PX: f32 = 10.;

fn tone_color(tone: TagTone, cx: &App) -> Hsla {
    let tk = tokens(cx);
    match tone {
        TagTone::Good => rgb(0x2fa866).into(),
        TagTone::Warn => rgb(0xe8833a).into(),
        TagTone::Fire => rgb(0xf0502a).into(),
        TagTone::Neutral => tk.text_secondary,
    }
}

fn faded(mut color: Hsla, alpha: f32) -> Hsla {
    color.a = alpha;
    color
}

/// Wrapping row of coloured pills; a hint when there is nothing to say yet.
pub(crate) fn render_style_tags(style: &PlayerStyle, cx: &App) -> Div {
    let tk = tokens(cx);
    if style.tags.is_empty() {
        return div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Chưa đủ trận để đánh giá.");
    }
    h_flex().flex_wrap().gap(px(6.)).children(style.tags.iter().map(|tag| {
        let color = tone_color(tag.tone, cx);
        let text = if tag.tone == TagTone::Fire { format!("🔥 {}", tag.text) } else { tag.text.clone() };
        div()
            .px(px(10.))
            .py(px(3.))
            .rounded(px(999.))
            .border_1()
            .border_color(faded(color, 0.55))
            .bg(faded(color, 0.14))
            .text_color(color)
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text)
    }))
}

/// One slider row: labels on both ends, a thin track and a dot at `position` (0 = left label).
fn slider_row(left: &str, right: &str, position: f32, cx: &App) -> Div {
    let tk = tokens(cx);
    let label = |text: &str| div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(text.to_string());
    let track = div()
        .relative()
        .h(px(DOT_PX))
        .w_full()
        .child(div().absolute().top(px(DOT_PX / 2. - 1.5)).w_full().h(px(3.)).rounded(px(2.)).bg(tk.fill_pressed))
        .child(div().absolute().left(relative(position.clamp(0., 1.))).ml(px(-DOT_PX / 2.)).size(px(DOT_PX)).rounded(px(DOT_PX)).bg(tk.fb_blue));
    v_flex().gap(px(3.)).child(h_flex().justify_between().child(label(left)).child(label(right))).child(track)
}

/// The three MetaTFT playstyle sliders.
pub(crate) fn render_style_sliders(style: &PlayStyle, cx: &App) -> Div {
    v_flex()
        .gap(px(10.))
        .child(slider_row("Linh Hoạt", "Ép Bài", style.forcing, cx))
        .child(slider_row("Đỡ Đòn", "Sát Thương", style.damage, cx))
        .child(slider_row("STVL", "STPT", style.ap, cx))
}
