//! First column of the Explorer tables: icon + name, an item set on its unit, a whole comp, or the
//! name of a split.

use super::super::ExplorerScreen;
use super::explorer_table_rows::{RowKind, TableRow};
use crate::comp_view_parts::{hover_card, trait_unit_count};
use crate::design_tokens::{text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::comps_screen::comps::rank_label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_splits::{SplitKind, SplitRow};

const ICON: f32 = 32.;

/// "3 Manager": unit count of the tier, then the trait.
pub fn trait_label(snapshot: &MetaSnapshot, id: &str, tier: u8) -> String {
    format!("{} {}", trait_unit_count(snapshot, id, tier), snapshot.trait_name(id))
}

/// "3 Manager", "3 Heartsteel"… of a board, highest unit counts first.
pub fn comp_traits_text(snapshot: &MetaSnapshot, traits: &[(String, u8)]) -> Vec<String> {
    let mut traits: Vec<&(String, u8)> = traits.iter().filter(|(id, _)| snapshot.traits.contains_key(id)).collect();
    traits.sort_by_key(|(id, tier)| std::cmp::Reverse(trait_unit_count(snapshot, id, *tier)));
    traits.into_iter().map(|(id, tier)| trait_label(snapshot, id, *tier)).collect()
}

/// One line of a board's traits: the two biggest name it, the rest is muted (like MetaTFT).
pub fn traits_line(traits: &[String], cx: &App) -> Div {
    let (main, rest) = traits.split_at(traits.len().min(2));
    h_flex()
        .min_w_0()
        .gap(px(6.))
        .text_size(px(text_size::caption()))
        .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(main.join("  ")))
        .child(div().min_w_0().truncate().text_color(tokens(cx).text_secondary).child(rest.join("  ")))
}

/// MetaTFT's short server names ("VN2" → "VN", "LA1" → "LAN", "SG2" → "SEA").
fn server_label(id: &str) -> String {
    match id {
        "LA1" => "LAN".into(),
        "LA2" => "LAS".into(),
        "OC1" => "OCE".into(),
        "EUN1" => "EUNE".into(),
        "SG2" => "SEA".into(),
        other => other.trim_end_matches(|c: char| c.is_ascii_digit()).to_string(),
    }
}

pub fn split_name(row: &SplitRow, split: SplitKind, snapshot: &MetaSnapshot) -> String {
    let key = row.key.as_deref();
    match split {
        SplitKind::ExtraTraits => key.map_or("Không dư tộc nào".into(), |id| format!("+{} {}", row.extra, snapshot.trait_name(id))),
        SplitKind::Level => format!("Cấp {}", key.unwrap_or("?")),
        SplitKind::Server => server_label(key.unwrap_or("")),
        SplitKind::Rank => rank_label(key.unwrap_or("")),
    }
}

impl ExplorerScreen {
    /// `holder`: the unit whose items / builds the tab lists.
    pub(crate) fn render_row_label(&self, index: usize, row: &TableRow, holder: Option<&str>, snapshot: &MetaSnapshot, cx: &App) -> Div {
        let name = || div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(row.name.clone());
        let line = h_flex().min_w_0().items_center().gap(px(8.));
        let holder_icon = || holder.map(|u| game_icon(snapshot, IconKind::Champion, u, ICON, cx));
        let item_icon = |slot: usize, item: &str| hover_card(SharedString::from(format!("ex-item-{index}-{slot}")), IconKind::Item, item, game_icon(snapshot, IconKind::Item, item, ICON, cx));
        match &row.kind {
            RowKind::Unit(id) => line.child(game_icon(snapshot, IconKind::Champion, id, ICON, cx)).child(name()),
            RowKind::Item(id) => line.child(h_flex().flex_none().gap(px(3.)).children(holder_icon()).child(item_icon(0, id))).child(name()),
            RowKind::Trait(id, _) => line.child(game_icon(snapshot, IconKind::Trait, id, 28., cx)).child(name()),
            RowKind::Build(build) => line.gap(px(3.)).children(holder_icon()).children(build.items.iter().enumerate().map(|(slot, item)| item_icon(slot, item))),
            RowKind::Comp(comp) => v_flex()
                .min_w_0()
                .gap(px(6.))
                .child(traits_line(&comp_traits_text(snapshot, &comp.traits), cx))
                .child(h_flex().flex_wrap().gap(px(6.)).children(comp.units.iter().enumerate().map(|(slot, unit)| {
                    hover_card(SharedString::from(format!("ex-comp-{index}-{slot}")), IconKind::Champion, unit, game_icon(snapshot, IconKind::Champion, unit, 36., cx))
                }))),
            RowKind::Split(SplitRow { key: Some(id), .. }, SplitKind::ExtraTraits) => line.child(game_icon(snapshot, IconKind::Trait, id, 28., cx)).child(name()),
            RowKind::Split(..) => line.child(name()),
        }
    }
}
