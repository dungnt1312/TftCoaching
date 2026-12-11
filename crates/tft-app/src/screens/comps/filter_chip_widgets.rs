//! Small outlined chips shared by the filter toolbar and the quick-filter panel.

use crate::design_tokens::{radius, text_size, tokens};
use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder as _;

/// 24px outlined text chip; accent border + text + tinted fill when `active`.
pub fn chip(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool, cx: &App) -> Stateful<Div> {
    chip_with_icon(id, None, label, active, cx)
}

/// `chip` with a small leading image (rank emblem).
pub fn chip_with_icon(id: impl Into<ElementId>, icon: Option<Div>, label: impl Into<SharedString>, active: bool, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .h(px(24.))
        .px(px(9.))
        .rounded(px(radius::MD))
        .border_1()
        .border_color(if active { tk.accent_text } else { tk.border })
        .when(active, |d| d.bg(tk.selected))
        .text_size(px(text_size::caption()))
        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .text_color(if active { tk.accent_text } else { tk.text_secondary })
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|s| s.text_color(tk.text).bg(tk.hover))
        .gap(px(5.))
        .children(icon)
        .child(label.into())
}
