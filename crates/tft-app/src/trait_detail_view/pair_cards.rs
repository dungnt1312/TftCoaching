//! "Tướng tốt nhất" and "Trang bị tốt nhất" on the trait's boards: average placement, change vs the
//! trait's own average, top 4 and how often they are there. A row opens that champion / item.

use super::{PAGE_ROWS, TraitDetailView};
use crate::app_navigation::{NavTarget, navigate};
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{avg_place, pct1};
use crate::game_icons::{IconKind, game_icon_card};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use crate::ui::ui_table_sort::{SortCol, SortValue, SortableTables as _, sort_captions};
use crate::unit_detail_view::widgets::{card, card_title, delta_color, muted, num_cell, signed};
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::trait_detail_stats::{TraitDetailData, TraitPairRow};

const COLS: [(f32, &str, SortCol); 4] = [(52., "Hạng TB", SortCol::Avg), (54., "Thay đổi", SortCol::Change), (52., "Top 4", SortCol::Top4), (54., "Tần suất", SortCol::Share)];
const ICON: f32 = 28.;

fn pair_row(snapshot: &MetaSnapshot, kind: IconKind, r: &TraitPairRow, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let (name, target) = match kind {
        IconKind::Item => (snapshot.item_name(&r.id), NavTarget::Item(r.id.clone())),
        _ => (snapshot.unit_name(&r.id), NavTarget::Unit(r.id.clone())),
    };
    h_flex()
        .id(SharedString::from(format!("tdv-pair-{}", r.id)))
        .items_center()
        .gap(px(6.))
        .py(px(2.))
        .rounded(px(radius::MD))
        .cursor_pointer()
        .hover(|s| s.bg(tk.hover))
        .on_click(move |_, _, cx| navigate(target.clone(), cx))
        .child(game_icon_card(snapshot, kind, &r.id, ICON, "tdv", cx))
        .child(div().flex_1().min_w_0().truncate().text_size(px(text_size::body())).child(name))
        .child(num_cell(COLS[0].0, avg_place(r.avg_place), tk.text))
        .child(num_cell(COLS[1].0, signed(r.place_change), delta_color(r.place_change, cx)))
        .child(num_cell(COLS[2].0, pct1(r.top4), tk.text))
        .child(num_cell(COLS[3].0, pct1(r.share), tk.text_secondary))
}

impl TraitDetailView {
    /// `rows` = `None` while loading or after a failure (`empty` says which).
    fn pair_card(&self, snapshot: &MetaSnapshot, kind: IconKind, rows: Option<&[TraitPairRow]>, empty: &'static str, cx: &mut Context<Self>) -> Div {
        let (title, name, table, shown) = match kind {
            IconKind::Item => ("Trang bị tốt nhất", "Trang bị", "tdv-items", self.items_shown),
            _ => ("Tướng tốt nhất", "Tướng", "tdv-units", self.units_shown),
        };
        let rows = rows.unwrap_or_default();
        let c = card(cx).flex_1().min_w(px(340.)).child(card_title(title, cx));
        if rows.is_empty() {
            return c.child(muted(empty, cx));
        }
        let sorted = self.table_sorts().sorted(table, rows, |r, col| match col {
            SortCol::Avg => r.avg_place.into(),
            SortCol::Change => r.place_change.into(),
            SortCol::Top4 => r.top4.into(),
            SortCol::Share => r.share.into(),
            _ if kind == IconKind::Item => SortValue::text(&snapshot.item_name(&r.id)),
            _ => SortValue::text(&snapshot.unit_name(&r.id)),
        });
        let c = c.child(sort_captions(self, table, name, &COLS, cx)).children(sorted.into_iter().take(shown).map(|r| pair_row(snapshot, kind, r, cx)));
        if rows.len() <= shown {
            return c;
        }
        c.child(
            h_flex().child(
                ui_button(("tdv-more", (kind == IconKind::Item) as usize), ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
                    .child(button_icon("chevron-down", 13.))
                    .child(format!("Xem thêm ({} còn lại)", rows.len() - shown))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let shown = if kind == IconKind::Item { &mut this.items_shown } else { &mut this.units_shown };
                        *shown += PAGE_ROWS;
                        cx.notify();
                    })),
            ),
        )
    }

    pub(super) fn units_card(&self, snapshot: &MetaSnapshot, data: Option<&TraitDetailData>, loading: bool, cx: &mut Context<Self>) -> Div {
        let empty = if loading { "Đang tải…" } else { "Chưa đủ dữ liệu." };
        self.pair_card(snapshot, IconKind::Champion, data.map(|d| d.units.as_slice()), empty, cx)
            .child(muted("Thay đổi = hạng TB khi có tướng hoặc trang bị đó − hạng TB chung của tộc/hệ.", cx))
    }

    pub(super) fn items_card(&self, snapshot: &MetaSnapshot, data: Option<&TraitDetailData>, loading: bool, cx: &mut Context<Self>) -> Div {
        let empty = match data {
            _ if loading => "Đang tải…",
            Some(d) if d.items.is_none() => "Không tải được thống kê trang bị.",
            _ => "Chưa đủ dữ liệu.",
        };
        self.pair_card(snapshot, IconKind::Item, data.and_then(|d| d.items.as_deref()), empty, cx)
    }
}
