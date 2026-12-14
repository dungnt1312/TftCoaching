//! Rank emblem image of the player page: the downloaded PNG (`tft_core::rank_emblem_cache`) when
//! it is on disk, else the coloured tier-initial badge used before the image arrives (or for
//! unranked players). Pure render helpers; the download is started by `PlayerScreen`.

use super::player_rank_format::{rank_short, rank_tier_color};
use crate::design_tokens::{radius, text_size, tokens};
use gpui_kit::*;
use tft_core::rank_emblem_cache::{EmblemSize, emblem_file, tier_from_rank_text};

/// Square emblem of `px_size` px for a rank text ("GOLD I 34 LP").
pub(crate) fn rank_emblem(rank_text: &str, size: EmblemSize, px_size: f32, cx: &App) -> Div {
    let tk = tokens(cx);
    let file = tier_from_rank_text(rank_text).and_then(|tier| emblem_file(tier, size));
    let holder = div().flex().flex_none().size(px(px_size)).items_center().justify_center();
    match file {
        Some(path) => holder.child(img(path).size_full().object_fit(ObjectFit::Contain)),
        None => holder
            .rounded(px(if px_size >= 60. { radius::LG } else { radius::MD }))
            .bg(tk.fill_secondary)
            .text_color(rank_tier_color(rank_text))
            .text_size(px(if px_size >= 60. { text_size::title() * 1.6 } else { (px_size * 0.5).max(text_size::micro()) }))
            .font_weight(FontWeight::BOLD)
            .child(rank_short(rank_text)),
    }
}
