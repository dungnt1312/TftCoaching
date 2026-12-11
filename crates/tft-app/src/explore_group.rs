//! "Khám phá" page: one sidebar entry with three tabs, each an existing screen.
//! - "Thống kê tổ hợp": the Explorer screen (`Page::Explorer`).
//! - "Biến động meta": comps going up / down (`Page::MetaShift`).
//! - "Công cụ": roll odds, XP, shop odds (`Page::Tools`).
//! The tabs stay real pages (prefs, Ctrl+K, links and Alt+← work unchanged); only the sidebar shows
//! them as one entry (`Page::sidebar_entry`), and this wrapper draws the shared title + tab strip.

use crate::app_navigation::{NavTarget, Page, navigate};
use crate::design_tokens::{text_size, tokens};
use crate::ui::ui_layout::{PAGE_HEADER_GAP, page_header};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Title row + underline tabs + the active tab's screen.
pub fn render_explore_group(page: Page, body: AnyElement, cx: &App) -> AnyElement {
    let tk = tokens(cx);
    let tabs = h_flex().flex_none().border_b_1().border_color(tk.border).children(Page::EXPLORE_TABS.into_iter().map(|tab| {
        let active = tab == page;
        h_flex()
            .id(SharedString::from(format!("explore-tab-{}", tab.key())))
            .flex_none()
            .gap(px(6.))
            .items_center()
            .px(px(14.))
            .py(px(8.))
            .border_b_2()
            .border_color(if active { tk.accent_text } else { transparent_black() })
            .text_size(px(text_size::body()))
            .when(active, |d| d.font_weight(FontWeight::SEMIBOLD).text_color(tk.text))
            .when(!active, |d| d.text_color(tk.text_secondary).hover(|h| h.text_color(tk.text)))
            .cursor_pointer()
            .child(crate::ui::ui_button::button_icon(tab.icon_name(), 14.))
            .child(tab.explore_tab_label())
            .on_click(move |_, _, cx| navigate(NavTarget::Page(tab), cx))
    }));
    v_flex()
        .size_full()
        .min_h_0()
        .child(page_header("Khám phá", Some(page.explore_tab_hint().into()), cx).mb(px(PAGE_HEADER_GAP)))
        .child(tabs)
        .child(div().flex_1().min_h_0().pt(px(12.)).child(body))
        .into_any_element()
}
