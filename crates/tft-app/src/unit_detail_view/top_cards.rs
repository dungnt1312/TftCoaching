//! "Bộ đồ đề xuất" (best 3-item builds) and "Đồ tốt nhất" (best single items): the top 5 of each
//! with average placement, place change and play rate.

use super::UnitDetailView;
use super::widgets::{card, card_title, delta_color, item_strip, muted, num_cell, signed};
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::{avg_place, pct1};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::unit_detail_stats::{ScoredRow, UnitDetailData};

const TOP_ROWS: usize = 5;

fn names(snapshot: &MetaSnapshot, row: &ScoredRow) -> String {
    row.items.iter().map(|i| snapshot.item_name(i)).collect::<Vec<_>>().join(", ")
}

/// Column captions over the rows.
fn heading(cx: &App) -> Div {
    let tk = tokens(cx);
    let cap = |w: f32, t: &'static str| div().w(px(w)).flex_none().text_right().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(t);
    h_flex().justify_end().gap(px(6.)).child(cap(54., "Hạng TB")).child(cap(58., "Thay đổi")).child(cap(54., "Tỉ lệ chơi"))
}

fn stat_row(snapshot: &MetaSnapshot, row: &ScoredRow, icon: f32, scope: &str, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .items_center()
        .gap(px(6.))
        .child(item_strip(snapshot, &row.items, icon, scope, cx))
        .child(div().flex_1())
        .child(num_cell(54., avg_place(row.avg_place), tk.text))
        .child(num_cell(58., signed(row.place_change), delta_color(row.place_change * 2., cx)))
        .child(num_cell(54., pct1(row.share), tk.text))
}

impl UnitDetailView {
    pub(super) fn top_cards(&self, snapshot: &MetaSnapshot, data: Option<&UnitDetailData>, loading: bool, cx: &App) -> Div {
        let name = snapshot.unit_name(&self.unit);
        let builds: &[ScoredRow] = data.map_or(&[], |d| &d.builds[..d.builds.len().min(TOP_ROWS)]);
        let items: &[ScoredRow] = data.map_or(&[], |d| &d.items[..d.items.len().min(TOP_ROWS)]);
        let empty = |cx: &App| muted(if loading { "Đang tải…" } else { "Chưa đủ dữ liệu." }, cx);

        // Sentence: the best build, and whether it is also the most played one.
        let most_played = data.and_then(|d| d.builds.iter().max_by_key(|b| b.games));
        let build_text = match (builds.first(), most_played) {
            (Some(best), Some(played)) if best.items == played.items => format!("Nên dùng {} cho {name}. Đây cũng là bộ được chơi nhiều nhất.", names(snapshot, best)),
            (Some(best), _) => format!("Nên dùng {} cho {name}.", names(snapshot, best)),
            _ => String::new(),
        };
        let item_text = match items.len() {
            0 => String::new(),
            _ => format!("Đồ tốt nhất cho {name}: {}.", items.iter().take(4).map(|r| snapshot.item_name(&r.items[0])).collect::<Vec<_>>().join(", ")),
        };
        let mut left = card(cx).flex_1().min_w(px(300.)).child(card_title("Bộ đồ đề xuất", cx)).child(muted(build_text, cx)).child(heading(cx));
        left = left.children(builds.iter().enumerate().map(|(i, r)| stat_row(snapshot, r, 32., &format!("ud-top-b{i}"), cx)));
        let mut right = card(cx).flex_1().min_w(px(300.)).child(card_title("Đồ tốt nhất", cx)).child(muted(item_text, cx)).child(heading(cx));
        right = right.children(items.iter().enumerate().map(|(i, r)| stat_row(snapshot, r, 32., &format!("ud-top-i{i}"), cx)));
        if builds.is_empty() {
            left = left.child(empty(cx));
        }
        if items.is_empty() {
            right = right.child(empty(cx));
        }
        v_flex().gap(px(12.)).child(h_flex().flex_wrap().items_start().gap(px(12.)).child(left).child(right))
    }
}
