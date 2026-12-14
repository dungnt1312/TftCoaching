//! The one table every Explorer tab (but "Trận gần đây") uses: as wide as the page, as tall as its
//! rows, so the page itself is the only thing that scrolls. Clicking a unit / item / build / trait /
//! level row adds it to the query.

use super::super::ExplorerScreen;
use super::explorer_filter_search::LEVELS;
use super::explorer_stat_cells::{FREQ_W, STAT_W, change_cell, frequency_cell, place_heat, stat_cell};
use super::explorer_table_rows::{RowKind, TableRow};
use super::explorer_tabs::ExplorerTab;
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::{avg_place, pct1};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use crate::ui::ui_table_sort::{SortCol, sort_head};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_result::ExplorerResult;
use tft_core::metatft_explorer_splits::SplitKind;

const ROW_H: f32 = 46.;

/// Muted text in place of a table.
pub fn table_message(text: &str, cx: &App) -> Div {
    div().p(px(24.)).text_center().text_color(tokens(cx).text_secondary).child(text.to_string())
}

impl ExplorerScreen {
    pub(crate) fn render_table(&self, snapshot: &MetaSnapshot, result: &ExplorerResult, cx: &mut Context<Self>) -> Div {
        if self.tab.split().is_some_and(|split| split != result.split) {
            return table_message("Đang tải bảng này...", cx);
        }
        if self.tab == ExplorerTab::Builds && result.items_on.is_none() {
            return table_message("Thêm một tướng vào điều kiện để xem các bộ trang bị của tướng đó.", cx);
        }
        if result.missing.contains(&self.tab.missing_name()) {
            let retry = ui_button("ex-table-retry", ButtonVariant::Secondary, ButtonSize::Md, false, false, cx)
                .child(button_icon("refresh", 15.))
                .child("Thử lại")
                .on_click(cx.listener(|this, _, _, cx| this.fetch(std::time::Duration::ZERO, cx)));
            return v_flex().items_center().pb(px(16.)).child(table_message("Chưa tải được bảng này.", cx)).child(retry);
        }
        let rows = self.table_rows(snapshot, result);
        let shown: Vec<AnyElement> =
            rows.iter().take(self.shown_rows).enumerate().map(|(i, row)| self.render_table_row(i, row, result, snapshot, cx).into_any_element()).collect();
        v_flex()
            .child(self.render_table_head(result, cx))
            .children(shown)
            .when(rows.is_empty(), |d| d.child(table_message("Không có dòng nào khớp. Thử giảm số ván tối thiểu hoặc xoá ô tìm.", cx)))
            .children(self.render_show_more(rows.len(), cx))
    }

