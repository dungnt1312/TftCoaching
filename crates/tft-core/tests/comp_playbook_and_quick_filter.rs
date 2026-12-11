//! "Đội hình" hub core: quick filters (units / traits / items / components / style / unlock) and
//! the game plan built from a comp + its details, plus the player's own record on it.

use tft_core::comp_details::{BoardOption, CompDetails, Counter, EarlyBoard, FinalLevel, LevelTiming, UnitBuild};
use tft_core::comp_playbook::{build_playbook, personal_record};
use tft_core::comp_quick_filter::{CompQuickFilter, PlayStyle, UnlockFilter, play_style};
use tft_core::meta_snapshot::{CarryBuild, CompStats, ItemInfo, ItemKind, MetaComp, MetaSnapshot, UnitInfo, UnitUnlock};
use tft_core::player_profile::{MatchUnit, PlayerMatch};

fn snapshot() -> MetaSnapshot {
    let mut s = MetaSnapshot::default();
    for (id, kind) in [("sword", ItemKind::Component), ("bow", ItemKind::Component), ("ie", ItemKind::Completed), ("gs", ItemKind::Completed), ("rfc", ItemKind::Completed)] {
        s.items.insert(id.into(), ItemInfo { name: id.to_uppercase(), kind, ..Default::default() });
    }
    s.items.get_mut("ie").unwrap().recipe = vec!["sword".into(), "sword".into()];
    s.items.get_mut("gs").unwrap().recipe = vec!["sword".into(), "bow".into()];
    for u in ["a1", "a2", "a3", "a4", "b1", "b2", "b3", "b4"] {
        s.units.insert(u.into(), UnitInfo { name: u.to_uppercase(), cost: 2, ..Default::default() });
    }
    s.units.get_mut("a4").unwrap().unlock = Some(UnitUnlock { level_required: Some(7), conditions: vec!["Có 85 vàng".into()] });
    let comp = |id: &str, units: [&str; 4], levelling: &str, carry_items: &[&str]| MetaComp {
        id: id.into(),
        title: id.into(),
        units: units.iter().map(|u| u.to_string()).collect(),
        traits: vec![(format!("trait_{id}"), 2)],
        carries: vec![CarryBuild { unit: units[0].into(), items: carry_items.iter().map(|i| i.to_string()).collect(), avg_place: 4. }],
        levelling: Some(levelling.into()),
        stats: CompStats { games: 100., avg_place: 4., top4: 0.5, win: 0.1 },
        three_star: vec![units[1].into()],
        ..Default::default()
    };
    s.comps = vec![comp("A", ["a1", "a2", "a3", "a4"], "Fast 8", &["ie", "gs"]), comp("B", ["b1", "b2", "b3", "b4"], "lvl 6", &["rfc"])];
    s
}

#[test]
fn quick_filter_matches() {
    let s = snapshot();
    let (a, b) = (&s.comps[0], &s.comps[1]);
    assert_eq!(play_style(a), Some(PlayStyle::Fast));
    assert_eq!(play_style(b), Some(PlayStyle::Reroll));
    // Real MetaTFT levelling texts.
    let with = |text: &str| MetaComp { levelling: Some(text.into()), ..Default::default() };
    assert_eq!(play_style(&with("lvl 5")), Some(PlayStyle::Reroll));
    assert_eq!(play_style(&with("Fast 9")), Some(PlayStyle::Fast));
    assert_eq!(play_style(&with("Standard")), Some(PlayStyle::Fast));
    assert_eq!(play_style(&MetaComp::default()), None);
    assert!(CompQuickFilter::default().is_empty());
    let f = CompQuickFilter { units: vec!["a2".into()], ..Default::default() };
    assert!(f.matches(&s, a) && !f.matches(&s, b));
    let f = CompQuickFilter { traits: vec!["trait_B".into()], ..Default::default() };
    assert!(!f.matches(&s, a) && f.matches(&s, b));
    let f = CompQuickFilter { items: vec!["ie".into()], ..Default::default() };
    assert!(f.matches(&s, a) && !f.matches(&s, b));
    let f = CompQuickFilter { components: vec!["sword".into(), "bow".into()], ..Default::default() };
    assert!(f.matches(&s, a) && !f.matches(&s, b));
    let f = CompQuickFilter { style: Some(PlayStyle::Reroll), ..Default::default() };
    assert!(!f.matches(&s, a) && f.matches(&s, b));
    let f = CompQuickFilter { unlock: UnlockFilter::NoLocked, ..Default::default() };
    assert!(!f.matches(&s, a) && f.matches(&s, b));
    let f = CompQuickFilter { unlock: UnlockFilter::HasLocked, ..Default::default() };
    assert!(f.matches(&s, a) && !f.matches(&s, b));
}

