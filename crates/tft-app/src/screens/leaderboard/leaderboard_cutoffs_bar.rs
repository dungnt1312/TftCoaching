//! "Điểm cần để lên bậc": the LP cut-offs of Challenger and Grandmaster on the selected server,
//! shown above the ladder table.

use super::leaderboard_rank_style::{localize_rank, small_emblem, tier_color};
use crate::design_tokens::{radius, text_size, tokens};
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::metatft_leaderboard_client::{RankCutoff, RankCutoffs};

const EMBLEM_PX: f32 = 22.;

fn cutoff_chip(tier: &'static str, cutoff: RankCutoff, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .py(px(5.))
        .rounded(px(radius::MD))
        .border_1()
        .border_color(tk.border)
        .bg(tk.surface)
        .text_size(px(text_size::body()))
        .child(small_emblem(tier, EMBLEM_PX))
        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(tier_color(tier)).child(localize_rank(tier)))
        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(tk.text).child(format!("từ {} LP", cutoff.lp)))
        .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(format!("{} người", cutoff.players)))
}

pub(super) fn cutoffs_bar(region: &str, cutoffs: &RankCutoffs, cx: &App) -> Div {
    h_flex()
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .child(div().text_size(px(text_size::caption())).text_color(tokens(cx).text_secondary).child(format!("Điểm cần để lên bậc · {region}")))
        .child(cutoff_chip("CHALLENGER", cutoffs.challenger, cx))
        .child(cutoff_chip("GRANDMASTER", cutoffs.grandmaster, cx))
}
