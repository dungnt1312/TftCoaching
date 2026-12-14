//! The two boards of one recorded fight as the game shows them: the opponent's four rows on top
//! (their back row first), ours below (back row at the bottom). Hexes, stars and items; geometry
//! from `hex_board_shape`.

use crate::comp_view_parts::{cost_color, hover_card};
use crate::design_tokens::tokens;
use crate::game_icons::{IconKind, game_icon};
use crate::hex_board_shape::{BOARD_COLS, HEX_RATIO, board_height, board_width, hex_cell_shape, hex_origin, hex_outline, hex_unit_picture};
use gpui_kit::component::h_flex;
use gpui_kit::*;
use std::collections::HashMap;
use tft_core::match_timeline::{PlacedUnit, TimelineRound};
use tft_core::meta_snapshot::MetaSnapshot;

const HEX_W: f32 = 46.;
const GAP: f32 = 3.;
/// Rows per side.
const ROWS: usize = 4;
/// Extra space between the two halves.
const MIDDLE: f32 = 8.;
const ITEM_PX: f32 = 14.;

pub(crate) fn battle_board_width() -> f32 {
    board_width(HEX_W, GAP)
}

/// (display row, column) of a cell, both from 0. Own cells 1–7 are the bottom row; the opponent
/// sits across the table, so their cell 1–7 (back row) is the top row and runs right to left.
fn cell_position(cell: u8, opponent: bool) -> Option<(usize, usize)> {
    let index = usize::from(cell).checked_sub(1).filter(|i| *i < ROWS * BOARD_COLS)?;
    let (row, col) = (index / BOARD_COLS, index % BOARD_COLS);
    Some(if opponent { (row, BOARD_COLS - 1 - col) } else { (2 * ROWS - 1 - row, col) })
}

pub(crate) fn battle_board(snapshot: &MetaSnapshot, r: &TimelineRound, cx: &App) -> Div {
    let tk = tokens(cx);
    let mut units: HashMap<(usize, usize), &PlacedUnit> = HashMap::new();
    for (side, opponent) in [(&r.board, false), (&r.opponent_board, true)] {
        units.extend(side.iter().filter_map(|u| Some((cell_position(u.cell, opponent)?, u))));
    }
    let cells = (0..2 * ROWS).flat_map(|row| (0..BOARD_COLS).map(move |col| (row, col))).map(|(row, col)| {
        let (x, y) = hex_origin(row, col, HEX_W, GAP);
        let opponent = row < ROWS;
        let y = if opponent { y } else { y + MIDDLE };
        let slot = div().absolute().left(px(x)).top(px(y)).w(px(HEX_W)).h(px(HEX_W * HEX_RATIO));
        match units.get(&(row, col)) {
            Some(u) => slot.child(unit_hex(snapshot, row * BOARD_COLS + col, u, cx)),
            // Both halves faintly tinted: whose side is whose.
            None => slot.child(hex_cell_shape(if opponent { tk.danger } else { tk.fb_blue }.opacity(0.10), tk.border, 1.)),
        }
    });
    div().relative().flex_none().w(px(battle_board_width())).h(px(board_height(2 * ROWS, HEX_W, GAP) + MIDDLE)).children(cells)
}

fn unit_hex(snapshot: &MetaSnapshot, key: usize, u: &PlacedUnit, cx: &App) -> Stateful<Div> {
    let star_color: Hsla = rgb(if u.unit.stars >= 3 { 0xf0c040 } else { 0xe4e9ee }).into();
    let stars = div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(2.))
        .flex()
        .justify_center()
        .child(div().px(px(3.)).rounded(px(3.)).bg(hsla(0., 0., 0., 0.6)).text_size(px(8.)).line_height(px(10.)).text_color(star_color).child("★".repeat(u.unit.stars.clamp(1, 4) as usize)));
    let items = h_flex()
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(4.))
        .justify_center()
        .children(u.unit.items.iter().take(3).map(|item| game_icon(snapshot, IconKind::Item, item, ITEM_PX, cx)));
    let hex = div()
        .relative()
        .size_full()
        .child(hex_unit_picture(snapshot, &u.unit.id, HEX_W, cx))
        .child(hex_outline(cost_color(snapshot.unit_cost(&u.unit.id)), 2.))
        .child(stars)
        .child(items);
    hover_card(SharedString::from(format!("pm-round-cell-{key}")), IconKind::Champion, &u.unit.id, hex).size_full()
}

#[cfg(test)]
mod tests {
    use super::cell_position;

    #[test]
    fn both_back_rows_are_on_the_outside() {
        assert_eq!(cell_position(1, false), Some((7, 0)));
        assert_eq!(cell_position(28, false), Some((4, 6)));
        assert_eq!(cell_position(1, true), Some((0, 6)));
        assert_eq!(cell_position(22, true), Some((3, 6)));
        assert_eq!(cell_position(0, false), None);
        assert_eq!(cell_position(29, true), None);
    }
}
