//! Page layout of "Đội hình": header, compact filter row, optional filter panel + active chips and
//! the scrolling list of comp rows (a row opens the comp's "Triển khai" modal).

use crate::comp_view_parts::no_results;
use crate::design_tokens::tokens;
use crate::screens::comps_screen::CompsScreen;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;

impl Render for CompsScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        if std::mem::take(&mut self.clear_search) {
            self.search.update(cx, |input, cx| input.set_value("", window, cx));
        }
        // Dev aid (screenshots): TFT_COMPS_QUERY=<text> types into the "Lọc đội hình" box once.
        if !self.dev_query_done {
            self.dev_query_done = true;
            if let Ok(q) = std::env::var("TFT_COMPS_QUERY") {
                self.search.update(cx, |input, cx| input.set_value(q, window, cx));
            }
            // TFT_COMPS_FILTER_QUERY=<text>: the same for the search box inside the "Bộ lọc" panel.
            if let Ok(q) = std::env::var("TFT_COMPS_FILTER_QUERY") {
                self.filter_search.update(cx, |input, cx| input.set_value(q, window, cx));
            }
        }
        let Some(snapshot) = self.snapshot.clone() else {
            return div().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu đội hình...").into_any_element();
        };
        // "Đội hình của tôi": header + tabs + saved teams; the meta list's state stays untouched.
        if self.tab == super::my_comps_tab::CompsTab::Mine {
            return v_flex()
                .size_full()
                .min_w_0()
                .min_h_0()
                .gap(px(10.))
                .child(self.render_page_header(&snapshot, cx))
                .child(self.render_tab_strip(cx))
                .child(self.render_my_comps(&snapshot, cx))
                .into_any_element();
        }
        if std::mem::take(&mut self.focus_search_pending) {
            self.focus_search_now(window, cx);
        }
        // The search box is the source of truth: re-filter whenever its text differs from the
        // query the list was built with (the input's Change event is not always delivered, e.g.
        // for programmatic set_value / IME), instead of relying on the event alone.
        let typed = tft_core::text_search::normalize(&self.search.read(cx).value());
        if typed != self.query {
            self.query = typed;
            self.rebuild_view();
            self.select_top_match(cx);
        }
        self.refresh_search_dropdown(&snapshot);
        // Same for the panel's own search box.
        self.filter_query = tft_core::text_search::normalize(&self.filter_search.read(cx).value());

        let area_width = self.area_width.get();
        let measured = self.area_width.clone();
        let items: Vec<Div> = self.view.iter().map(|&i| self.render_comp_item(&snapshot, i, area_width, cx)).collect();
        let empty = items.is_empty();
        // Everything around the choices plus one comp row takes about 620px; they get the rest, so
        // the open panel never pushes the list out of a low window.
        let tiles_max_h = (f32::from(window.viewport_size().height) - 620.).clamp(110., 320.);
        let raw_query = self.search.read(cx).value();
        v_flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .gap(px(10.))
            .child(self.render_page_header(&snapshot, cx))
            .child(self.render_tab_strip(cx))
            .child(self.render_filter_toolbar(cx))
            .when(self.filters_open, |d| d.child(self.render_filter_panel(&snapshot, tiles_max_h, cx)))
            .children(self.render_active_filters(&snapshot, cx))
            .child(
                // List area.
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_flex()
                            .id("comps-list")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.list_scroll)
                            .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                            .gap(px(8.))
                            .children(items)
                            .when(empty, |d| d.child(no_results("đội hình", &raw_query, cx))),
                    )
                    // Scrollbar on the non-scrolling parent so the thumb stays put while the list scrolls.
                    .vertical_scrollbar(&self.list_scroll)
                    // Measures the list area (one-line vs two-line rows); repaints when it changes.
                    .child(canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let w = f32::from(bounds.size.width);
                            if (measured.get() - w).abs() > 1. {
                                measured.set(w);
                                window.refresh();
                            }
                        },
                    ).absolute().size_full()),
            )
            .into_any_element()
    }
}
