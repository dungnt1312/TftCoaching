//! Legacy `.ui-badge`, `Status`, `ProPill` skinned with Lens: no tinted pills — tone is carried by the
//! text colour on `fill-secondary` (Lens `Badge neutral` shape), counts use Lens count pills
//! (`badge` red / `accent`, 16px compact, micro 11/600).

use crate::design_tokens::{text_size, tokens};
use gpui_kit::component::h_flex;
use gpui_kit::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
}

fn tone_color(tone: Tone, cx: &App) -> Hsla {
    let tk = tokens(cx);
    match tone {
        Tone::Neutral => tk.text,
        Tone::Info => tk.accent_text,
        Tone::Success => tk.success,
        Tone::Warning => tk.warning,
        Tone::Danger => tk.danger,
    }
}

/// Status pill: 20px, padding 0 8, `fill-secondary`, micro 11/600 in the tone colour.
pub fn ui_badge(text: impl Into<SharedString>, tone: Tone, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .flex_none()
        .h(px(20.))
        .items_center()
        .gap(px(4.))
        .px(px(8.))
        .rounded_full()
        .bg(tk.fill_secondary)
        .text_color(tone_color(tone, cx))
        .text_size(px(text_size::micro()))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// Lens count pill (`Badge count`): `badge` red for alerts, `accent` otherwise; 16px compact.
pub fn ui_count_badge(count: usize, alert: bool, cx: &App) -> Div {
    let tk = tokens(cx);
    div()
        .flex()
        .flex_none()
        .min_w(px(16.))
        .h(px(16.))
        .px(px(5.))
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(if alert { tk.badge } else { tk.fb_blue })
        .text_color(tk.white)
        .text_size(px(10.5))
        .line_height(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(if count > 99 { "99+".to_string() } else { count.to_string() })
}

/// `<Status tone>`: 7px dot in the tone colour + caption `ink-muted`.
pub fn ui_status(text: impl Into<SharedString>, tone: Tone, cx: &App) -> Div {
    let tk = tokens(cx);
    let dot = if tone == Tone::Neutral { tk.text_secondary } else { tone_color(tone, cx) };
    h_flex()
        .items_center()
        .gap(px(6.))
        .text_color(tk.text_secondary)
        .text_size(px(text_size::caption()))
        .child(div().flex_none().size(px(7.)).rounded_full().bg(dot))
        .child(text.into())
}

/// `<ProPill>`: plan name, micro 11/600 `ink` on `fill-secondary`.
pub fn ui_pro_pill(text: impl Into<SharedString>, cx: &App) -> Div {
    let tk = tokens(cx);
    div()
        .flex_none()
        .ml(px(4.))
        .px(px(6.))
        .py(px(1.))
        .rounded_full()
        .bg(tk.fill_secondary)
        .text_color(tk.text)
        .text_size(px(text_size::micro()))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}
