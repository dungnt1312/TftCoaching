//! The single compact filter row under the header (MetaTFT layout): "Bộ lọc" (opens the
//! quick-filter panel), the data dropdowns (Chế độ / Patch / Số ngày / Rank, see
//! `data_filter_row`), "Tình huống" toggle, result count, "Sắp xếp" dropdown with its direction
//! arrow and the "Lọc đội hình" search box.

use super::filter_chip_widgets::chip;
use super::list_model::SortKey;
use super::quick_filter_state::active_count;
use crate::design_tokens::{text_size, tokens};
use crate::screens::comps_screen::CompsScreen;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

impl CompsScreen {
    /// Search input + suggestion dropdown. Keys are captured before the input's own handling:
    /// - dropdown showing: Up/Down move its highlight, Enter applies the highlighted row, Esc closes it first
    /// - otherwise Up/Down step through the list, Esc closes sort list, then data menu
    /// - Backspace in an empty box removes the last entity chip
    fn render_search(&self, cx: &mut Context<Self>) -> Div {
        let Some(snapshot) = self.snapshot.clone() else { return div() };
        self.render_search_with_dropdown(&snapshot, cx).capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
            let k = &ev.keystroke;
            if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
                return;
            }
            let dropdown = this.search_dd.visible();
            match k.key.as_str() {
                "down" if dropdown => this.move_search_highlight(1, cx),
                "up" if dropdown => this.move_search_highlight(-1, cx),
                "enter" if dropdown && !k.modifiers.shift => {
                    let at = this.search_dd.highlight;
                    this.apply_search_row(at, window, cx)
                }
                "backspace" if this.search.read(cx).value().is_empty() && this.remove_last_entity_chip(cx) => {}
                "down" => this.move_selection(1, cx),
                "up" => this.move_selection(-1, cx),
                // Esc closes the innermost thing first: suggestions, sort list, then data dropdown.
                "escape" if this.close_topmost_layer(cx) => {}
                _ => return,
            }
            cx.stop_propagation();
        }))
    }

    /// "Sắp xếp: Hạng TB ▾"; opened, it lists the four keys in place of the current value.
    fn render_sort_dropdown(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let mut row = h_flex().flex_none().items_center().gap(px(4.)).on_mouse_down_out(cx.listener(|this, _, _, cx| {
            if this.sort_open {
                this.sort_open = false;
                cx.notify();
            }
        })).child(div().mr(px(2.)).text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Sắp xếp:"));
        if self.sort_open {
            row = row.children(SortKey::ALL.map(|key| {
                chip(SharedString::from(format!("comp-sort-{}", key.label())), key.label(), self.sort == key, cx).on_click(cx.listener(move |this, _, _, cx| {
                    this.sort = key;
                    this.sort_open = false;
                    this.rebuild_view();
                    cx.notify();
                }))
            }));
        } else {
            row = row.child(chip("comp-sort-current", self.sort.label(), false, cx).child(crate::ui::ui_button::button_icon("chevron-down", 12.)).on_click(cx.listener(|this, _, _, cx| {
                this.sort_open = true;
                cx.notify();
            })));
        }
        let ascending = (self.sort == SortKey::AvgPlace) != self.sort_reversed;
        let tip: SharedString = if self.sort_reversed { "Đang xếp kém nhất trước: bấm để đảo lại".into() } else { "Đang xếp tốt nhất trước: bấm để đảo chiều".into() };
        row.child(
            chip("comp-sort-direction", "", self.sort_reversed, cx)
                .child(crate::ui::ui_button::button_icon(if ascending { "chevron-up" } else { "chevron-down" }, 13.))
                .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.sort_reversed = !this.sort_reversed;
                    this.rebuild_view();
                    cx.notify();
                })),
        )
    }

    pub(crate) fn render_filter_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let active = active_count(&self.quick);
        let filter_label = match (self.filters_open, active) {
            (_, 0) => "Bộ lọc".to_string(),
            (_, n) => format!("Bộ lọc ({n})"),
        };
        let hidden = self.snapshot.as_ref().map_or(0, |s| s.comps.iter().filter(|c| c.situational).count());
        let situational = if self.show_situational { "Tình huống".to_string() } else { format!("+{hidden} tình huống") };
        // Row 1: the search bar (MetaTFT's main entry point) with sorting on the right;
        // row 2: filter chips and the result count.
        let search_row = h_flex().flex_none().items_center().gap(px(12.)).child(self.render_search(cx)).child(div().flex_1()).child(self.render_sort_dropdown(cx));
        let chips_row = h_flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(6.))
            .child(chip("comps-filters-toggle", filter_label, self.filters_open || active > 0, cx).child(crate::ui::ui_button::button_icon(if self.filters_open { "chevron-up" } else { "chevron-down" }, 12.)).on_click(cx.listener(|this, _, _, cx| {
                this.filters_open = !this.filters_open;
                cx.notify();
            })))
            .child(self.render_data_filters(cx))
            .child(chip("comp-situational", situational, self.show_situational, cx).when(self.show_situational, |c| c.child(crate::ui::ui_button::button_icon("close", 11.))).on_click(cx.listener(|this, _, _, cx| {
                this.show_situational = !this.show_situational;
                this.rebuild_view();
                cx.notify();
            })))
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(format!("{} đội hình", self.view.len())));
        v_flex().flex_none().gap(px(8.)).child(search_row).child(chips_row)
    }
}
