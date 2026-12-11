//! "Mở khóa Smeech" planner: goal parsed from the unlock text, unique traits ignored, pinned
//! champions always kept, emblems counted, smallest boards first.

use std::collections::HashMap;
use tft_core::meta_snapshot::{MetaSnapshot, TraitInfo, UnitInfo, UnitUnlock};
use tft_core::trait_unlock_planner::{UnlockSearch, counts_toward_unlock, find_unlock_boards, trait_unlock_goal};

fn unit(name: &str, cost: u8, traits: &[&str]) -> UnitInfo {
    UnitInfo { name: name.into(), cost, traits: traits.iter().map(|t| t.to_string()).collect(), ..Default::default() }
}

fn tr(bp: &[u32]) -> TraitInfo {
    TraitInfo { name: "t".into(), breakpoints: bp.to_vec(), ..Default::default() }
}

/// Goal: 3 non-unique traits at level 3.
fn snapshot() -> MetaSnapshot {
    let mut boss = unit("Boss", 7, &["A"]);
    boss.unlock = Some(UnitUnlock { level_required: Some(3), conditions: vec!["Kích hoạt 3 tộc/hệ không phải duy nhất trở lên.".into()] });
    let mut locked = unit("Locked", 2, &["A", "B", "C"]);
    locked.unlock = Some(UnitUnlock { level_required: None, conditions: vec!["Thắng 3 trận.".into()] });
    MetaSnapshot {
        units: HashMap::from([
            ("boss".to_string(), boss),
            ("locked".to_string(), locked),
            ("ab".to_string(), unit("AB", 1, &["A", "B"])),
            ("bc".to_string(), unit("BC", 2, &["B", "C"])),
            ("c".to_string(), unit("C", 1, &["C"])),
            ("ca".to_string(), unit("CA", 4, &["C", "A"])),
            ("u".to_string(), unit("Solo", 1, &["U", "A"])),
        ]),
        traits: HashMap::from([
            ("A".to_string(), tr(&[1, 3])),
            ("B".to_string(), tr(&[1, 3])),
            ("C".to_string(), tr(&[2, 4])),
            ("U".to_string(), tr(&[1])),
        ]),
        ..Default::default()
    }
}

#[test]
fn goal_and_unique_traits_come_from_the_data() {
    let s = snapshot();
    let goal = trait_unlock_goal(&s).expect("goal");
    assert_eq!((goal.unit.as_str(), goal.level, goal.traits_needed), ("boss", 3, 3));
    assert!(!counts_toward_unlock(&s.traits["U"]), "a single breakpoint of 1 is unique");
    assert!(counts_toward_unlock(&s.traits["A"]), "1/3 breakpoints still count");
    assert!(trait_unlock_goal(&MetaSnapshot::default()).is_none());
}

#[test]
fn smallest_boards_first_around_pinned_units() {
    let s = snapshot();
    let goal = trait_unlock_goal(&s).unwrap();
    let q = UnlockSearch { exclude_locked: true, max_results: 10, ..Default::default() };
    let boards = find_unlock_boards(&s, &goal, &q);
    assert!(!boards.is_empty());
    let best = &boards[0];
    assert_eq!(best.units, vec!["bc".to_string(), "ca".to_string()], "BC + CA reach A 1, B 1, C 2");
    assert!(best.active.len() >= 3);
    assert!(boards.iter().all(|b| !b.units.contains(&"locked".to_string()) && !b.units.contains(&"boss".to_string())));
    assert!(boards.windows(2).all(|w| w[0].added <= w[1].added));

    let pinned = UnlockSearch { pinned: vec!["c".into()], exclude_locked: true, max_results: 10, ..Default::default() };
    let boards = find_unlock_boards(&s, &goal, &pinned);
    assert!(boards.iter().all(|b| b.units[0] == "c"), "pinned champion first in every board");
    assert_eq!(boards[0].added, boards[0].units.len() - 1);

    let with_locked = UnlockSearch { exclude_locked: false, max_results: 10, ..Default::default() };
    assert_eq!(find_unlock_boards(&s, &goal, &with_locked)[0].units, vec!["c".to_string(), "locked".to_string()], "cheapest 2-champion board uses the locked one");
}

#[test]
fn emblems_add_a_trait() {
    let s = snapshot();
    let goal = trait_unlock_goal(&s).unwrap();
    // AB alone: A and B active, C missing; C + a C emblem (worn by AB) reaches C 2.
    let q = UnlockSearch { pinned: vec!["ab".into()], emblems: vec!["B".into(), "C".into()], exclude_locked: true, exclude_costs: vec![2, 4], max_results: 5 };
    let boards = find_unlock_boards(&s, &goal, &q);
    let best = &boards[0];
    assert_eq!(best.units, vec!["ab".to_string(), "c".to_string()], "C + C emblem reaches C 2");
    assert_eq!(best.active.len(), 3);
}

#[test]
fn too_many_pins_find_nothing() {
    let s = snapshot();
    let goal = trait_unlock_goal(&s).unwrap();
    let q = UnlockSearch { pinned: vec!["ab".into(), "bc".into(), "c".into(), "ca".into()], max_results: 5, ..Default::default() };
    assert!(find_unlock_boards(&s, &goal, &q).is_empty());
}

/// Real data check: `TFT_META_CACHE=<meta-cache.json> cargo test -p tft-core --test trait_unlock_planner -- --ignored --nocapture`.
#[test]
#[ignore]
fn real_snapshot_lucian_bard() {
    let path = std::env::var("TFT_META_CACHE").expect("set TFT_META_CACHE");
    let s: MetaSnapshot = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let goal = trait_unlock_goal(&s).expect("goal");
    println!("goal {goal:?}");
    let find = |name: &str| s.champion_pool().into_iter().find(|(_, u)| u.name == name).map(|(id, _)| id.to_string()).unwrap();
    for pinned in [vec![], vec![find("Lucian"), find("Bard")]] {
        let t = std::time::Instant::now();
        let boards = find_unlock_boards(&s, &goal, &UnlockSearch { pinned, max_results: 40, exclude_costs: vec![7], ..Default::default() });
        println!("{} boards in {:?}", boards.len(), t.elapsed());
        for b in boards.iter().take(5) {
            let names: Vec<&str> = b.units.iter().map(|u| s.units[u].name.as_str()).collect();
            let act: Vec<String> = b.active.iter().map(|(t, c)| format!("{c} {}", s.traits[t].name)).collect();
            println!("+{} cost {} | {} | {}", b.added, b.total_cost, names.join(", "), act.join(", "));
        }
        assert!(boards.iter().all(|b| b.active.len() as u32 >= goal.traits_needed));
    }
}