    /// "Hiện thêm" under a long list.
    pub(crate) fn render_show_more(&self, total: usize, cx: &mut Context<Self>) -> Option<Div> {
        let left = total.checked_sub(self.shown_rows).filter(|n| *n > 0)?;
        let step = self.tab.page_rows();
        let button = ui_button("ex-show-more", ButtonVariant::Secondary, ButtonSize::Md, false, false, cx)
            .child(button_icon("chevron-down", 15.))
            .child(format!("Hiện thêm ({left})"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.shown_rows += step;
                cx.notify();
            }));
        Some(h_flex().justify_center().p(px(10.)).child(button))
    }

    fn has_play_rate(&self) -> bool {
        matches!(self.tab, ExplorerTab::Server | ExplorerTab::Rank)
    }

    fn render_table_head(&self, result: &ExplorerResult, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let id = self.tab.table_id();
        let head = |text: &str, w: f32, col: SortCol| sort_head(self, id, col, text, cx).flex_none().w(relative(w)).justify_center();
        let first = match self.tab {
            ExplorerTab::Items if result.items_on.is_some() => "Tướng & trang bị",
            tab => tab.label(),
        };
        h_flex()
            .items_center()
            .h(px(40.))
            .px(px(8.))
            .border_b_1()
            .border_color(tk.border)
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::SEMIBOLD)
            .child(h_flex().flex_1().min_w_0().child(sort_head(self, id, SortCol::Name, first, cx)))
            .child(head("Hạng TB", STAT_W, SortCol::Avg))
            .child(head("± Hạng", STAT_W, SortCol::Change))
            .when(self.tab == ExplorerTab::Units, |d| d.child(head("So với thường", STAT_W, SortCol::MetaAvg)))
            .child(head("Top 4", STAT_W, SortCol::Top4))
            .child(head("Nhất", STAT_W, SortCol::Win))
            .child(head("Tần suất", FREQ_W, SortCol::Games))
            .when(self.has_play_rate(), |d| d.child(head("Tỉ lệ chơi", STAT_W, SortCol::Play)))
    }

    fn render_table_row(&self, index: usize, row: &TableRow, result: &ExplorerResult, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let s = &row.stats;
        let el = h_flex()
            .id(SharedString::from(format!("{}-row-{index}", self.tab.table_id())))
            .items_center()
            .min_h(px(ROW_H))
            .px(px(8.))
            .py(px(5.))
            .border_b_1()
            .border_color(tk.divider)
            .when(index % 2 == 1, |d| d.bg(tk.fill_secondary.opacity(0.45)))
            .text_size(px(text_size::body()))
            .child(div().flex_1().min_w_0().pr(px(8.)).child(self.render_row_label(index, row, result.items_on.as_deref(), snapshot, cx)))
            .child(stat_cell(avg_place(s.avg_place)).text_color(place_heat(s.avg_place)).font_weight(FontWeight::SEMIBOLD))
            .child(change_cell(row.change, cx))
            .when(self.tab == ExplorerTab::Units, |d| d.child(change_cell(row.delta, cx)))
            .child(stat_cell(pct1(s.top4)))
            .child(stat_cell(pct1(s.win)))
            .child(frequency_cell(s.games, row.share, cx))
            .when(self.has_play_rate(), |d| d.child(stat_cell(row.popularity.map_or("—".into(), |p| format!("{p:.2}")))));
        let clickable = |el: Stateful<Div>| el.cursor_pointer().hover(|s| s.bg(tk.hover));
        match &row.kind {
            RowKind::Unit(id) => {
                let id = id.to_string();
                clickable(el).on_click(cx.listener(move |this, _, _, cx| this.add_unit(&id, 1, cx)))
            }
            RowKind::Item(id) => {
                let (id, on) = (id.to_string(), result.items_on.clone());
                clickable(el).on_click(cx.listener(move |this, _, _, cx| {
                    // The old table stays up while the next query loads: its holder may be gone.
                    if this.query.main_unit() == on.as_deref() {
                        this.add_item(&id, on.as_deref(), cx);
                    }
                }))
            }
            // A trait row is one exact tier: pin exactly that tier.
            RowKind::Trait(id, tier) => {
                let (id, tier) = (id.to_string(), *tier);
                clickable(el).on_click(cx.listener(move |this, _, _, cx| this.add_trait(&id, tier, tier, cx)))
            }
            RowKind::Build(build) => {
                let Some(unit) = result.items_on.clone() else { return el };
                let items = build.items.clone();
                clickable(el).on_click(cx.listener(move |this, _, _, cx| {
                    if this.query.main_unit() == Some(unit.as_str()) {
                        this.add_build(&unit, &items, cx);
                    }
                }))
            }
            // Only the levels the filter card offers.
            RowKind::Split(split, SplitKind::Level) => match split.key.as_deref().and_then(|k| k.parse::<u8>().ok()).filter(|l| LEVELS.contains(l)) {
                Some(level) => clickable(el).on_click(cx.listener(move |this, _, _, cx| this.set_level(Some(level), cx))),
                None => el,
            },
            RowKind::Comp(_) | RowKind::Split(..) => el,
        }
    }
}
