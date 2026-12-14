//! "Theo mốc": one row per breakpoint plus "Mọi mốc", with the snapshot's stats (the same numbers
//! as the "Tộc / Hệ" page). Clicking a row picks the breakpoint of the unit / item cards.

use super::TraitDetailView;
use crate::comp_view_parts::trait_unit_count;
use crate::design_tokens::{radius, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct1};
use crate::ui::ui_table_sort::{SortCol, SortValue, SortableTables as _, sort_captions};
use crate::unit_detail_view::widgets::{card, card_title, muted, num_cell};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::{CompStats, MetaSnapshot, TraitStat};
use tft_core::trait_detail_stats::all_breakpoints;

const TABLE: &str = "tdv-breakpoints";
const COLS: [(f32, &str, SortCol); 5] =
    [(60., "Hạng TB", SortCol::Avg), (60., "Top 4", SortCol::Top4), (60., "Nhất", SortCol::Win), (70., "Tỉ lệ chơi", SortCol::Play), (70., "Số trận", SortCol::Games)];

impl TraitDetailView {
    fn breakpoint_row(&self, tier: Option<u8>, label: String, stats: &CompStats, play_rate: f64, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let active = self.tier == tier;
        h_flex()
            .id(("tdv-tier", tier.unwrap_or(0) as usize))
            .items_center()
            .gap(px(6.))
            .py(px(4.))
            .rounded(px(radius::MD))
            .cursor_pointer()
            .when(active, |d| d.bg(tk.selected))
            .hover(|s| s.bg(tk.hover))
            .on_click(cx.listener(move |this, _, _, cx| this.select_tier(tier, cx)))
            .child(div().flex_1().min_w_0().pl(px(8.)).truncate().font_weight(FontWeight::SEMIBOLD).text_color(if active { tk.accent_text } else { tk.text }).child(label))
            .child(num_cell(COLS[0].0, avg_place(stats.avg_place), tk.text))
            .child(num_cell(COLS[1].0, pct1(stats.top4), tk.text))
            .child(num_cell(COLS[2].0, pct1(stats.win), tk.text))
            .child(num_cell(COLS[3].0, pct1(play_rate), tk.text))
            .child(num_cell(COLS[4].0, fmt_games(stats.games), tk.text_secondary))
    }

    pub(super) fn breakpoints_card(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let mut tiers: Vec<&TraitStat> = snapshot.trait_stats.iter().filter(|t| t.id == self.trait_id).collect();
        tiers.sort_by_key(|t| t.tier);
        let c = card(cx).w_full().child(card_title("Theo mốc", cx));
        let Some((all, play_rate)) = all_breakpoints(tiers.iter().copied()) else {
            return c.child(muted("Chưa có dữ liệu trận.", cx));
        };
        // "Mọi mốc" sums the others up, so it stays on top whatever the order.
        let sorted = self.table_sorts().sorted(TABLE, tiers.iter().copied(), |t, col| match col {
            SortCol::Avg => t.stats.avg_place.into(),
            SortCol::Top4 => t.stats.top4.into(),
            SortCol::Win => t.stats.win.into(),
            SortCol::Play => t.play_rate.into(),
            SortCol::Games => t.stats.games.into(),
            _ => SortValue::Num(t.tier as f64),
        });
        let mut rows = vec![self.breakpoint_row(None, "Mọi mốc".into(), &all, play_rate, cx)];
        rows.extend(sorted.into_iter().map(|t| self.breakpoint_row(Some(t.tier), format!("{} tướng", trait_unit_count(snapshot, &t.id, t.tier)), &t.stats, t.play_rate, cx)));
        c.child(sort_captions(self, TABLE, "Mốc", &COLS, cx).pl(px(8.))).children(rows).child(muted("Bấm một mốc để xem tướng và trang bị của riêng mốc đó.", cx))
    }
}
