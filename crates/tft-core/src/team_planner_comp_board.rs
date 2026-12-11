//! A meta comp turned into a team-builder board ("Nhập vào Xếp đội hình" / "Chép mã đội hình" on a
//! comp row): its final units in the given order (front row first), 3★ for the comp's 3-star
//! units and 2★ for the rest, and each carry's top item set (at most `MAX_ITEMS`).

use crate::meta_snapshot::MetaComp;
use crate::team_planner_board::{MAX_ITEMS, TeamBoard};

/// Board of `comp` with `order` (unit ids, e.g. the row's cheapest-first order) placed from the
/// front row; units beyond the board's cells are dropped.
pub fn comp_board(comp: &MetaComp, order: &[String]) -> TeamBoard {
    let mut board = TeamBoard::default();
    for unit in order {
        let Some(cell) = board.add(unit) else { break };
        let Some(placed) = board.cells[cell].as_mut() else { continue };
        placed.star = if comp.three_star.iter().any(|u| u == unit) { 3 } else { 2 };
        if let Some(carry) = comp.carries.iter().find(|c| &c.unit == unit) {
            placed.items = carry.items.iter().take(MAX_ITEMS).cloned().collect();
        }
    }
    board
}

#[cfg(test)]
mod tests {
    use super::comp_board;
    use crate::meta_snapshot::{CarryBuild, MetaComp};

    #[test]
    fn stars_and_carry_items_follow_the_comp() {
        let comp = MetaComp {
            units: vec!["A".into(), "B".into()],
            three_star: vec!["B".into()],
            carries: vec![CarryBuild { unit: "A".into(), items: vec!["i1".into(), "i2".into(), "i3".into(), "i4".into()], avg_place: 4.0 }],
            ..Default::default()
        };
        let board = comp_board(&comp, &["B".to_string(), "A".to_string()]);
        let b = board.cells[0].as_ref().unwrap();
        assert_eq!((b.unit.as_str(), b.star, b.items.len()), ("B", 3, 0));
        let a = board.cells[1].as_ref().unwrap();
        assert_eq!((a.unit.as_str(), a.star, a.items.len()), ("A", 2, 3));
        assert!(board.cells[2].is_none());
    }
}
