//! App layout standard shared by every page, so screens read as one product:
//! - `page_header`: one title row per page (title 20/bold, muted one-line subtitle, trailing
//!   controls). The root renders it for plain pages; pages with a richer header call it themselves.
//! - `ui_card`: the one bordered container (radius LG, 1px line, 14px padding, `surface`).
//! - `section_title`: heading inside a card or above a block (14/semibold + muted caption note).
//! - `toggle_button`: the one segmented / filter toggle (selected = accent fill, else secondary).
//! - `SCROLL_GUTTER`: right padding every scrolling list keeps free so the always-visible
//!   scrollbar thumb never covers the last column.

use super::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use crate::design_tokens::{radius, text_size, tokens};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Space kept free on the right of a scrolling area for the scrollbar thumb.
pub const SCROLL_GUTTER: f32 = 12.;

/// Row height of single-line data tables (items, traits, leaderboard); two-line rows are taller.
pub const TABLE_ROW_H: f32 = 40.;

/// Gap between the page header and the page body.
pub const PAGE_HEADER_GAP: f32 = 12.;

/// Title row of a page. Add trailing controls with `.child(..)`; the row wraps when narrow.
pub fn page_header(title: impl Into<SharedString>, subtitle: Option<SharedString>, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap_x(px(12.))
        .gap_y(px(6.))
        .min_h(px(28.))
        .child(div().flex_none().text_size(px(text_size::title())).line_height(px(26.)).font_weight(FontWeight::BOLD).text_color(tk.text).child(title.into()))
        .child(div().flex_1().min_w(px(80.)).truncate().text_size(px(text_size::caption())).text_color(tk.text_secondary).children(subtitle))
}

/// The standard bordered card.
pub fn ui_card(cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex().gap(px(10.)).p(px(14.)).rounded(px(radius::LG)).border_1().border_color(tk.border).bg(tk.surface)
}

/// Heading of a card / block, with an optional muted note after it.
pub fn section_title(title: impl Into<SharedString>, note: Option<SharedString>, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .flex_none()
        .items_baseline()
        .gap(px(8.))
        .child(div().flex_none().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).text_color(tk.text).child(title.into()))
        .children(note.map(|n| div().min_w_0().truncate().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(n)))
}

/// One tab of a MetaTFT-style underline tab strip (put several in an `h_flex` with a 1px bottom
/// border): plain text, the active one brighter with an accent line exactly as wide as its label. The
/// first label starts at the strip's left edge; the gap after a label belongs to its click area.
/// Add `.on_click`.
pub fn underline_tab(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    div()
        .id(id)
        .flex_none()
        .pr(px(22.))
        .whitespace_nowrap()
        .text_size(px(text_size::body()))
        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .text_color(if active { tk.text } else { tk.text_secondary })
        .cursor_pointer()
        .hover(|s| s.text_color(tk.text))
        .child(div().py(px(8.)).border_b_2().border_color(if active { tk.accent_text } else { transparent_black() }).child(label.into()))
}

/// Row holding `underline_tab`s: the strip's bottom line; trailing controls go on the right.
pub fn underline_tab_strip(cx: &App) -> Div {
    h_flex().flex_none().flex_wrap().items_end().border_b_1().border_color(tokens(cx).border)
}

/// One option of a single-choice group (tabs, regions, sort) or an on/off filter. `checkmark`
/// adds a small check icon while active (for on/off filters, where "selected" needs more than colour).
pub fn toggle_button(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool, checkmark: bool, cx: &App) -> Stateful<Div> {
    ui_button(id, if active { ButtonVariant::Selected } else { ButtonVariant::Secondary }, ButtonSize::Sm, false, false, cx)
        .when(active && checkmark, |b| b.child(button_icon("check", 13.)))
        .child(label.into())
}
