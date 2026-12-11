//! A meta comp turned into a team-builder board ("Nhập vào Xếp đội hình" / "Chép mã đội hình" on a
//! comp row). With the comp's details, each unit stands on the hex of the "Bố Trí Đội Hình" board
//! (`CompDetails::board_layout`); units without position data, or every unit when there are no
//! details, fill the free cells in the given order from the front row. 3★ for the comp's 3-star
//! units, 2★ for the rest, and each carry's top item set (at most `MAX_ITEMS`).

use crate::comp_details::{CompDetails, cell_row_col};
use crate::meta_snapshot::MetaComp;
use crate::team_planner_board::{BOARD_COLS, BOARD_ROWS, MAX_ITEMS, PlacedUnit, TeamBoard};

/// Builder cell (row 0 = front row) of a 1-based MetaTFT cell (rows counted from the back row),
/// `None` beyond the 4×7 board.
pub fn builder_cell(metatft_cell: u8) -> Option<usize> {
    if metatft_cell == 0 {
        return None;
    }
    let (back_row, col) = cell_row_col(metatft_cell);
    let (back_row, col) = (back_row as usize, col as usize);
    (back_row < BOARD_ROWS && col < BOARD_COLS).then(|| (BOARD_ROWS - 1 - back_row) * BOARD_COLS + col)
}

/// Board of `comp`: positioned from `details` when given, `order` (unit ids, e.g. the row's
/// cheapest-first order) for the rest; units beyond the board's cells are dropped.
pub fn comp_board(comp: &MetaComp, order: &[String], details: Option<&CompDetails>) -> TeamBoard {
    let mut board = TeamBoard::default();
    let placed_unit = |unit: &str| PlacedUnit {
        unit: unit.to_string(),
        star: if comp.three_star.iter().any(|u| u == unit) { 3 } else { 2 },
        items: comp.carries.iter().find(|c| c.unit == unit).map(|c| c.items.iter().take(MAX_ITEMS).cloned().collect()).unwrap_or_default(),
    };
    let mut rest: Vec<&String> = order.iter().collect();
    if let Some(d) = details {
        let (placements, _) = d.board_layout(order);
        for p in placements {
            if let Some(cell) = builder_cell(p.cell).filter(|c| board.cells[*c].is_none()) {
                board.cells[cell] = Some(placed_unit(&p.unit));
                rest.retain(|u| **u != p.unit);
            }
        }
    }
    for unit in rest {
        let Some(cell) = board.cells.iter().position(Option::is_none) else { break };
        board.cells[cell] = Some(placed_unit(unit));
    }
    board
}

#[cfg(test)]
mod tests {
    use super::{builder_cell, comp_board};
    use crate::comp_details::CompDetails;
    use crate::meta_snapshot::{CarryBuild, MetaComp};

    fn comp() -> MetaComp {
        MetaComp {
            units: vec!["A".into(), "B".into()],
            three_star: vec!["B".into()],
            carries: vec![CarryBuild { unit: "A".into(), items: vec!["i1".into(), "i2".into(), "i3".into(), "i4".into()], avg_place: 4.0 }],
            ..Default::default()
        }
    }

    #[test]
    fn metatft_cells_map_to_builder_rows() {
        // MetaTFT cell 1 = back row, left corner → builder bottom row (3), col 0.
        assert_eq!(builder_cell(1), Some(21));
        assert_eq!(builder_cell(7), Some(27));
        // Cells 22-28 = front row → builder row 0.
        assert_eq!(builder_cell(22), Some(0));
        assert_eq!(builder_cell(10), Some(2 * 7 + 2));
        assert_eq!(builder_cell(0), None);
        assert_eq!(builder_cell(29), None);
    }

    #[test]
    fn without_details_units_fill_from_the_front_row() {
        let board = comp_board(&comp(), &["B".to_string(), "A".to_string()], None);
        let b = board.cells[0].as_ref().unwrap();
        assert_eq!((b.unit.as_str(), b.star, b.items.len()), ("B", 3, 0));
        let a = board.cells[1].as_ref().unwrap();
        assert_eq!((a.unit.as_str(), a.star, a.items.len()), ("A", 2, 3));
        assert!(board.cells[2].is_none());
    }

    #[test]
    fn details_put_units_on_their_layout_hex() {
        let mut d = CompDetails::default();
        // A stands in the back-left corner; B has no position data.
        d.positions.insert("A".into(), vec![(1, 0.9), (2, 0.1)]);
        let board = comp_board(&comp(), &["B".to_string(), "A".to_string()], Some(&d));
        let a = board.cells[21].as_ref().unwrap();
        assert_eq!((a.unit.as_str(), a.star, a.items.len()), ("A", 2, 3));
        // B falls back to the first free cell.
        assert_eq!(board.cells[0].as_ref().unwrap().unit, "B");
        assert_eq!(board.cells.iter().flatten().count(), 2);
    }
}
