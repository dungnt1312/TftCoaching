//! Table pieces of the "Bảng xếp hạng" page: column header and one ladder row. Pure render
//! helpers (fixed column widths so header and rows line up).

use super::leaderboard_rank_style::{avg_place_color, localize_rank, small_emblem, tier_color};
use crate::design_tokens::{radius, text_size, tokens};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::metatft_leaderboard_client::LadderEntry;

const ROW_H: f32 = crate::ui::ui_layout::TABLE_ROW_H;
const COL_RANK: f32 = 52.;
const COL_TIER: f32 = 190.;
const COL_STAT: f32 = 80.;
const EMBLEM_PX: f32 = 22.;

pub(super) fn header_row(cx: &App) -> Div {
    let tk = tokens(cx);
    let stat = |label: &'static str| div().w(px(COL_STAT)).flex_none().text_right().child(label);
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
        .child(div().w(px(COL_RANK)).flex_none().child("Hạng"))
        .child(div().w(px(COL_TIER)).flex_none().child("Bậc"))
        .child(div().flex_1().min_w_0().child("Người chơi"))
        .child(stat("Số trận"))
        .child(stat("Top 1"))
        .child(stat("Hạng TB"))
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
