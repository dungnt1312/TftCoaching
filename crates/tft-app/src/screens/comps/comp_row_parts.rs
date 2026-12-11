//! Small pieces of a comp row: levelling / difficulty chips, graded stat columns and the pin /
//! icon button.

use super::detail_widgets::{difficulty_color, levelling_label};
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, IconButtonVariant, button_icon, ui_icon_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_snapshot::Difficulty;

/// Outlined mini chip: `color` tints border + text.
fn outlined(color: Hsla) -> Div {
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(3.))
        .h(px(18.))
        .px(px(6.))
        .rounded(px(radius::MD))
        .border_1()
        .border_color(color.opacity(0.55))
        .text_size(px(text_size::micro()))
        .text_color(color)
        .whitespace_nowrap()
}

/// "↻ Reroll 6" (amber) or "⏫ Fast 8" (blue), by the levelling label.
pub fn levelling_chip(raw: &str, cx: &App) -> Div {
    let tk = tokens(cx);
    let label = levelling_label(raw);
    if label.starts_with("Fast") {
        outlined(tk.accent_text).child(button_icon("chevron-up", 11.)).child(label)
    } else {
        outlined(rgb(0xe0a422).into()).child(button_icon("refresh", 11.)).child(label)
    }
}

/// Coloured "Dễ" / "Trung bình" / "Khó".
pub fn difficulty_chip(level: Difficulty, cx: &App) -> Div {
    outlined(difficulty_color(level, cx)).child(level.label())
}

/// Green / amber / red by thresholds (`good`, `ok` on the value; `higher_better` flips them).
pub fn grade_color(value: f64, good: f64, ok: f64, higher_better: bool, cx: &App) -> Hsla {
    let tk = tokens(cx);
    let (is_good, is_ok) = if higher_better { (value >= good, value >= ok) } else { (value <= good, value <= ok) };
    if is_good {
        tk.success
    } else if is_ok {
        tk.warning
    } else {
        tk.danger
    }
}

/// Bold value over a muted caption, centred, fixed width.
pub fn stat_cell(label: &str, value: String, color: Option<Hsla>, width: f32, cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex()
        .flex_none()
        .w(px(width))
        .items_center()
        .gap(px(1.))
        .child(div().text_size(px(15.)).line_height(px(20.)).font_weight(FontWeight::BOLD).text_color(color.unwrap_or(tk.text)).child(value))
        .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).whitespace_nowrap().child(label.to_string()))
}

/// Pin / unpin icon button for the mini window (shared list in `pinned_comps_state`).
pub fn pin_icon_button(comp_id: &str, cx: &App) -> Stateful<Div> {
    use crate::pinned_comps_state::{is_pinned, toggle_pinned};
    use crate::pinned_comps_window::{HOTKEY_LABEL, MAX_PINNED};
    let pinned = is_pinned(comp_id, cx);
    let variant = if pinned { IconButtonVariant::Secondary } else { IconButtonVariant::Ghost };
    let tip: SharedString = if pinned {
        format!("Bỏ ghim khỏi cửa sổ mini ({HOTKEY_LABEL})").into()
    } else {
        format!("Ghim vào cửa sổ mini luôn nổi trên game — {HOTKEY_LABEL} để bật/tắt (tối đa {MAX_PINNED})").into()
    };
    let id = comp_id.to_string();
    ui_icon_button(SharedString::from(format!("comp-pin-{comp_id}")), "pushpin", variant, ButtonSize::Sm, false, false, cx)
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            toggle_pinned(&id, cx);
        })
}
