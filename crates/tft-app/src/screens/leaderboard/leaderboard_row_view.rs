//! Table pieces of the "Bảng xếp hạng" page: sortable column header, the sort value of a row and one
//! ladder row (fixed column widths so header and rows line up).

use super::LeaderboardScreen;
use super::leaderboard_rank_style::{avg_place_color, localize_rank, small_emblem, tier_color};
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_table_sort::{SortCol, SortValue, sort_head};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::metatft_leaderboard_client::LadderEntry;

const ROW_H: f32 = crate::ui::ui_layout::TABLE_ROW_H;
const COL_RANK: f32 = 52.;
const COL_TIER: f32 = 190.;
const COL_STAT: f32 = 80.;
const EMBLEM_PX: f32 = 22.;

pub(super) const TABLE: &str = "ladder";

/// Order of a rank text ("DIAMOND I 34 LP"), higher = better; `None` when unranked.
fn rating_score(text: &str) -> Option<f64> {
    const TIERS: [&str; 10] = ["IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND", "MASTER", "GRANDMASTER", "CHALLENGER"];
    let words: Vec<&str> = text.split_whitespace().collect();
    let tier = TIERS.iter().position(|t| words.first().is_some_and(|w| w.eq_ignore_ascii_case(t)))?;
    let division = match words.get(1) {
        Some(&"I") => 3.,
        Some(&"II") => 2.,
        Some(&"III") => 1.,
        _ => 0.,
    };
    let lp = words.iter().find_map(|w| w.parse::<f64>().ok()).unwrap_or(0.);
    Some(tier as f64 * 100_000. + division * 10_000. + lp)
}

pub(super) fn sort_value(e: &LadderEntry, col: SortCol) -> SortValue {
    match col {
        SortCol::Tier => rating_score(&e.rating_text).map(|s| -s).into(),
        SortCol::Games => (e.games as f64).into(),
        SortCol::Win => e.win_pct().map(f64::from).into(),
        SortCol::Avg => e.avg_place().map(f64::from).into(),
        SortCol::Name => SortValue::text(if e.pro_name.is_empty() { &e.riot_id } else { &e.pro_name }),
        _ => (e.rank as f64).into(),
    }
}

pub(super) fn header_row(view: &LeaderboardScreen, cx: &Context<LeaderboardScreen>) -> Div {
    let tk = tokens(cx);
    let head = |label: &'static str, col: SortCol| sort_head(view, TABLE, col, label, cx);
    let stat = |label: &'static str, col: SortCol| head(label, col).w(px(COL_STAT)).flex_none().justify_end();
    h_flex()
        .flex_none()
        .h(px(30.))
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .border_b_1()
        .border_color(tk.border)
        .text_size(px(text_size::caption()))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tk.text_secondary)
        .child(head("Hạng", SortCol::Rank).w(px(COL_RANK)).flex_none())
        .child(div().w(px(COL_TIER)).flex_none().flex().child(head("Bậc", SortCol::Tier)))
        .child(div().flex_1().min_w_0().flex().child(head("Người chơi", SortCol::Name)))
        .child(stat("Số trận", SortCol::Games))
        .child(stat("Top 1", SortCol::Win))
        .child(stat("Hạng TB", SortCol::Avg))
}

/// One row; the caller adds the click handling. Pro ladder rows also show stage name and server.
pub(super) fn ladder_row(entry: &LadderEntry, id: usize, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let stat = |text: String| div().w(px(COL_STAT)).flex_none().text_right().child(text);
    let win = entry.win_pct().map_or("—".to_string(), |p| format!("{p:.1}%"));
    let avg = entry.avg_place();
    let (name, tag) = entry.riot_id.split_once('#').unwrap_or((entry.riot_id.as_str(), ""));
    h_flex()
        .id(("ladder-row", id))
        .w_full()
        .flex_none()
        .h(px(ROW_H))
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .rounded(px(radius::MD))
        .text_size(px(text_size::body()))
        .text_color(tk.text)
        .hover(move |s| s.bg(tk.hover))
        .child(div().w(px(COL_RANK)).flex_none().text_color(tk.text_secondary).child(format!("#{}", entry.rank)))
        .child(
            h_flex()
                .w(px(COL_TIER))
                .flex_none()
                .gap(px(8.))
                .items_center()
                .text_color(tier_color(&entry.rating_text))
                .font_weight(FontWeight::SEMIBOLD)
                .child(small_emblem(&entry.rating_text, EMBLEM_PX))
                .child(div().min_w_0().truncate().child(if entry.rating_text.is_empty() { "Chưa xếp hạng".to_string() } else { localize_rank(&entry.rating_text) })),
        )
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .when(!entry.pro_name.is_empty(), |d| {
                    let label = format!("{} · {}", entry.pro_name, entry.region);
                    d.child(div().flex_none().mr(px(8.)).font_weight(FontWeight::SEMIBOLD).text_color(tk.accent_text).child(label))
                })
                .child(div().truncate().font_weight(FontWeight::MEDIUM).child(name.to_string()))
                .child(div().flex_none().text_color(tk.text_tertiary).child(if tag.is_empty() { String::new() } else { format!("#{tag}") })),
        )
        .child(stat(entry.games.to_string()))
        .child(stat(win))
        .child(match avg {
            Some(a) => stat(format!("{a:.2}")).text_color(avg_place_color(a)),
            None => stat("—".into()),
        })
}

#[cfg(test)]
mod tests {
    use super::rating_score;

    #[test]
    fn rank_texts_order_by_tier_division_then_lp() {
        let order = ["CHALLENGER I 1114 LP", "GRANDMASTER I 1200 LP", "MASTER I 0 LP", "DIAMOND I 99 LP", "DIAMOND II 100 LP", "GOLD IV 5 LP"];
        let scores: Vec<f64> = order.iter().map(|t| rating_score(t).unwrap()).collect();
        assert!(scores.windows(2).all(|w| w[0] > w[1]), "{scores:?}");
        assert_eq!(rating_score(""), None);
    }
}
