//! Tabs of the champion detail view besides the builds / items tables: "Vị trí" (bigger hex heat
//! map), "Đội hình" (meta comps using the champion → game plan) and "Xu hướng" (per day).

use super::UnitDetailView;
use super::widgets::{card_title, delta_color, hex_heat_map, muted};
use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::tier_badge;
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct, pct1};
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use crate::ui::ui_table_sort::{SortCol, SortValue, SortableTables as _, sort_head};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_quick_filter::CompQuickFilter;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};
use tft_core::unit_detail_stats::UnitDetailData;

/// Comps listed in the "Đội hình" tab.
const MAX_COMPS: usize = 20;
/// Hottest cells listed under the big heat map.
const TOP_CELLS: usize = 5;
const TREND_TABLE: &str = "ud-trend";

impl UnitDetailView {
    /// Meta comps that field this champion, best average placement first.
    pub(super) fn comps_using<'a>(&self, snapshot: &'a MetaSnapshot) -> Vec<&'a MetaComp> {
        let mut comps: Vec<&MetaComp> = snapshot.comps.iter().filter(|c| c.units.iter().any(|u| *u == self.unit)).collect();
        comps.sort_by(|a, b| a.stats.avg_place.total_cmp(&b.stats.avg_place));
        comps.truncate(MAX_COMPS);
        comps
    }

    pub(super) fn position_panel(&self, snapshot: &MetaSnapshot, data: Option<&UnitDetailData>, cx: &App) -> Div {
        let Some(d) = data.filter(|d| !d.cells.is_empty()) else { return v_flex().child(muted("Chưa có dữ liệu vị trí.", cx)) };
        let total: u64 = d.cells.iter().map(|c| c.1).sum::<u64>().max(1);
        let top = d.cells.iter().take(TOP_CELLS).map(|(cell, n)| format!("ô {cell}: {}", pct1(*n as f64 / total as f64))).collect::<Vec<_>>().join(" · ");
        v_flex()
            .gap(px(10.))
            .items_center()
            .child(card_title(format!("Vị trí hay đứng của {}", snapshot.unit_name(&self.unit)), cx))
            .child(muted("↑ Hàng trước (đối diện đối thủ)", cx))
            .child(hex_heat_map(&d.cells, 48., true, cx))
            .child(muted("↓ Hàng sau", cx))
            .child(muted(format!("Nhiều nhất: {top}"), cx))
    }

    pub(super) fn comps_panel(&self, snapshot: &MetaSnapshot, cx: &App) -> Div {
        let tk = tokens(cx);
        let comps = self.comps_using(snapshot);
        let name = snapshot.unit_name(&self.unit);
        let filter = CompQuickFilter { units: vec![self.unit.clone()], ..Default::default() };
        let rows = comps.iter().map(|comp| {
            let comp_id = comp.id.clone();
            h_flex()
                .id(SharedString::from(format!("ud-comp-{}", comp.id)))
                .items_center()
                .gap(px(10.))
                .p(px(8.))
                .rounded(px(radius::MD))
                .border_1()
                .border_color(tk.border)
                .cursor_pointer()
                .hover(|s| s.bg(tk.hover))
                .on_click(move |_, _, cx| navigate(NavTarget::Comp(comp_id.clone()), cx))
                .child(tier_badge(comp.tier, 22., cx))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.))
                        .child(div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).child(comp.title.clone()))
                        .child(h_flex().flex_wrap().gap(px(3.)).children(comp.units.iter().map(|u| game_icon(snapshot, IconKind::Champion, u, 24., cx)))),
                )
                .child(
                    v_flex()
                        .flex_none()
                        .items_end()
                        .text_size(px(text_size::micro()))
                        .text_color(tk.text_secondary)
                        .child(div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).text_color(tk.text).child(avg_place(comp.stats.avg_place)))
                        .child(format!("Top 4 {}", pct(comp.stats.top4))),
                )
        });
        v_flex()
            .gap(px(8.))
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(card_title(format!("Đội hình dùng {name} ({})", comps.len()), cx))
                    .child(
                        ui_button("ud-comps-filter", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
                            .child(crate::ui::ui_button::button_icon("layers", 13.)).child("Đội hình dùng tướng này")
                            .on_click(move |_, _, cx| navigate(NavTarget::CompsFiltered(filter.clone()), cx)),
                    ),
            )
            .child(muted("Bấm để xem cách triển khai · xếp theo hạng TB", cx))
            .children(rows)
            .when(comps.is_empty(), |d| d.child(muted("Chưa có đội hình meta nào dùng tướng này.", cx)))
    }

    pub(super) fn trends_panel(&self, data: Option<&UnitDetailData>, loading: bool, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let Some(d) = data.filter(|d| !d.trend.is_empty()) else { return v_flex().child(muted(if loading { "Đang tải…" } else { "Chưa có dữ liệu xu hướng." }, cx)) };
        let head = |w: f32, t: &'static str, col: SortCol| sort_head(self, TREND_TABLE, col, t, cx).w(px(w)).flex_none().justify_end();
        let sorted = self.table_sorts().sorted(TREND_TABLE, &d.trend, |p, col| match col {
            SortCol::Avg => p.avg_place.into(),
            SortCol::Play => p.pick_rate.into(),
            SortCol::Games => (p.games as f64).into(),
            _ => SortValue::Num(p.day as f64),
        });
        let rows = sorted.into_iter().map(|p| {
            h_flex()
                .items_center()
                .gap(px(10.))
                .px(px(8.))
                .py(px(3.))
                .child(div().w(px(130.)).flex_none().text_size(px(text_size::caption())).child(format!("{} · {} ngày trước", p.patch, p.day)))
                // Longer bar = better (lower) average placement; 1.0 fills it, 4.5 (an average unit) is empty.
                .child(div().flex_1().h(px(10.)).rounded(px(3.)).bg(tk.fill_secondary).child(div().h_full().w(relative(((4.5 - p.avg_place) / 3.5).clamp(0.02, 1.) as f32)).rounded(px(3.)).bg(tk.fb_blue)))
                .child(div().w(px(60.)).flex_none().text_right().text_size(px(text_size::body())).text_color(delta_color(p.avg_place - 4.3, cx)).child(avg_place(p.avg_place)))
                .child(div().w(px(60.)).flex_none().text_right().text_size(px(text_size::body())).child(format!("{:.2}", p.pick_rate)))
                .child(div().w(px(60.)).flex_none().text_right().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(fmt_games(p.games as f64)))
        });
        v_flex()
            .gap(px(2.))
            .child(
                h_flex()
                    .gap(px(10.))
                    .px(px(8.))
                    .pb(px(4.))
                    .text_size(px(text_size::caption()))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(div().w(px(130.)).flex_none().flex().child(sort_head(self, TREND_TABLE, SortCol::Name, "Ngày", cx)))
                    .child(div().flex_1())
                    .child(head(60., "Hạng TB", SortCol::Avg))
                    .child(head(60., "Tỉ lệ chọn", SortCol::Play))
                    .child(head(60., "Số trận", SortCol::Games)),
            )
            .children(rows)
    }
}
