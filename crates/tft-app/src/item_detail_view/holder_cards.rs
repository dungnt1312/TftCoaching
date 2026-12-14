//! "Tướng cầm tốt nhất" (top holders: avg place, change vs the unit's games without the item, play
//! rate) and the full holder table with "Xem thêm".

use super::{ItemDetailView, PAGE_ROWS};
use crate::app_navigation::NavTarget;
use crate::comp_view_parts::link;
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct1};
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use crate::ui::ui_table_sort::{SortCol, SortValue, SortableTables as _, sort_captions};
use crate::unit_detail_view::widgets::{card, card_title, delta_color, muted, num_cell, signed};
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::item_detail_stats::{HolderRow, ItemDetailData};
use tft_core::meta_snapshot::MetaSnapshot;

const TOP_HOLDERS: usize = 6;
const ALL_TABLE: &str = "idv-holders";

fn holder_value(snapshot: &MetaSnapshot, r: &HolderRow, col: SortCol) -> SortValue {
    match col {
        SortCol::Avg => r.avg_place.into(),
        SortCol::Change => r.place_change.into(),
        SortCol::Top4 => r.top4.into(),
        SortCol::Win => r.win.into(),
        SortCol::Play => r.play_rate.into(),
        SortCol::Share => r.item_share.into(),
        SortCol::Games => (r.games as f64).into(),
        _ => SortValue::text(&snapshot.unit_name(&r.unit)),
    }
}

/// Unit portrait + name, linking to the champion page.
pub(super) fn unit_link(snapshot: &MetaSnapshot, unit: &str, size: f32, scope: &str, cx: &App) -> Stateful<Div> {
    link(
        SharedString::from(format!("{scope}-{unit}")),
        NavTarget::Unit(unit.to_string()),
        h_flex().items_center().gap(px(6.)).child(game_icon(snapshot, IconKind::Champion, unit, size, cx)).child(div().text_size(px(text_size::body())).whitespace_nowrap().child(snapshot.unit_name(unit))),
    )
}

/// Right-aligned column captions.
fn captions(cols: &[(f32, &'static str)], cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex().gap(px(6.)).child(div().flex_1()).children(cols.iter().map(|(w, t)| div().w(px(*w)).flex_none().text_right().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(*t)))
}

impl ItemDetailView {
    pub(super) fn best_holders_card(&self, snapshot: &MetaSnapshot, data: Option<&ItemDetailData>, loading: bool, cx: &App) -> Div {
        let tk = tokens(cx);
        let rows: &[HolderRow] = data.map_or(&[], |d| &d.holders[..d.holders.len().min(TOP_HOLDERS)]);
        let mut c = card(cx).flex_1().min_w(px(340.)).child(card_title("Tướng cầm tốt nhất", cx)).child(captions(&[(54., "Hạng TB"), (58., "Thay đổi"), (58., "Tỉ lệ chơi")], cx));
        c = c.children(rows.iter().map(|r| {
            h_flex()
                .items_center()
                .gap(px(6.))
                .child(unit_link(snapshot, &r.unit, 30., "idv-best", cx))
                .child(div().flex_1())
                .child(num_cell(54., avg_place(r.avg_place), tk.text))
                .child(num_cell(58., signed(r.place_change), delta_color(r.place_change, cx)))
                .child(num_cell(58., pct1(r.play_rate), tk.text))
        }));
        if rows.is_empty() {
            c = c.child(muted(if loading { "Đang tải…" } else { "Chưa đủ dữ liệu." }, cx));
        } else {
            c = c.child(muted("Thay đổi = hạng TB khi cầm − hạng TB của chính tướng đó khi không cầm.", cx));
        }
        c
    }

    pub(super) fn holder_table(&self, snapshot: &MetaSnapshot, data: Option<&ItemDetailData>, loading: bool, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let all: &[HolderRow] = data.map_or(&[], |d| &d.holders);
        let cols = [
            (60., "Hạng TB", SortCol::Avg),
            (64., "Thay đổi", SortCol::Change),
            (60., "Top 4", SortCol::Top4),
            (60., "Nhất", SortCol::Win),
            (70., "Tỉ lệ chơi", SortCol::Play),
            (70., "% món này", SortCol::Share),
            (70., "Số trận", SortCol::Games),
        ];
        let mut c = card(cx).w_full().child(card_title(format!("Tất cả tướng cầm ({})", all.len()), cx)).child(sort_captions(self, ALL_TABLE, "Tướng", &cols, cx));
        let sorted = self.table_sorts().sorted(ALL_TABLE, all, |r, col| holder_value(snapshot, r, col));
        c = c.children(sorted.into_iter().take(self.shown_rows).map(|r| {
            h_flex()
                .items_center()
                .gap(px(6.))
                .py(px(2.))
                .border_t_1()
                .border_color(tk.border)
                .child(unit_link(snapshot, &r.unit, 26., "idv-all", cx))
                .child(div().flex_1())
                .child(num_cell(60., avg_place(r.avg_place), tk.text))
                .child(num_cell(64., signed(r.place_change), delta_color(r.place_change, cx)))
                .child(num_cell(60., pct1(r.top4), tk.text))
                .child(num_cell(60., pct1(r.win), tk.text))
                .child(num_cell(70., pct1(r.play_rate), tk.text))
                .child(num_cell(70., pct1(r.item_share), tk.text))
                .child(num_cell(70., fmt_games(r.games as f64), tk.text_secondary))
        }));
        if all.is_empty() {
            c = c.child(muted(if loading { "Đang tải…" } else { "Chưa đủ dữ liệu." }, cx));
        }
        if all.len() > self.shown_rows {
            c = c.child(
                h_flex().child(
                    ui_button("idv-more", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
                        .child(crate::ui::ui_button::button_icon("chevron-down", 13.)).child(format!("Xem thêm ({} còn lại)", all.len() - self.shown_rows))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.shown_rows += PAGE_ROWS;
                            cx.notify();
                        })),
                ),
            );
        }
        c
    }
}
