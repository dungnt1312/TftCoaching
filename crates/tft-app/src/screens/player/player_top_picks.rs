//! "Tướng / Tộc hệ / Trang bị hay dùng" panels of the "Người chơi" page: the most played entities
//! of the filtered window with games, average placement and top-4 rate. Icons link to the entity's
//! page and show its hover card.

use super::super::PlayerScreen;
use super::player_overview_cards::panel;
use super::player_rank_format::avg_place_color;
use crate::app_navigation::NavTarget;
use crate::comp_view_parts::link;
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::avg_place;
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_table_sort::{SortCol, SortValue, SortableTables as _, sort_head};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::player_profile_insights::{EntityPlay, PlayerInsights};

/// Rows per panel.
const TOP_N: usize = 8;
const ICON_PX: f32 = 28.;

pub(crate) fn render_top_picks(view: &PlayerScreen, snapshot: &MetaSnapshot, ins: &PlayerInsights, cx: &Context<PlayerScreen>) -> Div {
    h_flex()
        .flex_wrap()
        .items_start()
        .gap(px(12.))
        .child(pick_panel(view, snapshot, "Tướng hay dùng", IconKind::Champion, &ins.champions, cx))
        .child(pick_panel(view, snapshot, "Tộc / Hệ hay dùng", IconKind::Trait, &ins.traits, cx))
        .child(pick_panel(view, snapshot, "Trang bị hay dùng", IconKind::Item, &ins.items, cx))
}

fn pick_name(snapshot: &MetaSnapshot, kind: IconKind, id: &str) -> String {
    match kind {
        IconKind::Champion => snapshot.unit_name(id).to_string(),
        IconKind::Trait => snapshot.trait_name(id).to_string(),
        _ => snapshot.item_name(id).to_string(),
    }
}

fn pick_panel(view: &PlayerScreen, snapshot: &MetaSnapshot, title: &str, kind: IconKind, rows: &[EntityPlay], cx: &Context<PlayerScreen>) -> Div {
    let tk = tokens(cx);
    let (table, name) = match kind {
        IconKind::Champion => ("pick-units", "Tướng"),
        IconKind::Trait => ("pick-traits", "Tộc / Hệ"),
        _ => ("pick-items", "Trang bị"),
    };
    let head = |w: f32, label: &'static str, col: SortCol| sort_head(view, table, col, label, cx).w(px(w)).flex_none().justify_end();
    let header = h_flex()
        .gap(px(8.))
        .text_size(px(text_size::micro()))
        .child(div().flex_1().flex().child(sort_head(view, table, SortCol::Name, name, cx)))
        .child(head(38., "Trận", SortCol::Games))
        .child(head(42., "TB", SortCol::Avg))
        .child(head(40., "Top 4", SortCol::Top4));
    // The most played ones, in the picked order.
    let sorted = view.table_sorts().sorted(table, rows.iter().take(TOP_N), |r, col| match col {
        SortCol::Games => (r.games as f64).into(),
        SortCol::Avg => r.avg_place.into(),
        SortCol::Top4 => r.top4_rate.into(),
        _ => SortValue::text(&pick_name(snapshot, kind, &r.id)),
    });
    let body = if rows.is_empty() {
        div().text_color(tk.text_secondary).text_size(px(text_size::caption())).child("Chưa có dữ liệu.").into_any_element()
    } else {
        v_flex().gap(px(6.)).child(header).children(sorted.into_iter().map(|row| pick_row(snapshot, kind, row, cx))).into_any_element()
    };
    panel(title.to_string(), cx).flex_1().min_w(px(280.)).child(body)
}

fn pick_row(snapshot: &MetaSnapshot, kind: IconKind, row: &EntityPlay, cx: &App) -> Div {
    let tk = tokens(cx);
    let (name, target) = match kind {
        IconKind::Champion => (snapshot.unit_name(&row.id), NavTarget::Unit(row.id.clone())),
        IconKind::Trait => (snapshot.trait_name(&row.id), NavTarget::Trait(row.id.clone())),
        _ => (snapshot.item_name(&row.id), NavTarget::Item(row.id.clone())),
    };
    let num = |w: f32, text: String| div().w(px(w)).flex_none().text_right().child(text);
    h_flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(text_size::caption()))
        .child(link(SharedString::from(format!("pick-{}", row.id)), target, game_icon(snapshot, kind, &row.id, ICON_PX, cx)))
        .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(name.to_string()))
        .child(num(38., row.games.to_string()).text_color(tk.text_secondary))
        .child(num(42., avg_place(row.avg_place)).font_weight(FontWeight::SEMIBOLD).text_color(avg_place_color(row.avg_place)))
        .child(num(40., format!("{:.0}%", row.top4_rate)).text_color(tk.text_secondary))
}
