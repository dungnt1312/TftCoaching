//! "Thêm tướng nào tốt nhất" / "Trang bị" / "Tộc hệ": breakdowns of the current query, best
//! average placement first. Clicking a row adds it to the query. Hạng TB and its
//! change "± Hạng" are coloured against the query's own average (green = the extra condition helps).

use gpui_kit::component::scroll::ScrollableElement as _;
use super::super::ExplorerScreen;
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct1, place_change};
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_result::{BreakdownRow, ExplorerResult, ExplorerStats};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Table {
    Units,
    Items,
    Traits,
}

impl Table {
    fn kind(self) -> IconKind {
        match self {
            Table::Units => IconKind::Champion,
            Table::Items => IconKind::Item,
            Table::Traits => IconKind::Trait,
        }
    }
    fn tag(self) -> &'static str {
        match self {
            Table::Units => "unit",
            Table::Items => "item",
            Table::Traits => "trait",
        }
    }
}

impl ExplorerScreen {
    pub(crate) fn render_tables(&self, snapshot: &MetaSnapshot, result: &ExplorerResult, cx: &mut Context<Self>) -> Div {
        let items_title = match &result.items_on {
            Some(unit) => format!("Trang bị trên {}", snapshot.unit_name(unit)),
            None => "Trang bị".to_string(),
        };
        h_flex()
            .items_start()
            .flex_wrap()
            .gap(px(12.))
            .child(self.render_table("Thêm tướng nào tốt nhất", Table::Units, &result.units, result, snapshot, cx))
            .child(self.render_table(&items_title, Table::Items, &result.items, result, snapshot, cx))
            .child(self.render_table("Tộc hệ", Table::Traits, &result.traits, result, snapshot, cx))
    }

    fn render_table(&self, title: &str, table: Table, rows: &[BreakdownRow], result: &ExplorerResult, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let known = |r: &&BreakdownRow| match table {
            Table::Units => snapshot.units.contains_key(&r.id),
            Table::Items => snapshot.items.contains_key(&r.id),
            Table::Traits => snapshot.traits.contains_key(&r.id),
        };
        let rows: Vec<AnyElement> = rows.iter().filter(known).map(|r| self.render_row(table, r, result, snapshot, cx).into_any_element()).collect();
        table_card(title.to_string(), None, "Bấm để thêm vào điều kiện", SharedString::from(format!("explorer-table-{}", table.tag())), rows, cx)
    }

    fn render_row(&self, table: Table, r: &BreakdownRow, result: &ExplorerResult, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let name = match table {
            Table::Units => snapshot.unit_name(&r.id),
            Table::Items => snapshot.item_name(&r.id),
            Table::Traits => {
                let units = snapshot.traits.get(&r.id).and_then(|t| t.breakpoints.get((r.tier as usize).saturating_sub(1))).copied();
                format!("{} {}", snapshot.trait_name(&r.id), units.map(|n| n.to_string()).unwrap_or_else(|| format!("mốc {}", r.tier)))
            }
        };
        let (id, tier, on_unit) = (r.id.clone(), r.tier, result.items_on.clone());
        h_flex()
            .id(SharedString::from(format!("explorer-row-{}-{}-{}", table.tag(), r.id, r.tier)))
            .items_center()
            .gap(px(6.))
            .px(px(6.))
            .py(px(3.))
            .rounded(px(radius::MD))
            .cursor_pointer()
            .hover(|s| s.bg(tk.hover))
            .text_size(px(text_size::body()))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(6.))
                    .child(game_icon(snapshot, table.kind(), &r.id, 26., cx))
                    .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(name)),
            )
            .children(stat_cells(&r.stats, result.stats.avg_place, cx))
            .on_click(cx.listener(move |this, _, _, cx| match table {
                Table::Units => this.add_unit(&id, 1, cx),
                Table::Items => this.add_item(&id, on_unit.as_deref(), cx),
                // A trait row is one exact tier: pin exactly that tier.
                Table::Traits => this.add_trait(&id, tier, tier, cx),
            }))
    }
}

/// Bordered card with a title (+ optional `toolbar` beside it), the shared column header and a
/// scrolling list of rows.
pub(crate) fn table_card(title: String, toolbar: Option<Div>, hint: &str, id: SharedString, rows: Vec<AnyElement>, cx: &App) -> Div {
    let tk = tokens(cx);
    let empty = rows.is_empty();
    let head = |text: &str, w: f32| div().flex_none().w(px(w)).text_right().child(text.to_string());
    v_flex()
        .flex_1()
        .min_w(px(388.))
        .gap(px(4.))
        .p(px(10.))
        .rounded(px(radius::LG))
        .border_1()
        .border_color(tk.border)
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).child(title))
                .children(toolbar),
        )
        .child(
            h_flex()
                .px(px(6.))
                .mr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                .gap(px(6.))
                .text_size(px(text_size::micro()))
                .text_color(tk.text_secondary)
                .child(div().flex_1().child(hint.to_string()))
                .child(head("Hạng TB", 52.))
                .child(head("± Hạng", 42.))
                .child(head("Top 4", 48.))
                .child(head("Nhất", 44.))
                .child(head("Trận", 42.)),
        )
        .child(
            v_flex()
                .id(id)
                .max_h(px(520.))
                .overflow_y_scrollbar()
                .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                .gap(px(1.))
                .children(rows)
                .when(empty, |d| d.child(div().p(px(8.)).text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Chưa đủ dữ liệu."))),
        )
}

/// Hạng TB, ± (placement change against the query's own `base` average, green = better), Top 4,
/// Nhất, Trận.
pub(crate) fn stat_cells(stats: &ExplorerStats, base: f64, cx: &App) -> [Div; 5] {
    let tk = tokens(cx);
    let diff = stats.avg_place - base;
    let color = if diff <= -0.1 { tk.success } else if diff >= 0.1 { tk.danger } else { tk.text };
    let num = |w: f32, text: String| div().flex_none().w(px(w)).text_right().child(text);
    [
        num(52., avg_place(stats.avg_place)).text_color(color).font_weight(FontWeight::SEMIBOLD),
        num(42., place_change(diff)).text_color(color),
        num(48., pct1(stats.top4)),
        num(44., pct1(stats.win)),
        num(42., fmt_games(stats.games as f64)).text_color(tk.text_secondary),
    ]
}
