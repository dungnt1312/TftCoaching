//! "Chọn điều kiện" card at the top of the page, like MetaTFT's "Select Filters": one search box for
//! units, traits, items and levels (`explorer_filter_search`), then a card per condition
//! (`explorer_filter_cards`). Saved filter sets and "Xoá hết" sit in the title row.

use super::super::ExplorerScreen;
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use gpui_kit::component::input::Input;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;

impl ExplorerScreen {
    pub(crate) fn render_filter_panel(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let bookmarks = ui_button("ex-bookmarks", if self.bookmarks_open { ButtonVariant::Selected } else { ButtonVariant::Ghost }, ButtonSize::Sm, false, false, cx)
            .child(button_icon("bookmark", 13.))
            .child("Bộ lọc đã lưu")
            .on_click(cx.listener(|this, _, _, cx| this.toggle_bookmarks(cx)));
        let clear = ui_button("ex-clear", ButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
            .child(button_icon("trash", 13.))
            .child("Xoá hết")
            .on_click(cx.listener(|this, _, _, cx| this.clear_query(cx)));
        let cards = self.render_filter_cards(snapshot, cx);
        v_flex()
            .gap(px(10.))
            .p(px(12.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface_subtle)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().flex_1().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).child("Chọn điều kiện"))
                    .child(bookmarks)
                    .when(!self.query.is_empty(), |d| d.child(clear)),
            )
            .child(self.render_filter_search_box(snapshot, cx))
            .children(self.render_bookmarks_panel(snapshot, cx))
            .map(|d| match cards.is_empty() {
                true => d.child(
                    div().py(px(6.)).text_center().text_size(px(text_size::body())).text_color(tk.text_secondary).child("Chưa có điều kiện: đang xem toàn bộ trận. Tìm ở ô trên hoặc bấm một dòng trong bảng để thêm."),
                ),
                false => d.child(h_flex().items_stretch().flex_wrap().gap(px(8.)).children(cards)),
            })
    }

    fn render_filter_search_box(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let input = h_flex()
            .id("explorer-search-box")
            .w_full()
            .h(px(36.))
            .items_center()
            .pl(px(10.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border)
            .bg(tk.fill_secondary)
            .child(div().flex_none().text_color(tk.text_secondary).child(button_icon("search", 14.)))
            .child(div().flex_1().min_w_0().child(Input::new(&self.search).appearance(false).h(px(34.)).px(px(8.))))
            .on_click(cx.listener(|this, _, _, cx| this.set_search_open(true, cx)));
        div()
            .relative()
            .child(input)
            .when(self.filter_search.open, |d| d.child(deferred(self.render_search_popup(snapshot, cx)).with_priority(10)))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.set_search_open(false, cx)))
    }
}
