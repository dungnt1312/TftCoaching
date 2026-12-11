//! Round League profile icon (MetaTFT's search suggestions / profile card): the downloaded PNG
//! (`tft_core::profile_icon_cache`) inside a ring tinted by the rank tier, or a plain circle until
//! the image is on disk (the download is started by `PlayerScreen::fetch_profile_icons`).

use super::player_rank_format::rank_tier_color;
use crate::design_tokens::tokens;
use gpui_kit::*;
use tft_core::profile_icon_cache::profile_icon_file;

/// `size` px circle; the ring takes the rank's tier colour (neutral when unranked / unknown).
pub(crate) fn profile_icon(icon_id: u32, rank_text: &str, size: f32, cx: &App) -> Div {
    let tk = tokens(cx);
    let ring = if rank_text.trim().is_empty() { tk.border_strong } else { rank_tier_color(rank_text) };
    let holder = div().flex_none().size(px(size)).rounded_full().overflow_hidden().border_2().border_color(ring).bg(tk.fill_secondary);
    match profile_icon_file(icon_id) {
        Some(path) => holder.child(img(path).size_full().rounded_full().object_fit(ObjectFit::Cover)),
        None => holder,
    }
}
