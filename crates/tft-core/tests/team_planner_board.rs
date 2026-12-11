//! Team builder board: placement order, swap, stars, item cap, emblem traits, share code, store.

use std::collections::HashMap;
use tft_core::meta_snapshot::{ItemInfo, ItemKind, MetaSnapshot, TraitInfo, UnitInfo};
use tft_core::team_planner_board::{BOARD_CELLS, MAX_ITEMS, TeamBoard, decode_board, emblem_trait, encode_board};
use tft_core::team_planner_store::PlannerState;

fn snapshot() -> MetaSnapshot {
    let unit = |name: &str, traits: &[&str]| UnitInfo { name: name.into(), cost: 2, traits: traits.iter().map(|t| t.to_string()).collect(), ..Default::default() };
    let tr = |name: &str| TraitInfo { name: name.into(), breakpoints: vec![2, 4], ..Default::default() };
    MetaSnapshot {
        units: HashMap::from([
            ("a".to_string(), unit("Ahri", &["DA_Kda19"])),
            ("b".to_string(), unit("Akali", &["DA_Kda19", "DA_Ninja19"])),
            ("c".to_string(), unit("Braum", &["DA_Guard19"])),
        ]),
        traits: HashMap::from([("DA_Kda19".to_string(), tr("K/DA")), ("DA_Ninja19".to_string(), tr("Ninja")), ("DA_Guard19".to_string(), tr("Vệ Sĩ"))]),
        items: HashMap::from([
            ("DA_Kda19_Emblem".to_string(), ItemInfo { name: "Ấn K/DA".into(), kind: ItemKind::Emblem, ..Default::default() }),
            ("odd_emblem".to_string(), ItemInfo { name: "Ấn Vệ Sĩ".into(), kind: ItemKind::Emblem, ..Default::default() }),
            ("ie".to_string(), ItemInfo { name: "Vô Cực Kiếm".into(), kind: ItemKind::Completed, ..Default::default() }),
        ]),
        ..Default::default()
    }
}

#[test]
fn placement_swap_stars_and_items() {
    let mut b = TeamBoard::default();
    assert_eq!(b.add("a"), Some(0), "front row, left first");
    assert_eq!(b.add("b"), Some(1));
    b.move_unit(0, 20);
    assert!(b.cells[0].is_none() && b.cells[20].as_ref().unwrap().unit == "a");
    b.move_unit(1, 20);
    assert_eq!(b.cells[1].as_ref().unwrap().unit, "a", "occupied target swaps");
    assert_eq!(b.cells[20].as_ref().unwrap().unit, "b");
    b.cycle_star(1);
    b.cycle_star(1);
    assert_eq!(b.cells[1].as_ref().unwrap().star, 3);
    b.cycle_star(1);
    assert_eq!(b.cells[1].as_ref().unwrap().star, 1, "3★ wraps to 1★");
    for _ in 0..MAX_ITEMS {
        assert!(b.add_item(1, "ie"));
    }
    assert!(!b.add_item(1, "ie"), "at most 3 items");
    assert!(!b.add_item(5, "ie"), "empty hex takes no item");
    b.remove_item(1, 0);
    assert_eq!(b.cells[1].as_ref().unwrap().items.len(), 2);
    for i in 0..BOARD_CELLS {
        b.place("c", i);
    }
    assert_eq!(b.add("a"), None, "full board");
    b.clear();
    assert!(b.is_empty());
}

#[test]
fn emblems_add_their_trait_once() {
    let s = snapshot();
    assert_eq!(emblem_trait(&s, "DA_Kda19_Emblem").as_deref(), Some("DA_Kda19"));
    assert_eq!(emblem_trait(&s, "odd_emblem").as_deref(), Some("DA_Guard19"), "by name when the id does not say");
    assert_eq!(emblem_trait(&s, "ie"), None);
    let mut b = TeamBoard::default();
    b.add("a");
    b.add("c");
    b.add_item(1, "DA_Kda19_Emblem");
    b.add_item(1, "DA_Kda19_Emblem");
    b.add_item(0, "DA_Kda19_Emblem");
    let kda = b.traits(&s).into_iter().find(|t| t.id == "DA_Kda19").unwrap();
    assert_eq!((kda.count, kda.tier), (2, 1), "Ahri + Braum with emblem; duplicates and own-trait emblem add nothing");
}

#[test]
fn share_code_and_saved_teams_round_trip() {
    let s = snapshot();
    let mut b = TeamBoard::default();
    b.place("a", 3);
    b.cycle_star(3);
    b.add_item(3, "ie");
    b.place("b", 27);
    let code = encode_board(&b);
    assert_eq!(code, "3:a:2:ie;27:b:1:");
    assert_eq!(decode_board(&code, &s), Some(b.clone()));
    assert_eq!(decode_board("3:zzz:1:;99:a:1:", &s), None, "unknown units / cells are skipped");
    assert!(decode_board("rác", &s).is_none());

    let mut state = PlannerState::default();
    state.save_team("Kda", &b);
    state.save_team("  ", &TeamBoard::default());
    state.save_team("Kda", &TeamBoard::default());
    assert_eq!(state.saved.len(), 2, "same name overwrites; blank gets a default name");
    assert_eq!(state.saved[0].name, "Kda");
    assert!(state.saved[0].board.is_empty());
    state.delete_team("Kda");
    assert_eq!(state.saved.len(), 1);
    assert_eq!(TeamBoard { cells: vec![None; 3] }.normalized().cells.len(), BOARD_CELLS);
}

#[test]
fn ai_tool_builds_board_from_names() {
    use serde_json::json;
    use tft_core::llm_chat_tool_team_save::board_from_args;
    let s = snapshot();
    let units = json!([
        {"name": "Braum", "row": 1},
        {"name": "Ahri", "star": 2, "items": ["Vô Cực Kiếm", "Ấn K/DA", "ie", "ie"], "row": 4},
        {"name": "Không Có Tướng Này Xyz"},
        {"name": "Akali", "star": 9}
    ]);
    let (b, unknown) = board_from_args(&s, &units);
    assert_eq!(b.unit_count(), 3);
    assert_eq!(b.cells[0].as_ref().unwrap().unit, "c", "row 1 = front");
    let ahri = b.cells[21].as_ref().expect("row 4 = back row, first hex");
    assert_eq!((ahri.unit.as_str(), ahri.star, ahri.items.len()), ("a", 2, MAX_ITEMS));
    assert_eq!(b.cells[1].as_ref().unwrap().star, 3, "no row = first free hex, star clamped");
    assert_eq!(unknown, vec!["Không Có Tướng Này Xyz".to_string()]);
}
