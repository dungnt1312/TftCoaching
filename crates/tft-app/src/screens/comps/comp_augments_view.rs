//! Recommended augments of a comp (MetaTFT's pro tier list, web data only): the narrow "Nâng Cấp"
//! column of the first detail tab, the table of the "Lõi & Ghi chú pro" tab and the chip row of the
//! playbook modal. MetaTFT gives a tier (★ featured, S..D) per augment, not placement numbers.

use super::detail_widgets::muted;
use crate::design_tokens::{grade_color, radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon_card};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::comp_augments::{CompAugment, FEATURED_TIER};
use tft_core::meta_snapshot::MetaSnapshot;

/// Augments in the narrow column (MetaTFT shows about four).
pub const COLUMN_AUGMENTS: usize = 4;
pub const COLUMN_W: f32 = 70.;
const COLUMN_ICON: f32 = 38.;
const TABLE_ICON: f32 = 34.;
const DESC_LINES: usize = 2;

/// "Cốt lõi" for the featured marker, "Bậc S" for tier letters.
pub fn tier_text(tier: &str) -> String {
    if tier == FEATURED_TIER { "Cốt lõi".to_string() } else { format!("Bậc {tier}") }
}

/// Gold for featured, the shared S/A/B/C palette for the rest.
pub fn tier_color(tier: &str) -> Hsla {
    if tier == FEATURED_TIER { rgb(0xe0a422).into() } else { grade_color(tier.chars().next().unwrap_or('?')) }
}

/// Small bold tier tag ("★", "S", "A"...).
fn tier_tag(tier: &str) -> Div {
    div().flex_none().font_weight(FontWeight::BOLD).text_size(px(text_size::caption())).text_color(tier_color(tier)).child(tier.to_string())
}

/// "Nâng Cấp" column: the top augments stacked vertically, tier tag under each icon.
pub fn augment_column(snapshot: &MetaSnapshot, augments: &[CompAugment], cx: &App) -> Option<Div> {
    if augments.is_empty() {
        return None;
    }
    let tk = tokens(cx);
    Some(
        v_flex()
            .flex_none()
            .w(px(COLUMN_W))
            .items_center()
            .gap(px(8.))
            .pl(px(10.))
            .border_l_1()
            .border_color(tk.border)
            .child(div().whitespace_nowrap().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).text_color(tk.text_secondary).child("Nâng Cấp"))
            .children(augments.iter().take(COLUMN_AUGMENTS).enumerate().map(|(i, a)| {
                v_flex().flex_none().items_center().gap(px(1.)).child(game_icon_card(snapshot, IconKind::Augment, &a.id, COLUMN_ICON, &format!("augcol{i}"), cx)).child(tier_tag(&a.tier))
            })),
    )
}

/// Table of every recommended augment: icon, name + short text, tier.
pub fn augment_table(snapshot: &MetaSnapshot, augments: &[CompAugment], scope: &str, cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex().flex_none().gap(px(4.)).children(augments.iter().enumerate().map(|(i, a)| {
        let desc = snapshot.augments.get(&a.id).map(|info| info.desc.clone()).unwrap_or_default();
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border)
            .child(game_icon_card(snapshot, IconKind::Augment, &a.id, TABLE_ICON, &format!("{scope}-{i}"), cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).child(snapshot.augment_name(&a.id)))
                    .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).line_clamp(DESC_LINES).child(desc)),
            )
            .child(
                v_flex()
                    .flex_none()
                    .w(px(64.))
                    .items_center()
                    .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::BOLD).text_color(tier_color(&a.tier)).child(tier_text(&a.tier))),
            )
    }))
}

/// Explanation under the tables: where the data comes from and what it is not.
pub fn augment_source_note(cx: &App) -> Div {
    muted("Xếp hạng lõi do pro trên MetaTFT chọn (không phải tỉ lệ thắng); ★ = lõi đội hình xây quanh.", cx)
}

#[cfg(test)]
mod tests {
    use super::tier_text;

    #[test]
    fn tier_texts() {
        assert_eq!(tier_text("S"), "Bậc S");
        assert_eq!(tier_text("★"), "Cốt lõi");
    }
}
