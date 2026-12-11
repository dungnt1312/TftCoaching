//! `team_builder::active_traits` on a small hand-built snapshot.

use std::collections::HashMap;
use tft_core::meta_snapshot::{MetaSnapshot, TraitInfo, UnitInfo};
use tft_core::team_builder::active_traits;

fn snapshot() -> MetaSnapshot {
    let unit = |name: &str, traits: &[&str]| UnitInfo { name: name.into(), cost: 1, traits: traits.iter().map(|t| t.to_string()).collect(), best_items: vec![], ..Default::default() };
    let tr = |name: &str, bp: &[u32]| TraitInfo { name: name.into(), icon_slug: name.to_lowercase(), desc: String::new(), breakpoints: bp.to_vec(), ..Default::default() };
    MetaSnapshot {
        units: HashMap::from([
            ("A".into(), unit("A", &["T_Mage", "T_Duelist"])),
            ("B".into(), unit("B", &["T_Mage"])),
            ("C".into(), unit("C", &["T_Mage", "T_Solo"])),
            ("D".into(), unit("D", &["T_Mage"])),
        ]),
        traits: HashMap::from([("T_Mage".into(), tr("Mage", &[2, 4])), ("T_Duelist".into(), tr("Duelist", &[2, 4])), ("T_Solo".into(), tr("Solo", &[1]))]),
        ..Default::default()
    }
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn counts_distinct_champions_per_trait() {
    let t = active_traits(&snapshot(), &ids(&["A", "B"]));
    let mage = t.iter().find(|x| x.id == "T_Mage").unwrap();
    assert_eq!(mage.count, 2);
    assert_eq!(t.iter().find(|x| x.id == "T_Duelist").unwrap().count, 1);
}

#[test]
fn duplicate_champion_does_not_add() {
    let t = active_traits(&snapshot(), &ids(&["A", "A", "A"]));
    assert_eq!(t.iter().find(|x| x.id == "T_Mage").unwrap().count, 1);
}

#[test]
fn tier_and_next_breakpoint() {
    let s = snapshot();
    let one = active_traits(&s, &ids(&["A"]));
    let mage = one.iter().find(|x| x.id == "T_Mage").unwrap();
    assert_eq!((mage.tier, mage.next), (0, Some(2)));

    let three = active_traits(&s, &ids(&["A", "B", "C"]));
    let mage = three.iter().find(|x| x.id == "T_Mage").unwrap();
    assert_eq!((mage.tier, mage.next), (1, Some(4)));

    let four = active_traits(&s, &ids(&["A", "B", "C", "D"]));
    let mage = four.iter().find(|x| x.id == "T_Mage").unwrap();
    assert_eq!((mage.tier, mage.next), (2, None));
}

#[test]
fn unique_trait_single_breakpoint_is_active_at_one() {
    let t = active_traits(&snapshot(), &ids(&["C"]));
    let solo = t.iter().find(|x| x.id == "T_Solo").unwrap();
    assert_eq!((solo.count, solo.tier, solo.next), (1, 1, None));
}

#[test]
fn sorted_active_first_then_inactive_by_count() {
    let t = active_traits(&snapshot(), &ids(&["A", "B", "C"]));
    let order: Vec<&str> = t.iter().map(|x| x.id.as_str()).collect();
    // Mage tier 1 (3), Solo tier 1 (1), then Duelist inactive.
    assert_eq!(order, ["T_Mage", "T_Solo", "T_Duelist"]);
}

#[test]
fn unknown_units_and_empty_input_are_ignored() {
    assert!(active_traits(&snapshot(), &[]).is_empty());
    assert!(active_traits(&snapshot(), &ids(&["nope"])).is_empty());
}
