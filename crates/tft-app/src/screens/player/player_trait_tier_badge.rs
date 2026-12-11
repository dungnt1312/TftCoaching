//! Trait chip of the match rows, coloured by the reached tier like MetaTFT's ("TraitCompact"):
//! bronze / silver / gold / chromatic, orange for single-breakpoint (unique) traits. A tinted
//! chip with the trait icon on a tier-coloured square and the active unit count in the tier colour.

use crate::comp_view_parts::trait_unit_count;
use crate::design_tokens::text_size;
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;

/// Reached tier style of an active trait (MetaTFT's chip classes).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TraitStyle {
    Bronze,
    Silver,
    Gold,
    Chromatic,
    Unique,
}

impl TraitStyle {
    /// `tier` = reached breakpoint (1-based) out of `breakpoints` (0 = trait unknown to the snapshot).
    pub(crate) fn of(tier: u8, breakpoints: usize) -> TraitStyle {
        let k = tier as usize;
        match breakpoints {
            1 => TraitStyle::Unique,
            n if n >= 4 && k >= n => TraitStyle::Chromatic,
            n if n >= 2 && k >= n => TraitStyle::Gold,
            _ if k <= 1 => TraitStyle::Bronze,
            _ => TraitStyle::Silver,
        }
    }

    /// (icon square, text / tint) colours sampled from MetaTFT.
    fn colors(self) -> (u32, u32) {
        match self {
            TraitStyle::Bronze => (0xa0714a, 0xc08a62),
            TraitStyle::Silver => (0x7f969a, 0xa9bcc0),
            TraitStyle::Gold => (0xc9a84f, 0xdac379),
            TraitStyle::Chromatic => (0xb07ae0, 0xd0a8f5),
            TraitStyle::Unique => (0xd5743c, 0xe8955a),
        }
    }
}

/// MetaTFT's chip order: best style first (chromatic … bronze), unique traits last; then more
/// units first. Returns indices into `traits`.
pub(crate) fn sorted_trait_order(snapshot: &MetaSnapshot, traits: &[(String, u8)]) -> Vec<usize> {
    let rank = |style: TraitStyle| match style {
        TraitStyle::Chromatic => 0,
        TraitStyle::Gold => 1,
        TraitStyle::Silver => 2,
        TraitStyle::Bronze => 3,
        TraitStyle::Unique => 4,
    };
    let mut order: Vec<usize> = (0..traits.len()).collect();
    order.sort_by_key(|&i| {
        let (id, tier) = &traits[i];
        let breakpoints = snapshot.traits.get(id).map_or(0, |t| t.breakpoints.len());
        (rank(TraitStyle::of(*tier, breakpoints)), std::cmp::Reverse(trait_unit_count(snapshot, id, *tier)))
    });
    order
}

/// Compact chip for list rows: icon on a tier-coloured square + unit count.
pub(crate) fn trait_tier_badge(snapshot: &MetaSnapshot, trait_id: &str, tier: u8, cx: &App) -> Div {
    let breakpoints = snapshot.traits.get(trait_id).map_or(0, |t| t.breakpoints.len());
    let (square, tint) = TraitStyle::of(tier, breakpoints).colors();
    let tint: Hsla = rgb(tint).into();
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(3.))
        .pl(px(2.))
        .pr(px(5.))
        .py(px(1.))
        .rounded(px(4.))
        .bg(tint.opacity(0.14))
        .text_size(px(text_size::micro()))
        .font_weight(FontWeight::BOLD)
        .text_color(tint)
        .child(div().flex().items_center().justify_center().size(px(15.)).rounded(px(3.)).bg(rgb(square)).child(game_icon(snapshot, IconKind::Trait, trait_id, 12., cx)))
        .child(trait_unit_count(snapshot, trait_id, tier).to_string())
}

#[cfg(test)]
mod tests {
    use super::TraitStyle;

    #[test]
    fn style_follows_the_reached_breakpoint() {
        assert_eq!(TraitStyle::of(1, 1), TraitStyle::Unique);
        assert_eq!(TraitStyle::of(1, 3), TraitStyle::Bronze);
        assert_eq!(TraitStyle::of(2, 3), TraitStyle::Silver);
        assert_eq!(TraitStyle::of(3, 3), TraitStyle::Gold);
        assert_eq!(TraitStyle::of(4, 4), TraitStyle::Chromatic);
        assert_eq!(TraitStyle::of(1, 0), TraitStyle::Bronze);
    }
}
