//! "Bộ trang bị" (full item sets of the query's first unit; click = pin those items on it) and
//! "Đội hình đầy đủ" (exact boards of N units with their active traits; N picked with 6-11
//! toggles), like MetaTFT Explorer's Builds / Comps tabs. Both lists: most played first, Hạng TB
//! coloured against the query's own average.

use super::super::ExplorerScreen;
use super::explorer_tables::{stat_cells, stat_value};
use crate::comp_view_parts::{hover_card, trait_count_badge, trait_unit_count};
use crate::design_tokens::{radius, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_layout::toggle_button;
use crate::ui::ui_table_sort::SortableTables as _;
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_builds_comps::{BuildRow, COMP_SIZES, ExactCompRow};
use tft_core::metatft_explorer_result::ExplorerResult;

/// Traits shown per comp row (highest unit counts first).
const MAX_COMP_TRAITS: usize = 7;
const BUILDS_TABLE: &str = "explorer-table-builds";
const COMPS_TABLE: &str = "explorer-table-exact-comps";

impl ExplorerScreen {
    /// Builds table, only when the query has a unit (the API needs one).
    pub(crate) fn render_builds_table(&self, snapshot: &MetaSnapshot, result: &ExplorerResult, cx: &mut Context<Self>) -> Option<Div> {
        let unit = result.items_on.clone()?;
        let sorted = self.table_sorts().sorted(BUILDS_TABLE, &result.builds, |b, col| stat_value(&b.stats, col));
        let rows = sorted.into_iter().enumerate().map(|(i, b)| self.render_build_row(i, &unit, b, result, snapshot, cx).into_any_element()).collect();
        let title = format!("Bộ trang bị của {}", snapshot.unit_name(&unit));
        Some(self.table_card(title, None, "Bấm để thêm cả bộ vào điều kiện", BUILDS_TABLE, rows, cx))
    }

    fn render_build_row(&self, index: usize, unit: &str, build: &BuildRow, result: &ExplorerResult, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let (unit, items) = (unit.to_string(), build.items.clone());
        h_flex()
            .id(SharedString::from(format!("explorer-build-{index}")))
            .items_center()
            .gap(px(6.))
            .px(px(6.))
            .py(px(3.))
            .rounded(px(radius::MD))
            .cursor_pointer()
            .hover(|s| s.bg(tk.hover))
            .child(h_flex().flex_1().min_w_0().items_center().gap(px(4.)).children(build.items.iter().enumerate().map(|(slot, item)| {
                hover_card(SharedString::from(format!("explorer-build-{index}-{slot}")), IconKind::Item, item, game_icon(snapshot, IconKind::Item, item, 26., cx))
            })))
            .children(stat_cells(&build.stats, result.stats.avg_place, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.add_build(&unit, &items, cx)))
    }

    /// Exact comps table with the board-size toggles.
    pub(crate) fn render_exact_comps_table(&self, snapshot: &MetaSnapshot, result: &ExplorerResult, cx: &mut Context<Self>) -> Div {
        let toolbar = h_flex().gap(px(4.)).children(COMP_SIZES.map(|n| {
            toggle_button(SharedString::from(format!("explorer-comp-size-{n}")), format!("{n} tướng"), n == self.options.comp_size, false, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.set_comp_size(n, cx)))
        }));
        let sorted = self.table_sorts().sorted(COMPS_TABLE, &result.exact_comps, |c, col| stat_value(&c.stats, col));
        let rows = sorted.into_iter().enumerate().map(|(i, c)| render_comp_row(i, c, result, snapshot, cx).into_any_element()).collect();
        let title = format!("Đội hình đầy đủ ({} tướng)", result.comp_size);
        self.table_card(title, Some(toolbar), "Đúng các tướng này trên bàn cuối trận", COMPS_TABLE, rows, cx).min_w(px(640.))
    }
}

fn render_comp_row(index: usize, comp: &ExactCompRow, result: &ExplorerResult, snapshot: &MetaSnapshot, cx: &App) -> Div {
    let mut traits: Vec<&(String, u8)> = comp.traits.iter().filter(|(id, _)| snapshot.traits.contains_key(id)).collect();
    traits.sort_by_key(|(id, tier)| std::cmp::Reverse(trait_unit_count(snapshot, id, *tier)));
    h_flex()
        .items_center()
        .gap(px(6.))
        .px(px(6.))
        .py(px(4.))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .flex_wrap()
                .items_center()
                .gap(px(3.))
                .children(comp.units.iter().enumerate().map(|(slot, unit)| {
                    hover_card(SharedString::from(format!("explorer-xcomp-{index}-{slot}")), IconKind::Champion, unit, game_icon(snapshot, IconKind::Champion, unit, 28., cx))
                }))
                .child(div().w(px(6.)))
                .children(traits.into_iter().take(MAX_COMP_TRAITS).map(|(id, tier)| trait_count_badge(snapshot, id, *tier, cx))),
        )
        .children(stat_cells(&comp.stats, result.stats.avg_place, cx))
}