#[test]
fn playbook_without_and_with_details() {
    let s = snapshot();
    let comp = &s.comps[0];
    let plan = build_playbook(&s, comp, None);
    assert_eq!(plan.first_items, vec![("a1".to_string(), "ie".to_string())]);
    assert_eq!(plan.three_star, vec!["a2".to_string()]);
    assert_eq!(plan.locked.len(), 1);
    assert_eq!(plan.locked[0].0, "a4");
    assert_eq!(plan.components.first().map(|c| c.0.as_str()), Some("sword"));
    assert!(plan.early_boards.is_empty() && plan.transitions.is_empty());

    let board = |units: &[&str], games: f64| BoardOption { units: units.iter().map(|u| u.to_string()).collect(), games, avg_place: 4., ..Default::default() };
    let mut d = CompDetails::default();
    d.early.insert(3, vec![EarlyBoard { units: vec!["a1".into()], games: 50., avg_place: 4.5, win_rate: 0.5 }]);
    d.level_timings = vec![LevelTiming { level: 7, stage_round: "4-1".into(), games: 10. }];
    d.final_levels = vec![FinalLevel { level: 8, games: 70., avg_place: 4. }, FinalLevel { level: 9, games: 30., avg_place: 3.5 }];
    d.options.insert(7, vec![board(&["a1", "a2"], 20.)]);
    d.options.insert(8, vec![board(&["a1", "a2", "a3"], 60.)]);
    d.builds.insert(
        "a1".into(),
        vec![
            UnitBuild { items: vec!["gs".into(), "ie".into()], games: 90., avg_place: 4., place_change: 0. },
            UnitBuild { items: vec!["rfc".into(), "ie".into()], games: 20., avg_place: 3.8, place_change: -0.2 },
        ],
    );
    d.counters = vec![Counter { against: "B".into(), place_change: 0.3, similarity: 0.1 }, Counter { against: "Z".into(), place_change: 0.2, similarity: 0. }];
    let plan = build_playbook(&s, comp, Some(&d));
    assert_eq!(plan.early_boards.len(), 1);
    assert_eq!(plan.final_level, Some(8));
    // Only levels below the final level are transitions.
    assert_eq!(plan.transitions.iter().map(|(l, _)| *l).collect::<Vec<_>>(), vec![7]);
    // The best build (same items, any order) is not repeated as an alternative.
    assert_eq!(plan.carries[0].alternatives.len(), 1);
    assert_eq!(plan.carries[0].alternatives[0].items[0], "rfc");
    // Unknown comp ids are not threats.
    assert_eq!(plan.threats.iter().map(|c| c.against.as_str()).collect::<Vec<_>>(), vec!["B"]);
}

#[test]
fn personal_record_counts_only_this_comp() {
    let s = snapshot();
    let game = |placement: u8, units: &[&str]| PlayerMatch {
        placement,
        units: units.iter().map(|u| MatchUnit { id: u.to_string(), stars: 2, items: vec![] }).collect(),
        ..Default::default()
    };
    let matches = vec![game(2, &["a1", "a2", "a3"]), game(7, &["b1", "b2", "b3"]), game(6, &["a1", "a2", "a4"]), game(0, &["a1", "a2", "a3"])];
    let r = personal_record(&s, 0, &matches).unwrap();
    assert_eq!((r.games, r.recent.clone()), (2, vec![2, 6]));
    assert!((r.avg_place - 4.).abs() < 1e-9 && (r.top4_rate - 50.).abs() < 1e-9);
    assert!(personal_record(&s, 1, &[]).is_none());
}
