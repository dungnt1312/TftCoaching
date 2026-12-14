//! Centre of a comp row: trait badges on top, then the final board — champion portraits with the
//! stars above, up to three carry items overlapping the bottom edge and the name underneath.

use crate::comp_view_parts::{hover_card, trait_count_badge, trait_unit_count};
use crate::comp_unit_cell::{UnitCellSize, comp_unit_cell};
use crate::game_icons::IconKind;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

const CELL: UnitCellSize = UnitCellSize { portrait: 40., item: 14., width: 52. };
/// Gap between cells.
const CELL_GAP: f32 = 2.;

/// Width a board of `units` champions needs on one line (`comp_row` uses it to pick the layout).
pub fn board_width(units: usize) -> f32 {
    units as f32 * (CELL.width + CELL_GAP)
}

/// Active traits, highest tier first, then most units; at most 8 fit a row.
pub fn list_traits(snapshot: &MetaSnapshot, comp: &MetaComp) -> Vec<(String, u8)> {
    let mut traits: Vec<(String, u8)> = comp.traits.clone();
    traits.sort_by(|a, b| {
        let units = |t: &(String, u8)| trait_unit_count(snapshot, &t.0, t.1);
        b.1.cmp(&a.1).then_with(|| units(b).cmp(&units(a)))
    });
    traits.truncate(8);
    traits
}

/// What a row sorts out of its comp: computed once per snapshot (`CompsScreen::set_snapshot`), so a
/// render only builds elements.
pub struct RowLayout {
    /// Cheapest champions first, like the in-game planner.
    pub units: Vec<String>,
    pub traits: Vec<(String, u8)>,
}

pub fn row_layout(snapshot: &MetaSnapshot, comp: &MetaComp) -> RowLayout {
    let mut keyed: Vec<(u8, String, &String)> = comp.units.iter().map(|u| (snapshot.unit_cost(u), snapshot.unit_name(u), u)).collect();
    keyed.sort();
    RowLayout { units: keyed.into_iter().map(|(_, _, u)| u.clone()).collect(), traits: list_traits(snapshot, comp) }
}

/// Trait badges row + units row (cheapest champions first, like the in-game planner).
pub fn row_board(snapshot: &MetaSnapshot, comp: &MetaComp, layout: &RowLayout, compact: bool, cx: &App) -> Div {
    v_flex()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        // One-line rows are only chosen when the whole board fits: reserve that width and let the
        // board take the rest, so the stats and buttons sit in the same right-hand columns on every row.
        .when(!compact, |d| d.min_w(px(board_width(layout.units.len()))))
        .gap(px(4.))
        .child(
            h_flex().flex_wrap().items_center().gap(px(4.)).children(
                layout.traits.iter().map(|(t, tier)| hover_card(format!("row-trait-{}-{t}", comp.id), IconKind::Trait, t, trait_count_badge(snapshot, t, *tier, cx))),
            ),
        )
        .child(h_flex().gap_x(px(CELL_GAP)).overflow_hidden().children(layout.units.iter().map(|u| comp_unit_cell(snapshot, comp, u, &format!("row-{}", comp.id), CELL, true, cx))))
}
