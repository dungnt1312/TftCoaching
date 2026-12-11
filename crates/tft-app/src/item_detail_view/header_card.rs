//! Left card of the item detail: big icon + name, recipe, stat line, description, headline avg
//! place / pick rate with their change vs the previous patch, window totals and the comps link.

use super::ItemDetailView;
use crate::app_navigation::NavTarget;
use crate::comp_view_parts::link;
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct1};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::comps_screen::comps_link_button;
use crate::unit_detail_view::widgets::{card, delta_color, muted, signed};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_quick_filter::CompQuickFilter;
use tft_core::item_detail_stats::ItemDetailData;
use tft_core::meta_snapshot::{ItemKind, MetaSnapshot};

const HEADER_W: f32 = 300.;

/// Big number with a caption under it and, to its right, the signed change vs `vs_patch`.
fn headline(value: String, caption: &'static str, change: Option<(String, Hsla, String)>, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .items_center()
        .gap(px(10.))
        .child(v_flex().child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).child(value)).child(muted(caption, cx)))
        .when_some(change, |d, (text, color, vs)| {
            d.child(v_flex().child(div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).text_color(color).child(text)).child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(format!("so với {vs}"))))
        })
}

/// "Top 4 · 61.2%" pill of the window totals.
fn small_stat(label: &'static str, value: String, cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex().child(div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).child(value)).child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(label))
}

impl ItemDetailView {
    pub(super) fn header_card(&self, snapshot: &MetaSnapshot, data: Option<&ItemDetailData>, loading: bool, cx: &App) -> Div {
        let tk = tokens(cx);
        let id = &self.item;
        let info = snapshot.items.get(id);
        let kind = info.map_or(ItemKind::Other, |i| i.kind);
        let recipe = info.map(|i| i.recipe.clone()).unwrap_or_default();
        let desc = info.map(|i| i.desc.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| "Chưa có mô tả.".into());
        let stat_line = info.map(|i| i.stat_line.clone()).unwrap_or_default();

        let title = h_flex()
            .gap(px(10.))
            .items_center()
            .child(game_icon(snapshot, IconKind::Item, id, 56., cx))
            .child(
                v_flex()
                    .gap(px(4.))
                    .child(div().text_size(px(text_size::headline() + 2.)).font_weight(FontWeight::BOLD).child(snapshot.item_name(id)))
                    .when(!recipe.is_empty(), |d| {
                        d.child(h_flex().items_center().gap(px(4.)).child(muted("Công thức", cx)).children(recipe.iter().enumerate().map(|(i, c)| {
                            link(SharedString::from(format!("idv-recipe-{id}-{i}")), NavTarget::Item(c.clone()), game_icon(snapshot, IconKind::Item, c, 22., cx))
                        })))
                    }),
            );

        let numbers = match data {
            Some(d) if d.games > 0 => {
                let vs = d.delta.as_ref();
                let avg_change = vs.map(|v| (signed(v.avg_place), delta_color(v.avg_place * 2., cx), v.vs_patch.clone()));
                let pick_change = vs.map(|v| (format!("{:+.1}%", v.pick_rate * 100.), tk.text_secondary, v.vs_patch.clone()));
                v_flex()
                    .gap(px(10.))
                    .child(h_flex().flex_wrap().gap(px(18.)).child(headline(avg_place(d.latest_avg_place.unwrap_or(d.avg_place)), if d.latest_avg_place.is_some() { "Hạng TB (hôm nay)" } else { "Hạng TB" }, avg_change, cx)).when_some(d.pick_rate, |row, p| row.child(headline(pct1(p), "Tỉ lệ chọn", pick_change, cx))))
                    .child(
                        h_flex()
                            .gap(px(16.))
                            .pt(px(8.))
                            .border_t_1()
                            .border_color(tk.border)
                            .child(small_stat("Hạng TB", avg_place(d.avg_place), cx))
                            .child(small_stat("Top 4", pct1(d.top4), cx))
                            .child(small_stat("Nhất", pct1(d.win), cx))
                            .child(small_stat("Số trận", fmt_games(d.games as f64), cx)),
                    )
            }
            _ => v_flex().child(muted(if loading { "Đang tải thống kê…" } else { "Chưa có dữ liệu trận." }, cx)),
        };

        // Components filter by "carry items built from it"; everything else by the item itself.
        let filter = if kind == ItemKind::Component { CompQuickFilter { components: vec![id.clone()], ..Default::default() } } else { CompQuickFilter { items: vec![id.clone()], ..Default::default() } };
        card(cx)
            .w(px(HEADER_W))
            .flex_none()
            .gap(px(10.))
            .child(title)
            .when(!stat_line.is_empty(), |d| d.child(div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(tk.accent_text).child(stat_line)))
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(desc))
            .child(numbers)
            .child(h_flex().child(comps_link_button(SharedString::from(format!("idv-comps-{id}")), "Đội hình dùng trang bị này", filter, cx)))
    }
}
