//! Rank text helpers of the "Bảng xếp hạng" page (Vietnamese tier name, tier colour, small emblem).
//! The "Người chơi" page has equivalents, but its module is private to that screen.

use crate::design_tokens::text_size;
use gpui_kit::*;
use tft_core::rank_emblem_cache::{EmblemSize, emblem_file, tier_from_rank_text};

/// (Riot tier word, Vietnamese name, colour).
const TIERS: [(&str, &str, u32); 3] = [("DIAMOND", "Kim Cương", 0x5a8dee), ("MASTER", "Cao Thủ", 0xb061e0), ("GRANDMASTER", "Đại Cao Thủ", 0xd9534f)];
const CHALLENGER: (&str, u32) = ("Thách Đấu", 0xd4a440);
const FALLBACK_COLOR: u32 = 0x8a949e;

fn tier_word(rank_text: &str) -> &str {
    rank_text.split_whitespace().next().unwrap_or("")
}

/// "GRANDMASTER I 166 LP" → "Đại Cao Thủ I 166 LP"; unknown tiers are returned unchanged.
pub(super) fn localize_rank(rank_text: &str) -> String {
    let word = tier_word(rank_text);
    let name = if word == "CHALLENGER" { Some(CHALLENGER.0) } else { TIERS.iter().find(|t| t.0 == word).map(|t| t.1) };
    match name {
        Some(name) => format!("{name}{}", rank_text.trim_start().strip_prefix(word).unwrap_or("")),
        None => rank_text.to_string(),
    }
}

pub(super) fn tier_color(rank_text: &str) -> Hsla {
    let word = tier_word(rank_text);
    let value = if word == "CHALLENGER" { CHALLENGER.1 } else { TIERS.iter().find(|t| t.0 == word).map_or(FALLBACK_COLOR, |t| t.2) };
    rgb(value).into()
}

/// Square emblem when downloaded, else a small coloured dot-badge with the tier initial.
pub(super) fn small_emblem(rank_text: &str, px_size: f32) -> Div {
    let holder = div().flex().flex_none().size(px(px_size)).items_center().justify_center();
    match tier_from_rank_text(rank_text).and_then(|tier| emblem_file(tier, EmblemSize::Small)) {
        Some(path) => holder.child(img(path).size_full().object_fit(ObjectFit::Contain)),
        None => holder
            .rounded_full()
            .bg(tier_color(rank_text))
            .text_color(rgb(0xffffff))
            .text_size(px(text_size::micro()))
            .font_weight(FontWeight::BOLD)
            .child(tier_word(rank_text).chars().next().map(String::from).unwrap_or_default()),
    }
}

/// Average placement colour (≤3.5 great, ≤4.5 okay, worse red) — same scale as the player page.
pub(super) fn avg_place_color(avg: f32) -> Hsla {
    rgb(if avg <= 3.5 {
        0x2fa866
    } else if avg <= 4.5 {
        0xd4a440
    } else {
        0xd9534f
    })
    .into()
}
