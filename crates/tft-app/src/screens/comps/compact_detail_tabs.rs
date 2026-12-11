//! Compact comp detail for the in-game pinned window (MetaTFT's pinned comp overlay, expanded):
//! four tabs "Lên cấp" (early / per-level boards with their win rate or avg place), "Trang bị",
//! "Tộc/Hệ" and "Số liệu", drawn with the same pieces as the "Triển khai" modal.

use super::comp_detail_view::CompDetailView;
use super::detail_widgets::muted;
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct};
use crate::ui::ui_layout::{underline_tab, underline_tab_strip};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_details::CompDetails;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompactTab {
    Levels,
    Items,
    Traits,
    Stats,
}

impl CompactTab {
    pub const ALL: [CompactTab; 4] = [CompactTab::Levels, CompactTab::Items, CompactTab::Traits, CompactTab::Stats];

    fn label(self) -> &'static str {
        match self {
            CompactTab::Levels => "Lên cấp",
            CompactTab::Items => "Trang bị",
            CompactTab::Traits => "Tộc/Hệ",
            CompactTab::Stats => "Số liệu",
        }
    }
}

/// "Hạng TB 4.21" style tile for the stats tab.
fn kpi(label: &str, value: String, cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex()
        .flex_1()
        .items_center()
        .py(px(6.))
        .rounded(px(radius::MD))
        .bg(tk.fill_secondary)
        .child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).child(value))
        .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(label.to_string()))
}

impl CompDetailView {
    /// Tab strip + active tab of the compact detail (loading / error states as in the modal).
    pub(crate) fn render_compact(&self, snapshot: &MetaSnapshot, comp: &MetaComp, cx: &mut Context<Self>) -> Div {
        let strip = underline_tab_strip(cx).children(CompactTab::ALL.into_iter().enumerate().map(|(i, tab)| {
            underline_tab(SharedString::from(format!("compact-tab-{i}")), tab.label(), self.compact_tab == tab, cx).on_click(cx.listener(move |this, _, _, cx| {
                this.compact_tab = tab;
                cx.notify();
            }))
        }));
        let body = match self.details.clone() {
            Some(d) => match self.compact_tab {
                CompactTab::Levels => self.render_board_column(snapshot, comp, &d, cx),
                CompactTab::Items => self.render_units_tab(snapshot, comp, &d, cx),
                CompactTab::Traits => v_flex()
                    .flex_none()
                    .children(self.traits_section(snapshot, &d, cx))
                    .when(d.traits.is_empty(), |b| b.child(muted("Chưa có dữ liệu tộc hệ cho đội hình này.", cx))),
                CompactTab::Stats => self.compact_stats(comp, &d, cx),
            },
            // Loading / failed: same states (and "Thử lại") as the modal.
            None => self.render_tab_body(snapshot, comp, cx),
        };
        v_flex().gap(px(8.)).child(strip).child(body)
    }

    fn compact_stats(&self, comp: &MetaComp, d: &CompDetails, cx: &App) -> Div {
        let s = &comp.stats;
        v_flex()
            .flex_none()
            .gap(px(14.))
            .child(
                h_flex()
                    .gap(px(6.))
                    .child(kpi("Hạng TB", avg_place(s.avg_place), cx))
                    .child(kpi("Top 4", pct(s.top4), cx))
                    .child(kpi("Thắng", pct(s.win), cx))
                    .child(kpi("Số trận", fmt_games(s.games), cx)),
            )
            .children(self.stats_sections(comp, d, cx))
    }
}
