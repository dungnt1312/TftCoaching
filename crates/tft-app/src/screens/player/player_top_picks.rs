//! "Tướng / Tộc hệ / Trang bị hay dùng" panels of the "Người chơi" page: the most played entities
//! of the filtered window with games, average placement and top-4 rate. Icons link to the entity's
//! page and show its hover card.

use super::player_overview_cards::panel;
use super::player_rank_format::avg_place_color;
use crate::app_navigation::NavTarget;
use crate::comp_view_parts::link;
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::avg_place;
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::player_profile_insights::{EntityPlay, PlayerInsights};

/// Rows per panel.
const TOP_N: usize = 8;
const ICON_PX: f32 = 28.;

pub(crate) fn render_top_picks(snapshot: &MetaSnapshot, ins: &PlayerInsights, cx: &App) -> Div {
    h_flex()
        .flex_wrap()
        .items_start()
        .gap(px(12.))
        .child(pick_panel(snapshot, "Tướng hay dùng", IconKind::Champion, &ins.champions, cx))
        .child(pick_panel(snapshot, "Tộc / Hệ hay dùng", IconKind::Trait, &ins.traits, cx))
        .child(pick_panel(snapshot, "Trang bị hay dùng", IconKind::Item, &ins.items, cx))
}

fn pick_panel(snapshot: &MetaSnapshot, title: &str, kind: IconKind, rows: &[EntityPlay], cx: &App) -> Div {
    let tk = tokens(cx);
    let header = h_flex()
        .gap(px(8.))
        .text_size(px(text_size::micro()))
        .text_color(tk.text_tertiary)
        .child(div().flex_1().child(""))
        .child(div().w(px(38.)).text_right().child("Trận"))
        .child(div().w(px(42.)).text_right().child("TB"))
        .child(div().w(px(40.)).text_right().child("Top 4"));
    let body = if rows.is_empty() {
        div().text_color(tk.text_secondary).text_size(px(text_size::caption())).child("Chưa có dữ liệu.").into_any_element()
    } else {
        v_flex().gap(px(6.)).child(header).children(rows.iter().take(TOP_N).map(|row| pick_row(snapshot, kind, row, cx))).into_any_element()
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
